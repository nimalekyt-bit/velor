use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};

pub struct AudioPeakMeter {
    peak_bits: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl AudioPeakMeter {
    #[must_use]
    pub fn start(enabled: bool) -> Self {
        let peak_bits = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let stop = Arc::new(AtomicBool::new(!enabled));
        if !enabled {
            return Self {
                peak_bits,
                stop,
                handle: None,
            };
        }
        let pb = Arc::clone(&peak_bits);
        let st = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name("velor-audio-meter".to_owned())
            .spawn(move || sample_loop(&pb, &st))
            .ok();
        Self {
            peak_bits,
            stop,
            handle,
        }
    }

    #[must_use]
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }
}

impl Drop for AudioPeakMeter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn sample_loop(peak_bits: &AtomicU32, stop: &AtomicBool) {
    // SAFETY: Background MTA thread polling Core Audio default endpoint peak meter.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut meter: Option<IAudioMeterInformation> = acquire_meter();
        let mut smooth = 0.0_f32;
        let mut retry_ticks = 0_u32;

        while !stop.load(Ordering::Acquire) {
            let raw = match meter {
                Some(ref m) => match m.GetPeakValue() {
                    Ok(v) => (v.clamp(0.0, 1.0)).powf(0.55) * 1.45,
                    Err(_) => {
                        meter = None;
                        0.0
                    }
                },
                None => {
                    retry_ticks += 1;
                    if retry_ticks >= 25 {
                        retry_ticks = 0;
                        meter = acquire_meter();
                    }
                    0.0
                }
            };
            let boosted = raw.clamp(0.0, 1.0);
            let rate = if boosted > smooth { 0.52 } else { 0.16 };
            smooth += (boosted - smooth) * rate;
            let out = if smooth < 0.012 { 0.0 } else { smooth };
            peak_bits.store(out.to_bits(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(if out > 0.012 { 22 } else { 65 }));
        }
    }
}

unsafe fn acquire_meter() -> Option<IAudioMeterInformation> {
    // SAFETY: Standard Core Audio COM activation for endpoint peak metering.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate(CLSCTX_ALL, None).ok()
    }
}
