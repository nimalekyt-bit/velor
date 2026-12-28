use config::VelorPaths;
use ipc::client::send_command_via_file;
use ipc::{IpcCommand, IpcResponse, RuntimeStatsSnapshot};
use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use win_platform::glass_window::apply_dwm_acrylic_glass;
use win_platform::image_decode::decode_bytes_scaled_rgba;
use wry::http::{Response, StatusCode};
use wry::{WebContext, WebViewBuilder};

use crate::backend::{SettingsBackend, serve_asset};

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/branding/velor-icon.png");

enum UserEvent {
    Ipc(String),
    Release(Result<crate::updates::ResultState, String>),
    Stats(Option<RuntimeStatsSnapshot>),
}

#[allow(clippy::too_many_lines)]
pub fn run_webview(initial_tab: &str) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let releases = event_loop.create_proxy();
    let mut busy = false;
    let mut offered = None;

    let icon = decode_bytes_scaled_rgba(LOGO_PNG, 64, 64)
        .and_then(|rgba| Icon::from_rgba(rgba, 64, 64).ok());

    let window = WindowBuilder::new()
        .with_title("Velor Settings")
        .with_inner_size(LogicalSize::new(1040.0, 720.0))
        .with_min_inner_size(LogicalSize::new(860.0, 560.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_no_redirection_bitmap(true)
        .with_visible(false)
        .with_window_icon(icon)
        .build(&event_loop)
        .map_err(|e| format!("create settings window: {e}"))?;

    // Apply true Windows 11 Acrylic frosted blur-behind + smooth rounded corners!
    let native = apply_dwm_acrylic_glass(window.hwnd())
        && std::env::var_os("VELOR_SOLID_SETTINGS").is_none();

    let ipc = start_ipc_worker(event_loop.create_proxy())?;
    let mut backend = SettingsBackend::new(initial_tab, ipc.clone());
    let init_script = format!(
        "window.__VELOR_GLASS__ = {native}; window.__VELOR_INIT__ = {};",
        backend.state_json()
    );
    let paths = VelorPaths::discover();
    let data_dir = if paths.is_portable && paths.config_dir.join("shared-settings.flag").is_file() {
        // Preserve local sound presets across portable test directories.
        paths.config_dir.join("webview2")
    } else {
        paths.data_dir.join("webview2")
    };
    let _ = std::fs::create_dir_all(&data_dir);
    let mut web_context = WebContext::new(Some(data_dir));

    let scenes = crate::preview::worker();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        // The host and browser must both pass alpha through to DWM.
        .with_transparent(native)
        .with_background_color(if native {
            (0, 0, 0, 0)
        } else {
            (12, 22, 38, 255)
        })
        .with_initialization_script(&init_script)
        .with_asynchronous_custom_protocol("velor".into(), move |_id, request, responder| {
            if request.uri().path() == "/scene.rgba" {
                crate::preview::request(
                    &scenes,
                    request.uri().query().unwrap_or_default(),
                    responder,
                );
                return;
            }
            let raw = request.uri().path().trim_start_matches('/');
            let (body, mime) = serve_asset(raw);
            let status = if body.is_empty() {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            };
            let response = Response::builder()
                .status(status)
                .header("Content-Type", mime)
                .header("Cache-Control", "no-store")
                .body(body)
                .unwrap_or_else(|_| Response::new(Vec::new()));
            responder.respond(response);
        })
        .with_ipc_handler(move |req| {
            let _ = proxy.send_event(UserEvent::Ipc(req.body().to_owned()));
        })
        .with_url("http://velor.localhost/index.html")
        .build(&window)
        .map_err(|e| format!("create webview2: {e}"))?;

    // Keep the window hidden until the WebView2 page has painted its first frame and sent
    // `{"cmd":"ready"}`. Showing earlier exposes the uninitialized white surface (white flash).
    let mut shown = false;
    let reveal_deadline = Instant::now() + Duration::from_millis(6500);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = if shown {
            ControlFlow::Wait
        } else {
            ControlFlow::WaitUntil(reveal_deadline)
        };
        match event {
            Event::NewEvents(StartCause::Init) => {}
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) if !shown => {
                shown = true;
                window.set_visible(true);
                window.set_focus();
            }
            Event::UserEvent(UserEvent::Stats(stats)) => {
                backend.stats = stats;
                if let Ok(json) = serde_json::to_string(&backend.stats) {
                    let _ = webview.evaluate_script(&format!("window.__velorStats({json})"));
                }
            }
            Event::UserEvent(UserEvent::Release(outcome))=>{
                busy=false;
                let reply=match outcome{
                    Ok(crate::updates::ResultState::Available(info))=>{
                        let value=serde_json::json!(["available",info.version,info.portable]);
                        offered=Some(info);
                        value
                    }
                    Ok(crate::updates::ResultState::Current)=>serde_json::json!(["current"]),
                    Ok(crate::updates::ResultState::Opened)=>serde_json::json!(["opened"]),
                    Err(_)=>serde_json::json!(["failed"]),
                };
                let _=webview.evaluate_script(&format!("window.__velorRelease({reply})"));
            }
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                    let cmd = msg.get("cmd").and_then(Value::as_str).unwrap_or("");
                    match cmd {
                        "check_release"|"get_release" if !busy=>{
                            let download=cmd=="get_release";
                            let info=offered.take();
                            let proxy=releases.clone();
                            busy=true;
                            std::thread::spawn(move||{
                                let result=if download{
                                    info.ok_or_else(||"missing offer".to_owned()).and_then(crate::updates::fetch)
                                }else{crate::updates::check()};
                                let _=proxy.send_event(UserEvent::Release(result));
                            });
                        }
                        "get_stats" => {
                            let _ = ipc.send(IpcCommand::GetStats);
                        }
                        "ready" => {
                            let _ = ipc.send(IpcCommand::GetStats);
                            if !shown {
                                shown = true;
                                window.set_visible(true);
                                window.set_focus();
                            }
                        }
                        "edge_resize" if !window.is_maximized() => {
                            if let Some(edge) =
                                resize_edge(msg["edge"].as_str().unwrap_or_default())
                            {
                                let _ = window.drag_resize_window(edge);
                            }
                        }
                        "drag" => {
                            let _ = window.drag_window();
                        }
                        "minimize" => window.set_minimized(true),
                        "toggle_max" => window.set_maximized(!window.is_maximized()),
                        "close" => *control_flow = ControlFlow::Exit,
                        _ => {
                            if let Some(js) = backend.apply_action(&msg) {
                                let _ = webview.evaluate_script(&js);
                            }
                        }
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                let _ = webview.evaluate_script(if window.is_maximized() {
                    "document.documentElement.classList.add('maximized')"
                } else {
                    "document.documentElement.classList.remove('maximized')"
                });
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Use the same save handshake as the custom close button.
                if webview.evaluate_script("if(window.__velorRequestClose){window.__velorRequestClose()}else{window.ipc.postMessage(JSON.stringify({cmd:'close'}))}").is_err(){
                    *control_flow=ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}

// A stalled or stopped dock must not freeze WebView2. Coalesce requests that
// arrived while the client was waiting for a response.
fn start_ipc_worker(
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
) -> Result<mpsc::Sender<IpcCommand>, String> {
    let endpoint = VelorPaths::discover().data_dir.join("ipc.endpoint");
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("settings-ipc".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut reload = false;
                let mut stats = false;
                for request in std::iter::once(first).chain(rx.try_iter()) {
                    reload |= request == IpcCommand::ReloadConfig;
                    stats |= request == IpcCommand::GetStats;
                }
                if reload {
                    let _ = send_command_via_file(&endpoint, &IpcCommand::ReloadConfig);
                }
                if stats {
                    let value = match send_command_via_file(&endpoint, &IpcCommand::GetStats) {
                        Ok(IpcResponse::Stats(snapshot)) => Some(snapshot),
                        _ => None,
                    };
                    if proxy.send_event(UserEvent::Stats(value)).is_err() {
                        break;
                    }
                }
            }
        })
        .map_err(|err| err.to_string())?;
    Ok(tx)
}

fn resize_edge(edge: &str) -> Option<tao::window::ResizeDirection> {
    use tao::window::ResizeDirection::*;
    Some(match edge {
        "n" => North,
        "s" => South,
        "e" => East,
        "w" => West,
        "ne" => NorthEast,
        "nw" => NorthWest,
        "se" => SouthEast,
        "sw" => SouthWest,
        _ => return None,
    })
}
#[test]
fn only_known_resize_edges_are_handled() {
    for e in ["n", "s", "e", "w", "nw", "ne", "sw", "se"] {
        assert!(resize_edge(e).is_some());
    }
    assert!(resize_edge("").is_none());
}
