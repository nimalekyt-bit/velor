use std::collections::HashSet;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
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
    pub volume: f32,
    pub muted: bool,
}

fn with_master_endpoint<F>(f: F) -> Option<AudioEndpointSnapshot>
where
    F: FnOnce(&IAudioEndpointVolume),
{
    // SAFETY: COM apartment init + default Core Audio render endpoint volume query/update.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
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

#[must_use]
pub fn list_audio_sessions() -> Vec<AppAudioSession> {
    let mut out = Vec::new();
    let mut seen_pids = HashSet::new();
    // SAFETY: Enumerating per-app Core Audio sessions on default render device.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return out;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return out;
        };
        let count = list.GetCount().unwrap_or(0);
        for idx in 0..count {
            let Ok(ctrl) = list.GetSession(idx) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 || !seen_pids.insert(pid) {
                continue;
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let volume = vol.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0);
            let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let name = process_exe_basename(pid).unwrap_or_else(|| format!("PID {pid}"));
            out.push(AppAudioSession {
                pid,
                name,
                volume,
                muted,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.truncate(5);
    out
}

pub fn set_session_volume(target_pid: u32, scalar: f32) -> bool {
    let clamped = scalar.clamp(0.0, 1.0);
    let mut updated = false;
    // SAFETY: Updating target process ISimpleAudioVolume on default render device.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return false;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return false;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let count = list.GetCount().unwrap_or(0);
        for idx in 0..count {
            let Ok(ctrl) = list.GetSession(idx) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.GetProcessId().unwrap_or(0) != target_pid {
                continue;
            }
            if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>()
                && vol.SetMasterVolume(clamped, std::ptr::null()).is_ok()
            {
                let _ = vol.SetMute(clamped <= 0.005, std::ptr::null());
                updated = true;
            }
        }
    }
    updated
}

fn process_exe_basename(pid: u32) -> Option<String> {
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
        let file = std::path::Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())?
            .to_owned();
        Some(file)
    }
}
