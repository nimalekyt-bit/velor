use super::RenderContext;
use win_platform::icons::extract_window_icon_styled;

pub(super) fn ensure_icon_uploaded(
    app: &core_types::AppItem,
    uniform_squircle: bool,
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
    if (changed || rctx.icon_cache.get(exe_path).is_none())
        && let Some(extracted) = extract_window_icon_styled(
            exe_path,
            app.primary_hwnd,
            &app.title,
            128,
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
