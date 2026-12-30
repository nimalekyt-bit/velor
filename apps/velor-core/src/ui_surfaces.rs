use config::ThemeConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::{
    D2DOverlayRenderer, DCompSurface, GpuDevice, PanelRenderEngine, RenderScheduler,
};
use std::path::{Path, PathBuf};
use tray_widgets::system_tray_bridge::SystemTrayBridge;
use win_platform::appbar::WorkAreaReservation;
use win_platform::window_host::HostWindow;

use crate::auto_profiles::AutoProfileController;
use crate::calendar_popover::CalendarPopover;
use crate::context_menus::{
    apply_popup_action, build_dock_items, build_file_popup_items, build_system_popup_items,
    build_view_popup_items, build_windows_popup_items,
};
use crate::control_center::ControlCenterPopup;
use crate::event_dispatch::is_optical;
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_popup::GlassPopupMenu;
use crate::multi_monitor::MultiMonitorManager;

use crate::onboarding_window::OnboardingWindow;
use crate::osd_popup::VolumeOsdPopup;
use crate::preview_manager::PreviewManager;
use crate::settings_window::SettingsWindow;
use crate::spotlight::SpotlightPopup;
use crate::stack_popover::StackPopover;
use crate::state::VelorAppState;
use crate::theme_morph::ThemeMorpher;
use crate::top_bar::{TopBarAction, TopBarController, TopZone};
use crate::tray_popover::TrayPopover;

use crate::autostart::WorkAreaSignature;

pub struct UiSurfaces {
    pub notifications: Option<crate::notification_panel::NotificationPanel>,
    pub snap: crate::snap_overlay::SnapOverlay,
    pub top_bar: Option<TopBarController>,
    privacy_watch: Option<win_platform::privacy::PrivacyWatch>,
    network: Option<tray_widgets::network::Connectivity>,
    watching: bool,
    pub multi_mon: MultiMonitorManager,
    pub previews: PreviewManager,
    pub popup_monitor: Option<MonitorInfo>,
    pub popup: Option<GlassPopupMenu>,
    pub control_center: Option<ControlCenterPopup>,
    pub spotlight: Option<SpotlightPopup>,
    pub calendar: Option<CalendarPopover>,
    pub settings: Option<SettingsWindow>,
    warm: Option<std::process::Child>,
    pub onboarding: Option<OnboardingWindow>,
    pub onboarding_checked: bool,
    pub auto_profiles: AutoProfileController,
    pub tray_popover: Option<TrayPopover>,
    pub stack_popover: Option<StackPopover>,
    pub volume_osd: VolumeOsdPopup,
    pub popup_dismiss: crate::popup_dismiss::PopupDismissGuard,
    pub theme_morph: ThemeMorpher,
    pub live_bg: crate::live_wallpaper::LiveWallpaperController,
    pub audio_meter: tray_widgets::audio_meter::AudioPeakMeter,
    pub tray_bridge: SystemTrayBridge,
    pub work_area: WorkAreaReservation,
    pub work_schedule: crate::autostart::WorkAreaSchedule,
    pub retry_work_area: bool,
    pub last_work_guard: Option<std::time::Instant>,
    pub prev_work_sig: Option<WorkAreaSignature>,
    pub watchdog: Option<crate::autostart::Watchdog>,
}

impl UiSurfaces {
    pub fn has_open_overlay(&self) -> bool {
        self.popup.is_some()
            || self.control_center.is_some()
            || self.spotlight.is_some()
            || self.calendar.is_some()
            || self.settings.is_some()
            || self.onboarding.is_some()
            || self.tray_popover.is_some()
            || self.stack_popover.is_some()
            || self.notifications.is_some()
    }
    pub fn has_animated_overlay(&self) -> bool {
        self.popup.is_some()
            || self.control_center.as_ref().is_some_and(|p| p.animating())
            || self.spotlight.is_some()
            || self.calendar.as_ref().is_some_and(|p| p.animating())
            || self.settings.is_some()
            || self.onboarding.is_some()
            || self.tray_popover.as_ref().is_some_and(|p| p.animating())
            || self.stack_popover.as_ref().is_some_and(|p| p.animating())
    }

