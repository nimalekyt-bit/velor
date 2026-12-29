//! Constant-Q filter bank. Each channel has independent state to avoid
//! cancellation in stereo material. Only envelopes leave the worker.
pub(super) const COUNT: usize = 16;
const CENTERS: [f32; COUNT] = [
    45., 66., 96., 140., 204., 297., 433., 631., 920., 1340., 1953., 2846., 4147., 6043., 8805.,
    12830.,
];

#[derive(Default, Clone, Copy)]
struct Filter {
    b: f32,
    a1: f32,
    a2: f32,
}

impl Filter {
    fn band_pass(hz: f32, sample_rate: f32) -> Self {
        if hz >= sample_rate * 0.49 {
            return Self::default();
        }
        let (sin, cos) = (std::f32::consts::TAU * hz / sample_rate).sin_cos();
        let alpha = sin / (2.0 * 2.4);
        let norm = 1.0 / (1.0 + alpha);
        Self {
            b: alpha * norm,
            a1: -2.0 * cos * norm,
            a2: (1.0 - alpha) * norm,
        }
    }
}

#[derive(Default, Clone, Copy)]
struct History {
    s1: f32,
    s2: f32,
}

pub(super) struct Analyzer {
    filters: [Filter; COUNT],
    channels: Vec<[History; COUNT]>,
}

#[derive(Default)]
pub(super) struct Levels {
    pub peak: f32,
    pub bands: [f32; COUNT],
}

impl Analyzer {
    pub fn new(rate: u32, channels: usize) -> Self {
        Self {
            filters: CENTERS.map(|f| Filter::band_pass(f, rate as f32)),
            channels: vec![[History::default(); COUNT]; channels],
        }
    }

    pub fn clear(&mut self) {
        self.channels.fill([History::default(); COUNT]);
    }

    pub fn push(&mut self, ch: usize, sample: f32, out: &mut Levels) {
        let x = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        out.peak = out.peak.max(x.abs());
        let channel = &mut self.channels[ch];
        for ((filter, hist), peak) in self.filters.iter().zip(channel).zip(&mut out.bands) {
            let input = filter.b * x;
            let y = input + hist.s1;
            hist.s1 = hist.s2 - filter.a1 * y;
            hist.s2 = -input - filter.a2 * y;
            *peak = peak.max(y.abs());
        }
    }
}

// About −84 dBFS. Gate before weighting so even weak high-frequency
// resonances cannot light up the panel after the input has gone quiet.
pub(super) const FLOOR: f32 = 0.000063;
fn scale(amp: f32) -> f32 {
    if amp <= FLOOR || !amp.is_finite() {
        return 0.0;
    }
    // Cube-root-like loudness with a continuous gate. A −60 dBFS tone
    // reaches 11%, while a 6 dB change at full scale still moves ~20%.
    // The soft knee preserves headroom for upper-band tilt and resonances.
    let loudness = amp.powf(0.32) * (1. - FLOOR / amp);
    if loudness < 0.82 {
        loudness
    } else {
        1. - 0.18 / (1. + (loudness - 0.82) / 0.18)
    }
}

