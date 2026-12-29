//! Output-only visualization. WASAPI buffers are analyzed in place on one COM
//! worker. Nothing except the current peak and sixteen envelope values leaves it.
mod spectrum;
mod stream;

use spectrum::{COUNT, FLOOR, Levels};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use stream::Stream;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Default)]
struct Shared {
    peak: AtomicU32,
    bands: [AtomicU32; COUNT],
    stop: AtomicBool,
    enabled: AtomicBool,
    decay: AtomicU32,
    outputs: AtomicU32,
    streams: AtomicU32,
}

impl Shared {
    fn publish(&self, levels: &Levels) {
        for (value, sample) in self.bands.iter().zip(levels.bands) {
            value.store(sample.to_bits(), Ordering::Relaxed);
        }
        let previous = f32::from_bits(self.peak.swap(levels.peak.to_bits(), Ordering::Release));
        if (previous > 0.0) != (levels.peak > 0.0) || (previous > 0.015) != (levels.peak > 0.015) {
            win_platform::wake::signal();
        }
    }
}

pub struct AudioPeakMeter {
    state: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl AudioPeakMeter {
    /// Pass false for smoke tests. A worker opens no devices until set_enabled(true).
    #[must_use]
    pub fn start(available: bool) -> Self {
        let state = Arc::new(Shared {
            decay: AtomicU32::new(1_f32.to_bits()),
            ..Default::default()
        });
        let handle = if available {
            let worker = state.clone();
            std::thread::Builder::new()
                .name("velor-audio-meter".into())
                .spawn(move || sample_loop(&worker))
                .ok()
        } else {
            None
        };
        Self { state, handle }
    }

    pub fn set_decay(&self, decay: f32) {
        self.state
            .decay
            .store(decay.clamp(0.3, 3.).to_bits(), Ordering::Relaxed);
    }
    pub fn status(&self) -> [u32; 2] {
        if !self.state.enabled.load(Ordering::Acquire) {
            return [0, 0];
        }
        [
            self.state.outputs.load(Ordering::Relaxed),
            self.state.streams.load(Ordering::Relaxed),
        ]
    }
    pub fn set_enabled(&self, enabled: bool) {
        if let Some(handle) = &self.handle
            && self.state.enabled.swap(enabled, Ordering::AcqRel) != enabled
        {
            handle.thread().unpark();
        }
    }

    #[must_use]
    pub fn peak(&self) -> f32 {
        if !self.state.enabled.load(Ordering::Acquire) {
            return 0.;
        }
        f32::from_bits(self.state.peak.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn bands(&self) -> [f32; COUNT] {
        if !self.state.enabled.load(Ordering::Acquire) {
            return [0.; COUNT];
        }
        std::array::from_fn(|i| f32::from_bits(self.state.bands[i].load(Ordering::Relaxed)))
    }
}

impl Drop for AudioPeakMeter {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            h.thread().unpark();
            // Audio drivers can be stuck on device removal. Never stall the shell exit.
            let deadline = Instant::now() + Duration::from_millis(150);
            while !h.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(3));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

struct Output {
    id: String,
    device: IMMDevice,
    meter: Option<IAudioMeterInformation>,
    next_meter: Instant,
    last_peak: f32,
    stream: Option<Stream>,
    primary: bool,
    probe: Instant,
    last_packet: Instant,
    sessions: Option<IAudioSessionManager2>,
    retry: Instant,
    last_active: Instant,
}

fn device_id(device: &IMMDevice) -> Option<String> {
    // SAFETY: GetId returns a COM allocated wide string for this endpoint.
    unsafe {
        let id = device.GetId().ok()?;
        let result = id.to_string().ok();
        CoTaskMemFree(Some(id.0.cast()));
        result
    }
}

/// Keep working streams alive during enumeration. Include app-specific routes
/// (HDMI, USB and virtual mixers), even if the system default never changes.
fn refresh(outputs: &mut Vec<Output>) -> windows::core::Result<()> {
    // SAFETY: local MTA, render endpoints only, COM pointers never leave this thread.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let primary = devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()
            .as_ref()
            .and_then(device_id);
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let count = list.GetCount()?;
        let mut next = Vec::new();
        for index in 0..count {
            let Ok(device) = list.Item(index) else {
                continue;
            };
            let Some(id) = device_id(&device) else {
                continue;
            };
            let main = primary.as_ref() == Some(&id);
            if let Some(pos) = outputs.iter().position(|o| o.id == id) {
                let mut output = outputs.swap_remove(pos);
                output.primary = main;
                output.device = device;
                if output.meter.is_none() {
                    output.meter = output.device.Activate(CLSCTX_ALL, None).ok();
                }
                next.push(output);
            } else {
                next.push(Output {
                    id,
                    next_meter: Instant::now(),
                    last_peak: 0.,
                    meter: device.Activate(CLSCTX_ALL, None).ok(),
                    device,
                    stream: None,
                    primary: main,
                    probe: Instant::now(),
                    last_packet: Instant::now(),
                    sessions: None,
                    retry: Instant::now(),
                    last_active: Instant::now(),
                });
            }
        }
        // Open the primary stream first. Never queue it behind a list of
        // inactive secondary or virtual drivers on first enable.
        next.sort_by_key(|o| !o.primary);
        *outputs = next;
        Ok(())
    }
}

/// A quiet secondary mixer can report zero even while a music app is playing.
/// Check session state without opening an audio stream or reading app names.
fn session_active(manager: &IAudioSessionManager2) -> windows::core::Result<bool> {
    use windows::Win32::Media::Audio::IAudioSessionControl2;
    use windows::core::Interface;
    // SAFETY: only render devices from this worker's MTA are passed in.
    unsafe {
        let list = manager.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let session = list.GetSession(i)?;
            if session.GetState()? != AudioSessionStateActive {
                continue;
            }
            // A driver may report our own loopback as active. That stream
            // must never retain itself after playback has really ended.
            let own = session
                .cast::<IAudioSessionControl2>()
                .ok()
                .and_then(|s| s.GetProcessId().ok())
                == Some(std::process::id());
            if !own {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

const HOLD: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(400);
const STARVED: Duration = Duration::from_millis(750);

fn should_reopen(peak: f32, since_packet: Duration) -> bool {
    peak > FLOOR && since_packet >= STARVED
}

impl Output {
    fn probe_active(&mut self, now: Instant) -> bool {
        if now < self.probe || (self.stream.is_none() && now < self.retry) {
            return false;
        }
        // SAFETY: manager belongs to this worker and its render endpoint.
        if self.sessions.is_none() {
            self.sessions = unsafe { self.device.Activate(CLSCTX_ALL, None) }.ok();
        }
        match self.sessions.as_ref().and_then(|m| session_active(m).ok()) {
            Some(active) => {
                self.probe = now + Duration::from_millis(500);
                active
            }
            None => {
                // Drivers with neither session state nor a working peak
                // meter still get a bounded sample window.
                self.sessions = None;
                self.probe = now + Duration::from_secs(6);
                true
            }
        }
    }
    fn sample(
        &mut self,
        now: Instant,
        raw: &mut Levels,
        wake: Option<HANDLE>,
        allow_open: &mut bool,
    ) {
        // Multiple loopbacks wake the worker independently. Always drain audio
        // below, but query endpoint fallback meters at most once per 5 ms.
        if now >= self.next_meter
            && let Some(m) = &self.meter
        {
            self.next_meter = now + Duration::from_millis(5);
            self.last_peak = 0.;
            // SAFETY: interface is owned and called on the worker that opened it.
            match unsafe { m.GetPeakValue() } {
                Ok(v) if v.is_finite() => self.last_peak = v.clamp(0., 1.),
                _ => self.meter = None,
            }
        }
        let peak = self.last_peak;
        raw.peak = raw.peak.max(peak);
        // If loopback already sees a signal the session check can wait.
        // During quiet playback renew the lease before it expires, avoiding
        // periodic drop/reopen churn for apps that keep a session running.
        let due =
            self.stream.is_none() || now.saturating_duration_since(self.last_active) > HOLD / 2;
        let wanted = self.primary
            || peak > FLOOR
            || (due && (self.stream.is_some() || *allow_open) && self.probe_active(now));
        if wanted {
            self.last_active = now;
        }
        if self.stream.is_some()
            && !wanted
            && now.saturating_duration_since(self.last_active) > HOLD
        {
            self.stream = None;
        }
        if wanted && self.stream.is_none() && now >= self.retry && *allow_open {
            *allow_open = false;
            self.stream = Stream::open(&self.device, wake);
            self.last_packet = now;
            self.retry = if self.stream.is_none() {
                now + Duration::from_secs(2)
            } else {
                now
            };
        }
        let Some(stream) = &mut self.stream else {
            return;
        };
        let mut local = Levels::default();
        let result = stream.sample(&mut local);
        if let Ok(true) = result {
            self.last_packet = now;
        }
        if result.is_err() || should_reopen(peak, now.saturating_duration_since(self.last_packet)) {
            self.stream = None;
            self.sessions = None;
            self.retry = now + RETRY;
            self.probe = self.retry;
            return;
        }
        if local.peak > FLOOR {
            self.last_active = now;
        }
        raw.peak = raw.peak.max(local.peak);
        for (a, b) in raw.bands.iter_mut().zip(local.bands) {
            *a = a.max(b);
        }
    }
}

fn await_packet(wake: Option<HANDLE>, peak: f32) {
    // Every stream signals the same event. Coalescing wakes is safe:
    // sample() drains each endpoint. The timeout covers parked devices
    // and drivers that silently ignore event-driven loopback.
    let ms = if peak > 0.001 { 10 } else { 16 };
    if let Some(event) = wake {
        // SAFETY: the event remains valid until all clients stop.
        unsafe {
            let _ = WaitForSingleObject(event, ms);
        }
    } else {
        std::thread::park_timeout(Duration::from_millis(u64::from(ms)));
    }
}

fn sample_loop(state: &Shared) {
    // SAFETY: dedicated worker thread. Release all COM interfaces before teardown.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    // SAFETY: unnamed auto-reset event owned by this MTA. Every capture
    // client stops and drops before the event is closed on shutdown.
    let wake = unsafe { CreateEventW(None, false, false, None) }.ok();
    let mut outputs = Vec::new();
    let mut smooth = Levels::default();
    let mut previous = Instant::now();
    let mut rescan = previous;
    let mut last_signal = previous;
    let mut active = false;
    while !state.stop.load(Ordering::Acquire) {
        if !state.enabled.load(Ordering::Acquire) {
            outputs.clear();
            state.outputs.store(0, Ordering::Relaxed);
            state.streams.store(0, Ordering::Relaxed);
            active = false;
            smooth = Levels::default();
            state.publish(&smooth);
            rescan = Instant::now();
            std::thread::park();
            continue;
        }
        let now = Instant::now();
        if now >= rescan {
            // A transient enumeration failure during a USB / HDMI switch
            // must not throw away streams that still deliver packets.
            let ok = refresh(&mut outputs).is_ok();
            rescan = now
                + if ok {
                    Duration::from_millis(800)
                } else {
                    RETRY
                };
        }
        let mut raw = Levels::default();
        // Limit synchronous device opens to one per sampling pass.
        let mut allow_open = true;
        for output in &mut outputs {
            if !state.enabled.load(Ordering::Acquire) || state.stop.load(Ordering::Acquire) {
                break;
            }
            output.sample(now, &mut raw, wake, &mut allow_open);
        }
        // A resonant tail may remain after a signal abruptly stops.
        raw.peak = raw
            .peak
            .max(raw.bands.iter().copied().fold(0.0_f32, f32::max));
        state.outputs.store(outputs.len() as u32, Ordering::Relaxed);
        state.streams.store(
            outputs.iter().filter(|o| o.stream.is_some()).count() as u32,
            Ordering::Relaxed,
        );
        let decay = f32::from_bits(state.decay.load(Ordering::Relaxed)).clamp(0.3, 3.);
        // Other output clocks can wake us between two music packets.
        // Hold the previous envelope for one typical packet interval.
        let has_signal = raw.bands.iter().any(|&v| v > FLOOR);
        if has_signal {
            last_signal = now;
            active = true;
        }
        if has_signal || !active || now.duration_since(last_signal) >= Duration::from_millis(12) {
            smooth.update(
                &raw,
                now.saturating_duration_since(previous)
                    .as_secs_f32()
                    .min(0.08),
                decay,
            );
            state.publish(&smooth);
            previous = now;
        }
        await_packet(wake, smooth.peak);
    }
    drop(outputs);
    if let Some(event) = wake {
        // SAFETY: all references in IAudioClient were released above.
        unsafe {
            let _ = CloseHandle(event);
        }
    }
    // SAFETY: balances the one successful initialization above.
    unsafe {
        CoUninitialize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_streams_are_reopened_only_during_playback() {
        assert!(!should_reopen(0., Duration::from_secs(60)));
        assert!(!should_reopen(0.3, Duration::from_millis(200)));
        assert!(should_reopen(0.001, Duration::from_secs(1)));
    }

    #[test]
    fn smoke_mode_cannot_enable_device_access() {
        let meter = AudioPeakMeter::start(false);
        meter.set_enabled(true);
        assert!(meter.handle.is_none());
        assert_eq!(meter.peak(), 0.0);
        assert_eq!(meter.bands(), [0.; COUNT]);
    }
}
