use render_engine::D2DOverlayRenderer;
use win_platform::window_tracker::TrackedWindow;

pub(super) fn make(
    window: &TrackedWindow,
    index: usize,
    total: usize,
    width: f32,
    scale: f32,
    overlay: &D2DOverlayRenderer,
) -> (String, String) {
    let name = std::path::Path::new(&window.exe_path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let limit = (width - 64.) * scale;
    let title = fit(&window.title, "", limit, |s| {
        overlay.measure_text_width(s, 12. * scale, true)
    });
    let suffix = format!("  ·  {}/{}", index + 1, total);
    let detail = fit(&name, &suffix, limit, |s| {
        overlay.measure_text_width(s, 10.5 * scale, false)
    });
    (title, detail)
}

// Retain the unique window position even when names are identical or very long.
// Layout is computed once on binding, not on each animation frame.
fn fit(text: &str, suffix: &str, width: f32, measure: impl Fn(&str) -> Option<f32>) -> String {
    let fits = |s: &str| measure(s).unwrap_or_else(|| s.chars().count() as f32 * 8.) <= width;
    let mut chars = text.chars().take(129).collect::<Vec<_>>();
    if chars.len() <= 128 {
        let full = format!("{text}{suffix}");
        if fits(&full) {
            return full;
        }
    }
    chars.truncate(128);
    let candidate = |n: usize| format!("{}…{}", chars[..n].iter().collect::<String>(), suffix);
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&candidate(mid)) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 && !fits(&candidate(0)) {
        return suffix.trim().to_owned();
    }
    candidate(lo)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncation_preserves_unicode_and_counter() {
        let measure = |s: &str| Some(s.chars().count() as f32);
        assert_eq!(fit("Редактор", "", 12., measure), "Редактор");
        assert_eq!(fit("🪟Окно", "", 3., measure), "🪟О…");
        assert_eq!(fit("Browser", "  12/14", 10., measure), "Br…  12/14");
        assert_eq!(fit("a", "", 0., measure), "");
    }
}