    pub fn drop_all_gpu_surfaces(&mut self) {
        self.snap.clear();
        self.notifications = None;
        self.live_bg.clear();
        self.top_bar = None;
        self.multi_mon.clear_bars();
        self.previews.clear();
        self.popup = None;
        self.control_center = None;
        self.spotlight = None;
        self.calendar = None;
        self.settings = None;
        self.onboarding = None;
        self.tray_popover = None;
        self.stack_popover = None;
        self.volume_osd.reset();
    }

    pub fn new(smoke_test: bool) -> Self {
        Self {
            notifications: None,
            snap: Default::default(),
            top_bar: None,
            privacy_watch: None,
            network: None,
            watching: false,
            multi_mon: MultiMonitorManager::new(),
            previews: PreviewManager::new(),
            popup_monitor: None,
            popup: None,
            control_center: None,
            spotlight: None,
            calendar: None,
            settings: None,
            warm: None,
            onboarding: None,
            onboarding_checked: false,
            auto_profiles: AutoProfileController::new(),
            tray_popover: None,
            stack_popover: None,
            volume_osd: VolumeOsdPopup::new(),
            popup_dismiss: crate::popup_dismiss::PopupDismissGuard::new(),
            theme_morph: ThemeMorpher::new(),
            live_bg: crate::live_wallpaper::LiveWallpaperController::new(),
            audio_meter: tray_widgets::audio_meter::AudioPeakMeter::start(!smoke_test),
            tray_bridge: SystemTrayBridge::start(!smoke_test),
            work_area: WorkAreaReservation::default(),
            work_schedule: Default::default(),
            retry_work_area: false,
            last_work_guard: None,
            prev_work_sig: None,
            watchdog: None,
        }
    }
}

mod init;
pub use init::init_render_context;

pub use crate::autostart::{
    ensure_watchdog_spawned, log_startup_info, shutdown_surfaces_and_restore, sync_work_area,
};

