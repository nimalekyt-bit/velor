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
    Reopen,
    Detached,
    Icons(u64, Vec<Option<String>>),
    Release(Result<crate::updates::ResultState, String>),
    ReleaseProgress(u8),
    Stats(Option<RuntimeStatsSnapshot>),
}

#[allow(clippy::too_many_lines)]
pub fn run_webview(initial_tab: &str) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let releases = event_loop.create_proxy();
    let mut managed = std::env::var_os("VELOR_MANAGED_SETTINGS").is_some();
    if managed {
        let wake = event_loop.create_proxy();
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                if line == "open" && wake.send_event(UserEvent::Reopen).is_err() {
                    return;
                }
            }
            let _ = wake.send_event(UserEvent::Detached);
        });
    }
    let mut parked = false;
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
    let icons = event_loop.create_proxy();
    let mut pins = backend.pins();
    let mut generation = 0u64;
    load_icons(icons.clone(), generation, pins.clone());
    let init_script = format!(
        "window.__VELOR_GLASS__ = {native}; window.__VELOR_INIT__ = {};",
        backend.state_json()
    );
    let paths = VelorPaths::discover();
    let data_dir = if paths.config_dir.join("shared-settings.flag").is_file() {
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
    let mut icon_script = None::<String>;
    let mut ready = false;
    let mut last_response = Instant::now();
    let mut retries = 0u8;
    let mut failures = std::collections::VecDeque::<Instant>::new();
    let mut next_probe = Instant::now() + Duration::from_secs(3);
    let mut recovering = false;
    let mut pending_close = None::<Instant>;
    let reveal_deadline = Instant::now() + Duration::from_millis(6500);
    event_loop.run(move |event, _, control_flow| {
        let now=Instant::now();
        if pending_close.is_some_and(|deadline|now>=deadline){
            *control_flow=ControlFlow::Exit;
            return;
        }
        let wake=if shown{next_probe}else{reveal_deadline};
        *control_flow=if parked && pending_close.is_none(){
            ControlFlow::Wait
        }else{
            ControlFlow::WaitUntil(pending_close.map_or(wake,|deadline|deadline.min(wake)))
        };
        match event {
            Event::NewEvents(StartCause::Init) => {}
            Event::NewEvents(StartCause::ResumeTimeReached {..}) if shown && !parked=>{
                next_probe=now+Duration::from_secs(3);
                if window.is_minimized() || busy || !window.is_focused() || pending_close.is_some(){
                    last_response=now;
                }else if retries<2 {
                    if now.duration_since(last_response)>Duration::from_secs(12){
                        failures.retain(|t|now.duration_since(*t)<Duration::from_secs(60));
                        if failures.len()<2{
                            failures.push_back(now);
                            recovering=true;
                            retries+=1;
                            last_response=now;
                            let _=webview.reload();
                        }
                    }else{
                        let _=webview.evaluate_script("window.ipc.postMessage(JSON.stringify({cmd:'alive'}))");
                    }
                }
                *control_flow=ControlFlow::WaitUntil(pending_close.map_or(next_probe,|t|t.min(next_probe)));
            }
            Event::UserEvent(UserEvent::Detached)=>{
                managed=false;
                if parked{*control_flow=ControlFlow::Exit;}
            }
            Event::UserEvent(UserEvent::Reopen)=>{
                last_response=Instant::now();
                if parked{
                    parked=false;
                    next_probe=now+Duration::from_secs(3);
                    *control_flow=ControlFlow::WaitUntil(next_probe);
                    let _=webview.evaluate_script("window.__parked=false;window.dispatchEvent(new Event('velor-reopen'))");
                    let script=backend.reload_if_changed();
                    if pins!=backend.pins(){
                        pins=backend.pins();
                        generation=generation.wrapping_add(1);
                        icon_script=None;
                        backend.set_icons(Vec::new());
                        let _=webview.evaluate_script(&format!("window.__velorHydrate({});window.VelorStage.rebuildIcons()",backend.state_json()));
                        load_icons(icons.clone(),generation,pins.clone());
                    }else if let Some(script)=script{let _=webview.evaluate_script(&script);}
                }
                if ready{window.set_minimized(false);window.set_visible(true);window.set_focus();}
            }
            Event::UserEvent(UserEvent::Icons(id,list)) if id==generation=>{
                if let Ok(json)=serde_json::to_string(&list){
                    let script=format!("window.__velorIcons({json})");
                    if ready{let _=webview.evaluate_script(&script);}else{icon_script=Some(script);}
                }
                backend.set_icons(list);
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) if !shown => {
                shown = true;
                next_probe=now+Duration::from_secs(3);
                *control_flow=ControlFlow::WaitUntil(next_probe);
                window.set_visible(true);
                window.set_focus();
            }
            Event::UserEvent(UserEvent::Stats(stats)) => {
                backend.stats = stats;
                if let Ok(json) = serde_json::to_string(&backend.stats) {
                    let _ = webview.evaluate_script(&format!("window.__velorStats({json})"));
                }
            }
            Event::UserEvent(UserEvent::ReleaseProgress(pct)) => {
                let _ = webview.evaluate_script(&format!(
                    "window.__velorRelease([\"getting\",null,true,{pct}])"
                ));
            }
            Event::UserEvent(UserEvent::Release(outcome))=>{
                busy=false;
                let mut exit_after=false;
                let reply=match outcome{
                    Ok(crate::updates::ResultState::Available(info))=>{
                        let value=serde_json::json!(["available",info.version,info.in_app]);
                        offered=Some(info);
                        value
                    }
                    Ok(crate::updates::ResultState::Current)=>serde_json::json!(["current"]),
                    Ok(crate::updates::ResultState::Applying(v))=>{
                        exit_after=true;
                        serde_json::json!(["applying",v])
                    }
                    Ok(crate::updates::ResultState::Opened)=>serde_json::json!(["opened"]),
                    Err(_)=>serde_json::json!(["failed"]),
                };
                let _=webview.evaluate_script(&format!("window.__velorRelease({reply})"));
                if exit_after {
                    std::thread::sleep(Duration::from_millis(250));
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                    let cmd = msg.get("cmd").and_then(Value::as_str).unwrap_or("");
                    last_response=Instant::now();
                    if cmd=="close" || cmd=="close_cancelled"{pending_close=None;}
                    match cmd {
                        "alive"=>{},
                        "ready" if recovering=>{
                            recovering=false;
                            ready=true;
                            retries=0;
                            let _=backend.reload_if_changed();
                            if pins!=backend.pins(){
                                pins=backend.pins();
                                generation=generation.wrapping_add(1);
                                backend.set_icons(Vec::new());
                                load_icons(icons.clone(),generation,pins.clone());
                            }
                            let _=webview.evaluate_script(&format!("window.__velorHydrate({});window.VelorStage.rebuildIcons()",backend.state_json()));
                            let _=ipc.send(IpcCommand::GetStats);
                        }
                        "check_release"|"get_release" if !busy=>{
                            let download=cmd=="get_release";
                            let info=offered.take();
                            let proxy=releases.clone();
                            busy=true;
                            std::thread::spawn(move||{
                                let result=if download{
                                    let pxy=proxy.clone();
                                    info.ok_or_else(||"missing offer".to_owned()).and_then(|offer|{
                                        crate::updates::fetch(offer, move |pct| {
                                            let _=pxy.send_event(UserEvent::ReleaseProgress(pct));
                                        })
                                    })
                                }else{crate::updates::check()};
                                let _=proxy.send_event(UserEvent::Release(result));
                            });
                        }
                        "get_stats" if !parked => {
                            let _ = ipc.send(IpcCommand::GetStats);
                        }
                        "ready" => {
                            ready=true;
                            if let Some(script)=icon_script.take(){let _=webview.evaluate_script(&script);}
                            let _ = ipc.send(IpcCommand::GetStats);
                            if !shown {
                                shown = true;
                                next_probe=now+Duration::from_secs(3);
                                *control_flow=ControlFlow::WaitUntil(next_probe);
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
                        "close" if managed && ready && !busy=>{
                            parked=true;
                            window.set_visible(false);
                            *control_flow=ControlFlow::Wait;
                            let _=webview.evaluate_script("window.__parked=true;window.dispatchEvent(new Event('velor-park'))");
                        }
                        "close" => *control_flow = ControlFlow::Exit,
                        _ => {
                            if let Some(js) = backend.apply_action(&msg) {
                                if cmd=="save" && pending_close.is_some(){
                                    // A completed synchronous write gets a fresh JS acknowledgement window.
                                    pending_close=if js.contains("__velorError"){None}else{Some(Instant::now()+Duration::from_secs(5))};
                                }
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
                let deadline=*pending_close.get_or_insert(now+Duration::from_secs(5));
                *control_flow=ControlFlow::WaitUntil(wake.min(deadline));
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
fn load_icons(
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    generation: u64,
    pins: Vec<String>,
) {
    if pins.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("velor-preview-icons".into())
        .spawn(move || {
            let list = pins
                .iter()
                .map(|p| crate::backend::extract_preview_icon(p))
                .collect();
            let _ = proxy.send_event(UserEvent::Icons(generation, list));
        });
}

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
