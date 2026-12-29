//! One notification source for the master volume indicator on the UI thread.
//! COM callbacks only set bits and signal the existing UI wait event. Never
//! query, unregister or release an audio device from a callback.
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole,
    Endpoints::{
        IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
    },
    IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
    eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::core::{PCWSTR, Result, implement};

const VALUE: u8 = 1;
const DEVICE: u8 = 2;
#[derive(Default)]
struct Pending(AtomicU8);
impl Pending {
    fn mark(&self, bits: u8) -> bool {
        self.0.fetch_or(bits, Ordering::AcqRel) == 0
    }
    fn notify(&self, bits: u8) {
        if self.mark(bits) {
            crate::wake::signal();
        }
    }
    fn take(&self) -> u8 {
        self.0.swap(0, Ordering::AcqRel)
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct Volume(Arc<Pending>);
impl IAudioEndpointVolumeCallback_Impl for Volume_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.0.notify(VALUE);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct Devices(Arc<Pending>);
impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            self.0.notify(DEVICE);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances a successful CoInitializeEx on this thread,
        // after all endpoint references have been released.
        unsafe { CoUninitialize() }
    }
}

pub struct VolumeWatch {
    devices: IMMDeviceEnumerator,
    endpoint: IAudioEndpointVolume,
    device_events: IMMNotificationClient,
    volume_events: IAudioEndpointVolumeCallback,
    pending: Arc<Pending>,
    _apartment: Apartment,
}
impl VolumeWatch {
    pub fn subscribe() -> Result<Self> {
        // SAFETY: STA ownership stays with the desktop thread. The watch keeps
        // both listeners alive until they have been unregistered, including
        // during partial initialization and a default-device switch.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let apartment = Apartment;
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let pending = Arc::new(Pending::default());
            let device_events: IMMNotificationClient = Devices(pending.clone()).into();
            let volume_events: IAudioEndpointVolumeCallback = Volume(pending.clone()).into();
            devices.RegisterEndpointNotificationCallback(&device_events)?;
            let open = || -> Result<IAudioEndpointVolume> {
                let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                endpoint.RegisterControlChangeNotify(&volume_events)?;
                Ok(endpoint)
            };
            let endpoint = open().inspect_err(|_| {
                let _ = devices.UnregisterEndpointNotificationCallback(&device_events);
            })?;
            Ok(Self {
                devices,
                endpoint,
                device_events,
                volume_events,
                pending,
                _apartment: apartment,
            })
        }
    }
    /// Only the consumer rebinds a changed default. A failed binding or
    /// read must drop this watch and fall back to the bounded legacy path.
    pub fn changed(&mut self) -> Result<bool> {
        let pending = self.pending.take();
        if pending & DEVICE != 0 {
            *self = Self::subscribe()?;
        }
        Ok(pending != 0)
    }
    pub fn read(&self) -> Result<(f32, bool)> {
        // SAFETY: read the endpoint owned by this watch on its STA.
        unsafe {
            Ok((
                self.endpoint.GetMasterVolumeLevelScalar()?.clamp(0., 1.),
                self.endpoint.GetMute()?.as_bool(),
            ))
        }
    }
}
impl Drop for VolumeWatch {
    fn drop(&mut self) {
        // SAFETY: both pairs are live until the registrations are removed.
        unsafe {
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.device_events);
            let _ = self
                .endpoint
                .UnregisterControlChangeNotify(&self.volume_events);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_does_not_notify_and_a_burst_needs_only_one_wake() {
        let queue = Pending::default();
        assert_eq!(queue.take(), 0);
        assert!(queue.mark(VALUE));
        assert!(!queue.mark(VALUE));
        assert!(!queue.mark(DEVICE));
        assert_eq!(queue.take(), VALUE | DEVICE);
        assert_eq!(queue.take(), 0);
        assert!(queue.mark(DEVICE));
    }
}
