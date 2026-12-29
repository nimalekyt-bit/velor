mod endpoints;
pub use endpoints::{Endpoint, Flow, endpoints, select_endpoint};
use std::collections::HashMap;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::AudioSessionStateExpired;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Com::{CoTaskMemFree, CoUninitialize};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEndpointSnapshot {
    pub volume_scalar: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub instances: Vec<String>,
    pub volume: f32,
    pub muted: bool,
}

struct Apartment(bool);
impl Apartment {
    fn enter() -> Self {
        // SAFETY: a caller that already owns another apartment keeps its existing model.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balance both S_OK and S_FALSE only after releasing local COM objects.
            unsafe { CoUninitialize() };
        }
    }
}

unsafe fn allocated_string(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    // SAFETY: the caller passes an owned, null-terminated COM task string.
    unsafe {
        let s = value.to_string().ok();
        CoTaskMemFree(Some(value.0.cast()));
        s
    }
}

fn with_master_endpoint<F>(f: F) -> Option<AudioEndpointSnapshot>
where
    F: FnOnce(&IAudioEndpointVolume),
{
    // SAFETY: COM apartment init + default Core Audio render endpoint volume query/update.
    unsafe {
        let _com = Apartment::enter();
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        f(&vol);
        let level = vol.GetMasterVolumeLevelScalar().ok()?;
        let muted = vol.GetMute().ok()?.as_bool();
        Some(AudioEndpointSnapshot {
            volume_scalar: level.clamp(0.0, 1.0),
            muted,
        })
    }
}

#[must_use]
pub fn read_master_audio() -> Option<AudioEndpointSnapshot> {
    with_master_endpoint(|_| {})
}

pub fn set_master_volume(scalar: f32) -> Option<AudioEndpointSnapshot> {
    let clamped = scalar.clamp(0.0, 1.0);
    with_master_endpoint(|vol| unsafe {
        let _ = vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null());
        if clamped > 0.01 {
            let _ = vol.SetMute(false, std::ptr::null());
        }
    })
}

pub fn adjust_master_volume(delta: f32) -> Option<AudioEndpointSnapshot> {
    with_master_endpoint(|vol| unsafe {
        if let Ok(cur) = vol.GetMasterVolumeLevelScalar() {
            let next = (cur + delta).clamp(0.0, 1.0);
            let _ = vol.SetMasterVolumeLevelScalar(next, std::ptr::null());
            if delta > 0.0 {
                let _ = vol.SetMute(false, std::ptr::null());
            }
        }
    })
}

pub fn toggle_master_mute() -> Option<AudioEndpointSnapshot> {
    with_master_endpoint(|vol| unsafe {
        if let Ok(muted) = vol.GetMute() {
            let _ = vol.SetMute(!muted.as_bool(), std::ptr::null());
        }
    })
}

fn for_sessions(mut visit: impl FnMut(u32, String, &ISimpleAudioVolume)) {
    let _com = Apartment::enter();
    // SAFETY: Core Audio sessions and their interfaces stay on this thread.
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return;
        };
        for idx in 0..list.GetCount().unwrap_or(0) {
            let Ok(ctrl) = list.GetSession(idx) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.IsSystemSoundsSession() == S_OK
                || ctrl2.GetState().ok() == Some(AudioSessionStateExpired)
            {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid != 0
                && let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>()
                && let Ok(value) = ctrl2.GetSessionInstanceIdentifier()
                && let Some(instance) = allocated_string(value)
            {
                visit(pid, instance, &vol)
            }
        }
    }
}

#[must_use]
pub fn list_audio_sessions() -> Vec<AppAudioSession> {
    let mut sessions = HashMap::new();
    for_sessions(|pid, instance, vol| {
        // SAFETY: the callback borrows a live COM volume interface.
        let (Ok(level), Ok(mute)) = (unsafe { (vol.GetMasterVolume(), vol.GetMute()) }) else {
            return;
        };
        let session = sessions.entry(pid).or_insert_with(|| {
            let path = process_exe_path(pid);
            let name = path
                .as_deref()
                .and_then(|p| std::path::Path::new(p).file_stem())
                .and_then(|s| s.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("PID {pid}"));
            AppAudioSession {
                pid,
                name,
                volume: 0.,
                muted: true,
                path,
                instances: Vec::new(),
            }
        });
        session.instances.push(instance);
        if !mute.as_bool() {
            session.muted = false;
            session.volume = session.volume.max(level.clamp(0., 1.));
        }
    });
    let mut out: Vec<_> = sessions.into_values().collect();
    out.sort_by_key(|a| (a.name.to_lowercase(), a.pid));
    out
}

fn matches_session(target: &AppAudioSession, pid: u32, instance: &str) -> bool {
    target.pid == pid && target.instances.iter().any(|id| id == instance)
}

#[must_use]
pub fn set_session_volume(target: &AppAudioSession, scalar: f32) -> bool {
    let level = scalar.clamp(0.0, 1.0);
    let mut applied = 0;
    for_sessions(|pid, instance, vol| {
        if !matches_session(target, pid, &instance) {
            return;
        }
        // SAFETY: revalidate the instance as well as the PID in case the list moved.
        unsafe {
            if vol.SetMasterVolume(level, std::ptr::null()).is_ok()
                && vol.SetMute(level <= 0.005, std::ptr::null()).is_ok()
            {
                applied += 1;
            }
        }
    });
    applied > 0 && applied == target.instances.len()
}

fn process_exe_path(pid: u32) -> Option<String> {
    // SAFETY: Querying process image path with limited information and closing handle immediately.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0_u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_reused_pid_or_another_endpoint_cannot_redirect_an_app_slider() {
        let target = AppAudioSession {
            pid: 42,
            name: String::new(),
            path: None,
            volume: 0.4,
            muted: false,
            instances: vec!["first".into(), "second".into()],
        };
        assert!(matches_session(&target, 42, "second"));
        assert!(!matches_session(&target, 42, "new"));
        assert!(!matches_session(&target, 17, "first"));
    }
}