#[allow(clippy::too_many_arguments)]
pub fn step_secondary_surfaces(
    smoke_test: bool,
    locales_dir: &Path,
    i18n: &mut I18nService,
    dt: f32,
    time_sec: f32,
    mon: &MonitorInfo,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> (bool, bool) {
    if guard.config.layout == LayoutMode::DualBar {
        if surfaces.top_bar.is_none() {
            surfaces.top_bar = TopBarController::create(mon, i18n, smoke_test, guard, rctx).ok();
        }
    } else {
        surfaces.top_bar = None;
    }

    sync_sources(smoke_test, guard, surfaces);
    surfaces.snap.tick(smoke_test, guard, theme, rctx);
    sync_music(guard, theme, rctx, surfaces, dt, smoke_test);
    surfaces.live_bg.tick(
        smoke_test,
        dt,
        time_sec,
        &guard.monitors,
        guard,
        theme,
        guard.audio_peak,
        rctx,
    );
    if guard.backdrop_refresh_requested {
        guard.backdrop_refresh_requested = false;
        if !rctx.use_capture {
            if let Some(ref mut bar) = surfaces.top_bar {
                bar.refresh_static_capture(&rctx.gpu, guard);
            }
            surfaces.multi_mon.refresh_backdrops(&rctx.gpu, guard);
        }
    }
    let osd_active = tick_bars(
        smoke_test, dt, time_sec, mon, i18n, guard, theme, rctx, surfaces,
    );
    if !smoke_test
        && !surfaces.onboarding_checked
        && !guard.safe_mode
        && !guard.session_locked
        && !guard.game_guard_paused
    {
        surfaces.onboarding_checked = true;
        surfaces.onboarding = crate::onboarding::welcome(mon, guard, rctx);
    }
    if surfaces.auto_profiles.tick(guard, theme) {
        rctx.scheduler.request_redraw();
    }
    handle_open_requests(mon, i18n, guard, theme, rctx, surfaces);
    if !smoke_test {
        crate::popup_dismiss::check_and_dismiss_popups(surfaces);
    }
    let preview_active = surfaces
        .previews
        .tick(smoke_test, dt, time_sec, mon, i18n, guard, theme, rctx);
    let (popups_active, exit_req) = step_open_popups(
        dt,
        time_sec,
        locales_dir,
        i18n,
        guard,
        theme,
        rctx,
        surfaces,
    );
    (
        preview_active || popups_active || osd_active,
        exit_req || guard.updater.is_launched(),
    )
}

mod bars;
use bars::tick_bars;

fn dispatch_top_bar_action(
    mon: &MonitorInfo,
    act: TopBarAction,
    i18n: &I18nService,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    surfaces.popup_monitor = Some(mon.clone());
    match act {
        TopBarAction::OpenMenu(zone, sx, sy) => {
            dismiss_transient_popups(surfaces);
            let items = match zone {
                TopZone::File => build_file_popup_items(i18n),
                TopZone::View => build_view_popup_items(i18n, guard),
                TopZone::Windows => build_windows_popup_items(i18n, guard),
                _ => build_system_popup_items(i18n, guard),
            };
            surfaces.popup = GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
        }
        TopBarAction::OpenDockMenu(sx, sy) => {
            dismiss_transient_popups(surfaces);
            let items = build_dock_items(i18n, guard);
            surfaces.popup = GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
        }
        TopBarAction::ToggleControlCenter => guard.toggle_control_center_requested = true,
        TopBarAction::ToggleSpotlight => guard.toggle_spotlight_requested = true,
        TopBarAction::ToggleCalendar => guard.toggle_calendar_requested = true,
        TopBarAction::ToggleNotifications => guard.toggle_notifications_requested = true,
        TopBarAction::OpenSettings => guard.open_settings_requested = true,
        TopBarAction::ShowOutputs => guard.show_outputs_requested = true,
        TopBarAction::ToggleTray(anchor_x) => guard.toggle_tray_requested = Some(anchor_x),
        TopBarAction::DismissPopups => dismiss_all_popups(surfaces),
    }
}

mod requests;
use requests::{dismiss_all_popups, dismiss_transient_popups, handle_open_requests};

#[allow(clippy::too_many_arguments)]
fn step_open_popups(
    dt: f32,
    time_sec: f32,
    locales_dir: &Path,
    i18n: &mut I18nService,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> (bool, bool) {
    let mut exit_req = false;
    if let Some(ref mut pop) = surfaces.popup {
        let (chosen, closed) = pop.update_and_render(dt, time_sec, theme, guard, rctx);
        if let Some(action) = chosen {
            exit_req |= apply_popup_action(action, guard, theme);
        }
        if closed {
            surfaces.popup = None;
        }
    }
    if let Some(ref mut cc) = surfaces.control_center
        && cc.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.control_center = None;
    }
    if let Some(ref mut sp) = surfaces.spotlight
        && sp.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.spotlight = None;
    }
    if let Some(ref mut cal) = surfaces.calendar
        && cal.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.calendar = None;
    }
    if let Some(ref mut win) = surfaces.settings
        && win.update_and_render(dt, time_sec, locales_dir, i18n, guard, theme, rctx)
    {
        surfaces.settings = None;
    }
    if let Some(ref mut ob) = surfaces.onboarding
        && ob.update_and_render(dt, time_sec, locales_dir, i18n, guard, theme, rctx)
    {
        surfaces.onboarding = None;
    }
    if let Some(ref mut pop) = surfaces.tray_popover
        && pop.update_and_render(
            dt,
            time_sec,
            i18n,
            &surfaces.tray_bridge,
            guard,
            theme,
            rctx,
        )
    {
        surfaces.tray_popover = None;
    }
    if let Some(ref mut pop) = surfaces.stack_popover
        && pop.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.stack_popover = None;
    }
    if let Some(panel) = &mut surfaces.notifications
        && panel.tick(dt, i18n, guard, theme, rctx)
    {
        surfaces.notifications = None;
    }
    let any = surfaces.has_animated_overlay()
        || surfaces
            .notifications
            .as_ref()
            .is_some_and(|p| p.animating());
    (any, exit_req)
}

