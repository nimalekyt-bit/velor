use super::RenderContext;
use win_platform::icons::extract_window_icon_styled;

pub(super) fn ensure_icon_uploaded(
    app: &core_types::AppItem,
    uniform_squircle: bool,
    peak_px: f32,
    rctx: &mut RenderContext,
) {
    let exe_path = &app.exe_path;
    // Spotlight and the switcher use the executable as their texture key.
    // Replace the host entry when a different packaged window becomes primary.
    thread_local! {
        static FRAME: std::cell::Cell<Option<core_types::WindowId>> = const { std::cell::Cell::new(None) };
    }
    let changed = std::path::Path::new(exe_path)
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("ApplicationFrameHost.exe"))
        && FRAME.replace(app.primary_hwnd) != app.primary_hwnd;
    // Size for the entire spring excursion, not its instantaneous value.
    let side = if peak_px > 96. { 256 } else { 128 };
    if (changed || !rctx.icon_cache.touch_at_least(exe_path, side))
        && let Some(extracted) = extract_window_icon_styled(
            exe_path,
            app.primary_hwnd,
            &app.title,
            side,
            uniform_squircle,
        )
    {
        let _ = rctx.icon_cache.insert_or_replace(
            &rctx.gpu.device,
            exe_path,
            extracted.width,
            extracted.height,
            &extracted.pixels_rgba,
        );
    }
}

pub(super) fn placement(
    guard: &crate::state::VelorAppState,
    idx: usize,
    [px, py]: [f32; 2],
    sz_dip: f32,
    base: f32,
    scale: f32,
    elevation: f32,
) -> ([f32; 2], f32) {
    let size = sz_dip * scale;
    let stable =
        (sz_dip - base).abs() < 0.01 && elevation < 0.001 && guard.hide_spring.value.abs() < 0.001;
    let (pos, size) = if stable {
        ([px.round(), py.round()], size.round())
    } else {
        ([px, py], size)
    };
    let pos = crate::sound::icon_position(guard, idx, pos, scale);
    (pos, size)
}
