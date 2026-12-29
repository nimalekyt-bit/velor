//! Constant-buffer tail shared by the dock and the top bar. Keep the original
//! prefix binary-compatible with third-party materials.
use crate::state::VelorAppState;
use config::AnimationPreset;

pub fn parameters(g: &VelorAppState, header: bool) -> [[f32; 4]; 4] {
    let cfg = &g.config;
    let enabled = if header {
        cfg.audio_header
    } else {
        cfg.audio_reactive_dock
    };
    if !enabled
        || (header && cfg.top_bar_transparent)
        || g.safe_mode
        || g.session_locked
        || g.audio_peak <= 0.015
        || cfg.spectrum_strength <= 0.
    {
        return [[0.; 4]; 4];
    }
    let mode = match cfg.sound_surface.as_str() {
        "liquid" => 1.,
        "flow" => 2.,
        "gravity" => 3.,
        "aurora" => 4.,
        "stardust" => 5.,
        "mercury" => 6.,
        "echo" => 7.,
        _ => return [[0.; 4]; 4],
    };
    let still = cfg.animation_preset == AnimationPreset::ReduceMotion;
    let motion = if still { 0. } else { 1. };
    let [r, gc, b] = g.sound.palette.map(|v| v.clamp(0., 1.));
    let energy = g.sound.scaled(cfg, true);
    let gain = cfg.spectrum_strength.clamp(0., 1.5) * motion;
    [
        energy,
        [
            g.sound.phase * motion,
            cfg.sound_deform.clamp(0., 2.) * motion,
            if header { -mode } else { mode },
            cfg.sound_travel.clamp(0., 2.) * motion,
        ],
        [r, gc, b, g.sound.origin.clamp(0., 1.)],
        std::array::from_fn(|i| (g.sound.wave(i as f32 / 3.) * gain).clamp(0., 1.)),
    ]
}