#[allow(clippy::too_many_arguments)]
pub fn update_bounds_and_capture(
    smoke_test: bool,
    host: &HostWindow,
    material: MaterialKind,
    next_bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let bounds_changed = next_bounds != *current_bounds;
    let force_bg = guard.backdrop_refresh_requested;
    if bounds_changed {
        *current_bounds = next_bounds;
        host.set_bounds(next_bounds);
        let w = next_bounds.width().max(1) as u32;
        let h = next_bounds.height().max(1) as u32;
        let _ = rctx.dcomp.resize(&rctx.gpu.device, w, h);
        if let Some(ref mut cap) = rctx.capture {
            let _ = cap.resize(&rctx.gpu.device, w, h);
        }
        rctx.scheduler.request_redraw();
    }
    if !smoke_test && !guard.auto_hidden && !guard.hidden_by_user && is_optical(material) {
        let mut capture = rctx.capture.take();
        if (bounds_changed || force_bg)
            && !rctx.use_capture
            && let Some(cap) = &mut capture
        {
            capture_static_roi(*current_bounds, mon_bounds, cap, &rctx.gpu, guard);
            rctx.scheduler.request_redraw();
        }
        if rctx.refresh_backdrop(host, &mut capture, *current_bounds, guard) {
            rctx.scheduler.request_redraw();
        }
        rctx.capture = capture;
    }
}

fn sync_music(
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &UiSurfaces,
    dt: f32,
    smoke_test: bool,
) {
    guard.sound.sync(
        dt,
        &guard.config,
        &guard.apps,
        theme.accent_color,
        smoke_test || guard.session_locked,
    );
    crate::dock_fx::update_audio(dt, &surfaces.audio_meter, guard, rctx);
    guard.sound.step_lifts(
        &guard.config,
        guard.apps.len(),
        dt,
        guard.cursor_local_dip.is_some() || guard.dragging_index.is_some(),
    );
    rctx.sound_glass = guard.sound.glass(&guard.config);
}

mod managed;
use managed::open_external;

fn sync_sources(smoke_test: bool, guard: &mut VelorAppState, surfaces: &mut UiSurfaces) {
    let bars = !smoke_test && guard.config.layout == LayoutMode::DualBar;
    if bars && !guard.session_locked {
        guard.internet_connected = surfaces
            .network
            .get_or_insert_with(tray_widgets::network::Connectivity::subscribe)
            .connected();
    } else {
        surfaces.network = None;
    }
    let watch = bars && !guard.safe_mode;
    if watch != surfaces.watching {
        surfaces.watching = watch;
        surfaces.privacy_watch = watch
            .then(win_platform::privacy::PrivacyWatch::subscribe)
            .flatten();
    }
    guard.privacy = surfaces
        .privacy_watch
        .as_ref()
        .map(|w| w.usage())
        .unwrap_or_default();
    let capture =
        guard.config.clipboard_history && !smoke_test && !guard.session_locked && !guard.safe_mode;
    guard.history.sync(capture);
    if !capture {
        guard.show_history_requested = false;
        if guard.session_locked
            || surfaces
                .spotlight
                .as_ref()
                .is_some_and(SpotlightPopup::in_history)
        {
            surfaces.spotlight = None;
        }
    }
}
