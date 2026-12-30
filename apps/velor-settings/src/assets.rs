//! Allow-list of built-in settings resources served by the WebView2 protocol.
use win_platform::wallpaper::resolve_bundled_wallpaper;

const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "application/javascript; charset=utf-8";

macro_rules! ui {
    ($path:literal, $mime:expr) => {
        (include_bytes!(concat!("../ui/", $path)).to_vec(), $mime)
    };
}

pub fn serve_asset(path: &str) -> (Vec<u8>, &'static str) {
    match path {
        "index.html" | "" => ui!("index.html", "text/html; charset=utf-8"),
        "assets/design/tokens.css" => (
            include_bytes!("../../../assets/design/tokens.css").to_vec(),
            CSS,
        ),
        "contrast.css" => ui!("contrast.css", CSS),
        "finder.css" => ui!("finder.css", CSS),
        "gallery.css" => ui!("gallery.css", CSS),
        "glass.css" => ui!("glass.css", CSS),
        "prism.css" => ui!("prism.css", CSS),
        "signature.css" => ui!("signature.css", CSS),
        "sound.css" => ui!("sound.css", CSS),
        "style.css" => ui!("style.css", CSS),
        "app.js" => ui!("app.js", JS),
        "auto-profiles.js" => ui!("auto-profiles.js", JS),
        "appearance.js" => ui!("appearance.js", JS),
        "controls.js" => ui!("controls.js", JS),
        "effects.js" => ui!("effects.js", JS),
        "finder.js" => ui!("finder.js", JS),
        "icons.js" => ui!("icons.js", JS),
        "live-stage.js" => ui!("live-stage.js", JS),
        "model.js" => ui!("model.js", JS),
        "stacks.js" => ui!("stacks.js", JS),
        "widgets.js" => ui!("widgets.js", JS),
        "pages.js" => ui!("pages.js", JS),
        "prism.js" => ui!("prism.js", JS),
        "sound.js" => ui!("sound.js", JS),
        "stage-audio.js" => ui!("stage-audio.js", JS),
        "telemetry.js" => ui!("telemetry.js", JS),
        "assets/sonoma.jpg" => (
            include_bytes!("../../../assets/wallpapers/sonoma_horizon.jpg").to_vec(),
            "image/jpeg",
        ),
        "assets/logo.png" => (
            include_bytes!("../../../assets/branding/velor-icon.png").to_vec(),
            "image/png",
        ),
        "assets/branding/wizard_banner.bmp" => (
            include_bytes!("../../../assets/branding/wizard_banner.bmp").to_vec(),
            "image/bmp",
        ),
        "assets/previews/live_mesh.png" => (
            include_bytes!("../../../assets/previews/live_mesh.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_aurora.png" => (
            include_bytes!("../../../assets/previews/live_aurora.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_rain.png" => (
            include_bytes!("../../../assets/previews/live_rain.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_stars.png" => (
            include_bytes!("../../../assets/previews/live_stars.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_sakura.png" => (
            include_bytes!("../../../assets/previews/live_sakura.png").to_vec(),
            "image/png",
        ),
        "assets/previews/live_winter.png" => (
            include_bytes!("../../../assets/previews/live_winter.png").to_vec(),
            "image/png",
        ),
        other => {
            if let Some(id) = other
                .strip_prefix("assets/wallpapers/")
                .and_then(|s| s.strip_suffix(".jpg"))
                && let Some(p) = resolve_bundled_wallpaper(id)
                && let Ok(bytes) = std::fs::read(p)
            {
                return (bytes, "image/jpeg");
            }
            (Vec::new(), "application/octet-stream")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_module_imports_are_embedded() {
        let mut pending = vec!["app.js".to_owned()];
        let mut visited = HashSet::new();
        while let Some(name) = pending.pop() {
            if !visited.insert(name.clone()) {
                continue;
            }
            let (body, mime) = serve_asset(&name);
            assert!(!body.is_empty(), "{name}");
            assert_eq!(mime, JS);
            let module = std::str::from_utf8(&body).unwrap();
            for line in module.lines().filter(|line| line.starts_with("import ")) {
                let path = line.split('"').nth(1).expect("quoted module path");
                pending.push(path.strip_prefix("./").expect("local import").to_owned());
            }
        }
        assert!(visited.contains("live-stage.js"));
        assert!(visited.contains("effects.js"));
    }
}