fn smoothed(current: f32, target: f32, seconds: f32, decay: f32) -> f32 {
    if target == 0.0 && current == 0.0 {
        return 0.0;
    }
    // The filter bank already integrates the input. Preserve the first peak
    // in a WASAPI packet instead of low-passing it a second time.
    if target >= current {
        return target;
    }
    let tau = 0.118 * decay;
    let v = current + (target - current) * (1.0 - (-seconds / tau).exp());
    if v < 0.001 { 0.0 } else { v }
}
impl Levels {
    pub fn update(&mut self, raw: &Self, dt: f32, decay: f32) {
        let decay = if decay.is_finite() {
            decay.clamp(0.3, 3.)
        } else {
            1.
        };
        self.peak = smoothed(self.peak, scale(raw.peak), dt, decay);
        // Compare bands with one another before logarithmic compression.
        // Otherwise a single loud tone also illuminates the skirts of all 15
        // neighbouring filters, making the spectrum look like a flat ribbon.
        let max_band = raw.bands.iter().copied().fold(FLOOR, f32::max);
        for (i, level) in self.bands.iter_mut().enumerate() {
            let value = raw.bands[i];
            let target = if value > FLOOR && value.is_finite() {
                let weight = 1.0 + 0.68 * i as f32 / (COUNT - 1) as f32;
                let relative = (value / max_band).sqrt();
                scale(value * weight) * (0.18 + 0.82 * relative)
            } else {
                0.
            };
            *level = smoothed(*level, target, dt, decay);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bass_mid_and_treble_select_different_bands_even_in_antiphase() {
        for rate in [44100, 48000, 96000] {
            for index in [1, 7, 13] {
                let mut analyzer = Analyzer::new(rate, 2);
                let mut raw = Levels::default();
                for i in 0..rate / 8 {
                    let v = 0.012
                        * (std::f32::consts::TAU * CENTERS[index] * i as f32 / rate as f32).sin();
                    analyzer.push(0, v, &mut raw);
                    analyzer.push(1, -v, &mut raw);
                }
                let strongest = raw
                    .bands
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .unwrap()
                    .0;
                assert_eq!(strongest, index);
                assert!(scale(raw.bands[index]) > 0.2);
            }
        }
    }
    #[test]
    fn bass_attack_registers_in_the_first_packet() {
        for frequency in [45., 66., 96., 140.] {
            let mut analyzer = Analyzer::new(48000, 1);
            let mut levels = Levels::default();
            let mut old = 0_f32;
            let mut first = 0_f32;
            let mut before = None;
            let mut after = None;
            for packet in 1..=12 {
                let mut raw = Levels::default();
                for n in 0..480 {
                    let t = ((packet - 1) * 480 + n) as f32 / 48000.;
                    let sample = 0.5 * (std::f32::consts::TAU * frequency * t).sin();
                    analyzer.push(0, sample, &mut raw);
                }
                levels.update(&raw, 0.01, 1.);
                let bass = levels.bands[..5].iter().copied().fold(0_f32, f32::max);
                if packet == 1 {
                    first = bass;
                }
                // Compare with the former 14 ms attack applied to the very
                // same filtered block. This excludes device and render time.
                old += (bass - old) * (1. - (-0.01_f32 / 0.014).exp());
                if bass >= 0.55 {
                    after.get_or_insert(packet * 10);
                }
                if old >= 0.55 {
                    before.get_or_insert(packet * 10);
                }
            }
            println!(
                "{frequency} Hz, first block {first:.3}, 55% level: previous {before:?} ms, current {after:?} ms"
            );
            assert!(first > 0.35);
            assert!(after.is_some_and(|ms| ms <= 20));
            assert!(before.unwrap() > after.unwrap());
        }
    }

    #[test]
    fn soft_music_registers_but_noise_below_floor_stays_dark() {
        let mut levels = Levels::default();
        let mut raw = Levels {
            peak: FLOOR * 0.8,
            bands: [FLOOR * 0.8; COUNT],
        };
        levels.update(&raw, 0.025, 1.);
        assert_eq!(levels.bands, [0.; COUNT]);
        assert_eq!(levels.peak, 0.);
        raw.peak = 0.0002;
        raw.bands[0] = raw.peak;
        levels.update(&raw, 0.016, 1.);
        assert!(levels.peak > 0.015 && levels.bands[0] > 0.015);
        assert_eq!(levels.bands[15], 0.);
    }

    #[test]
    fn measured_tones_stay_distinct_after_envelope_and_gain() {
        for index in [1, 7, 13] {
            let mut analyzer = Analyzer::new(48000, 1);
            let mut levels = Levels::default();
            for packet in 0..20 {
                let mut raw = Levels::default();
                for n in 0..720 {
                    let t = (packet * 720 + n) as f32 / 48000.;
                    analyzer.push(
                        0,
                        0.32 * (std::f32::consts::TAU * CENTERS[index] * t).sin(),
                        &mut raw,
                    );
                }
                levels.update(&raw, 0.015, 1.);
            }
            let main = levels.bands[index];
            assert!(main > 0.7);
            for (i, &value) in levels.bands.iter().enumerate() {
                if i.abs_diff(index) >= 5 {
                    assert!(value < main * 0.45, "{index} leaked into {i}: {value}");
                }
                if i != index {
                    assert!(value < main);
                }
            }
        }
    }

    #[test]
    fn loud_passages_keep_transient_headroom() {
        assert!(scale(1.) - scale(0.5) > 0.09);
        assert!(scale(0.5) - scale(0.2) > 0.16);
        assert!(scale(0.001) > 0.09);
        assert!(scale(2.) < 1.);
    }

    #[test]
    fn release_setting_scales_the_tail_but_never_attack() {
        let mut fast = Levels::default();
        let mut slow = Levels::default();
        let hit = Levels {
            peak: 0.12,
            bands: [0.12; COUNT],
        };
        fast.update(&hit, 0.02, 0.4);
        slow.update(&hit, 0.02, 2.);
        assert_eq!(fast.bands, slow.bands);
        for _ in 0..10 {
            fast.update(&Levels::default(), 0.016, 0.4);
            slow.update(&Levels::default(), 0.016, 2.);
        }
        assert!(slow.peak > fast.peak * 3.);
        slow.update(&hit, 0.02, f32::NAN);
        assert!(slow.peak.is_finite());
    }

    #[test]
    fn invalid_and_silent_input_do_not_leave_a_frozen_display() {
        let mut levels = Levels::default();
        let mut analyzer = Analyzer::new(48000, 1);
        analyzer.push(0, f32::NAN, &mut levels);
        analyzer.push(0, f32::INFINITY, &mut levels);
        assert_eq!(levels.peak, 0.0);
        analyzer.push(0, 0.4, &mut levels);
        assert!(levels.peak > 0.);
        for _ in 0..100 {
            levels.update(&Levels::default(), 0.016, 1.);
        }
        assert_eq!(levels.peak, 0.0);
        assert_eq!(levels.bands, [0.; COUNT]);
    }
}
