//! Diagnostic helper: reports levels only. It neither records nor plays audio.
//! Run with --verbose to inspect each 250 ms interval, or --require-signal
//! to make missing loopback data a failing test.
use std::time::{Duration, Instant};
use tray_widgets::audio_meter::AudioPeakMeter;

#[derive(Default)]
struct Capture {
    bands: [f32; 16],
    peak: f32,
}
impl Capture {
    fn read(&mut self, meter: &AudioPeakMeter) {
        let peak = meter.peak();
        assert!(peak.is_finite() && (0.0..=1.0).contains(&peak));
        self.peak = self.peak.max(peak);
        for (dest, value) in self.bands.iter_mut().zip(meter.bands()) {
            assert!(value.is_finite() && (0.0..=1.0).contains(&value));
            *dest = dest.max(value);
        }
    }
    fn strongest(&self) -> (usize, f32) {
        self.bands
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }
    fn groups(&self) -> [f32; 3] {
        [0..5, 5..11, 11..16].map(|r| self.bands[r].iter().copied().fold(0., f32::max))
    }
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "--verbose");
    let duration = args
        .iter()
        .find_map(|a| a.strip_prefix("--ms=")?.parse::<u64>().ok())
        .unwrap_or(3500)
        .clamp(500, 120_000);
    let meter = AudioPeakMeter::start(true);
    meter.set_decay(1.);
    meter.set_enabled(true);
    let mut total = Capture::default();
    let mut recent = Capture::default();
    let start = Instant::now();
    let mut report = Duration::from_millis(250);
    let mut signal_at = None;
    while start.elapsed() < Duration::from_millis(duration) {
        std::thread::sleep(Duration::from_millis(12));
        total.read(&meter);
        recent.read(&meter);
        let elapsed = start.elapsed();
        if signal_at.is_none() && recent.strongest().1 > 0.015 {
            signal_at = Some(elapsed.as_millis());
        }
        if verbose && elapsed >= report {
            let (index, level) = recent.strongest();
            println!(
                "{:5}ms outputs/streams {:?}, peak {:.3}, low/mid/high {:.3?}, band {index:02}: {level:.3}",
                elapsed.as_millis(),
                meter.status(),
                recent.peak,
                recent.groups()
            );
            recent = Capture::default();
            report += Duration::from_millis(250);
        }
    }
    let (index, level) = total.strongest();
    println!(
        "outputs / streams {:?}, max band {index}, level {level:.3}, ending {:.3}, peak {:.3}, first signal ms {signal_at:?}",
        meter.status(),
        meter.peak(),
        total.peak
    );
    meter.set_enabled(false);
    assert_eq!(meter.peak(), 0.);
    assert_eq!(meter.bands(), [0.; 16]);
    assert_eq!(meter.status(), [0, 0]);
    if args.iter().any(|a| a == "--require-signal") {
        assert!(signal_at.is_some(), "no frequency data detected");
    }
}
