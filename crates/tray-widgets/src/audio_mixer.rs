use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEndpointSnapshot {
    pub volume_scalar: f32,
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
