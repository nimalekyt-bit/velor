use config::ThemeConfig;
use config::schema::LiveWallpaperMode;
use core_types::{MonitorInfo, PhysicalRect};
use render_engine::DCompSurface;
use render_engine::materials::live_wallpaper::{LiveWallpaperRenderer, LiveWallpaperUniforms};
use std::path::PathBuf;
use std::time::{Duration, Instant};
mod pacing;
use pacing::FrameClock;
use win_platform::live_desktop::{
    LiveDesktopHost, desktop_interaction_state, foreground_window_token,
};
use win_platform::window_tracker::cursor_screen_pos;

use crate::frame_render::RenderContext;
use crate::state::VelorAppState;

struct MonitorWallpaperSurface {
    monitor_id: u64,
    clock: FrameClock,
    bounds: PhysicalRect,
    occluded: bool,
    _host: LiveDesktopHost,
    dcomp: DCompSurface,
}

#[derive(Debug, Clone, Copy, Default)]
struct RipplePulse {
    u: f32,
    v: f32,
    age: f32,
    active: bool,
}

pub struct LiveWallpaperController {
    surfaces: Vec<MonitorWallpaperSurface>,
    renderer: Option<LiveWallpaperRenderer>,
    virtual_bounds: PhysicalRect,
    smooth_uv: [f32; 2],
    smooth_vel: [f32; 2],
    cursor_init: bool,
    trail: PointerTrail,
    ripples: [RipplePulse; 4],
    next_ripple: usize,
    prev_lbtn: bool,
    drag_origin: Option<[f32; 2]>,
    drag_rect: [f32; 4],
    drag_active: f32,
    clock: FrameClock,
    last_interaction: Option<Instant>,
    occlusion_checked: Option<Instant>,
    occlusion_fg: isize,
    retry_at: Option<Instant>,
}

impl LiveWallpaperController {
    #[must_use]
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            renderer: None,
            virtual_bounds: PhysicalRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            smooth_uv: [0.5, 0.5],
            smooth_vel: [0.0, 0.0],
            cursor_init: false,
            trail: PointerTrail::default(),
            ripples: [RipplePulse::default(); 4],
            next_ripple: 0,
            prev_lbtn: false,
            drag_origin: None,
            drag_rect: [0.0; 4],
            drag_active: 0.0,
            clock: FrameClock::default(),
            last_interaction: None,
            occlusion_checked: None,
            occlusion_fg: 0,
            retry_at: None,
        }
    }

    pub fn clear(&mut self) {
        self.trail = PointerTrail::default();
        self.surfaces.clear();
        self.renderer = None;
        self.clock = FrameClock::default();
        self.last_interaction = None;
        self.occlusion_checked = None;
        self.occlusion_fg = 0;
        self.retry_at = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        smoke_test: bool,
        dt: f32,
        time_sec: f32,
        monitors: &[MonitorInfo],
        guard: &VelorAppState,
        theme: &ThemeConfig,
        audio_peak: f32,
        rctx: &mut RenderContext,
    ) {
        let mode = guard.config.live_wallpaper_mode;
        let active = !smoke_test
            && mode != LiveWallpaperMode::Off
            && !guard.session_locked
            && !monitors.is_empty();
        if !active {
            if !self.surfaces.is_empty() || self.renderer.is_some() {
                self.clear();
                rctx.wallpapers.clear();
            }
            return;
        }
        let now = Instant::now();
        if monitors.iter().all(|m| guard.fullscreen_on(m.id)) {
            for surf in &mut self.surfaces {
                surf.clock = FrameClock::default();
            }
            self.clock.next = None;
            return;
        }
        if (!self.topology_matches(monitors) || self.renderer.is_none())
            && self.retry_at.is_none_or(|t| now >= t)
        {
            self.rebuild(monitors, rctx);
            if !self.topology_matches(monitors) || self.renderer.is_none() {
                self.retry_at = Some(Instant::now() + Duration::from_secs(3));
            }
        }
        if self.renderer.is_none() {
            return;
        }
        let (any_visible, next_check) = self.refresh_occlusion(now, guard);
        if !any_visible {
            self.clock.next = next_check;
            return;
        }
        if self
            .clock
            .next
            .is_some_and(|next| now + Duration::from_micros(650) < next)
        {
            return;
        }
        let step_dt = self
            .last_interaction
            .replace(now)
            .map_or(dt, |last| now.saturating_duration_since(last).as_secs_f32())
            .clamp(0.001, 0.05);
        self.update_interaction(step_dt, guard.config.live_wallpaper_interactive > 0.005);
        self.render_all(mode, time_sec, audio_peak, guard, theme, rctx);
    }

    fn refresh_occlusion(
        &mut self,
        now: Instant,
        guard: &VelorAppState,
    ) -> (bool, Option<Instant>) {
        let fg = foreground_window_token();
        let need_poll = fg != self.occlusion_fg
            || self
                .occlusion_checked
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500));
        if need_poll {
            let mut active_indices = Vec::with_capacity(self.surfaces.len());
            let mut works = Vec::with_capacity(self.surfaces.len());
            for (i, surf) in self.surfaces.iter().enumerate() {
                let Some(m) = guard.monitors.iter().find(|m| m.id.0 == surf.monitor_id) else {
                    continue;
                };
                if guard.fullscreen_on(m.id) {
                    continue;
                }
                active_indices.push(i);
                works.push(m.work_area);
            }
            let occ = win_platform::window_tracker::monitors_occluded(&works);
            for (idx, is_occ) in active_indices.into_iter().zip(occ) {
                self.surfaces[idx].occluded = is_occ;
            }
            self.occlusion_checked = Some(now);
            self.occlusion_fg = fg;
        }
        let mut any_visible = false;
        let mut any_occluded = false;
        for surf in &mut self.surfaces {
            let Some(m) = guard.monitors.iter().find(|m| m.id.0 == surf.monitor_id) else {
                continue;
            };
            if guard.fullscreen_on(m.id) {
                surf.clock = FrameClock::default();
                continue;
            }
            if surf.occluded {
                surf.clock = FrameClock::default();
                any_occluded = true;
                continue;
            }
            any_visible = true;
        }
        let next_check = any_occluded.then(|| {
            self.occlusion_checked
                .map_or(now + Duration::from_millis(500), |t| {
                    t + Duration::from_millis(500)
                })
        });
        (any_visible, next_check)
    }

    pub fn next_frame(&self) -> Option<Instant> {
        self.clock.next
    }

    fn topology_matches(&self, monitors: &[MonitorInfo]) -> bool {
        self.surfaces.len() == monitors.len()
            && self
                .surfaces
                .iter()
                .zip(monitors.iter())
                .all(|(s, m)| s.monitor_id == m.id.0 && s.bounds == m.bounds)
    }

    fn reset_interaction(&mut self) {
        self.smooth_vel = [0.0, 0.0];
        self.drag_origin = None;
        self.drag_active = 0.0;
        self.prev_lbtn = false;
        self.trail = PointerTrail::default();
        for r in &mut self.ripples {
            r.active = false;
        }
    }

    fn update_interaction(&mut self, dt: f32, enabled: bool) {
        if !enabled {
            self.reset_interaction();
            return;
        }
        let vb = self.virtual_bounds;
        let vw = vb.width().max(1) as f32;
        let vh = vb.height().max(1) as f32;
        let raw_uv = cursor_screen_pos().map(|(cx, cy)| {
            [
                ((cx - vb.left) as f32 / vw).clamp(0.0, 1.0),
                ((cy - vb.top) as f32 / vh).clamp(0.0, 1.0),
            ]
        });
        if let Some(target) = raw_uv {
            if !self.cursor_init {
                self.smooth_uv = target;
                self.cursor_init = true;
            }
            let prev = self.smooth_uv;
            let dx = target[0] - prev[0];
            let dy = target[1] - prev[1];
            if dx.abs() > 1e-5
                || dy.abs() > 1e-5
                || self.smooth_vel[0].abs() > 1e-4
                || self.smooth_vel[1].abs() > 1e-4
            {
                // Critically damped continuous tracking across ALL monitors (zero jump crossing bezel!).
                let k = 1.0 - (-dt * 11.0).exp();
                self.smooth_uv[0] += dx * k;
                self.smooth_uv[1] += dy * k;
                let inst_vx = (self.smooth_uv[0] - prev[0]) / dt;
                let inst_vy = (self.smooth_uv[1] - prev[1]) / dt;
                let vk = 1.0 - (-dt * 8.5).exp();
                self.smooth_vel[0] += (inst_vx - self.smooth_vel[0]) * vk;
                self.smooth_vel[1] += (inst_vy - self.smooth_vel[1]) * vk;
            }
        }
        let (is_desktop, lbtn) = desktop_interaction_state();
        self.trail.sample(raw_uv.filter(|_| is_desktop), dt);
        if let Some(uv) = raw_uv {
            if lbtn && !self.prev_lbtn && is_desktop {
                self.spawn_ripple(uv[0], uv[1]);
                self.drag_origin = Some(uv);
            }
            if lbtn && is_desktop {
                if let Some(o) = self.drag_origin {
                    let dx = (uv[0] - o[0]).abs();
                    let dy = (uv[1] - o[1]).abs();
                    if dx > 0.004 || dy > 0.004 {
                        self.drag_rect = [
                            o[0].min(uv[0]),
                            o[1].min(uv[1]),
                            o[0].max(uv[0]),
                            o[1].max(uv[1]),
                        ];
                        let fk = 1.0 - (-dt * 14.0).exp();
                        self.drag_active += (1.0 - self.drag_active) * fk;
                    }
                }
            } else {
                self.drag_origin = None;
                if self.drag_active > 0.001 {
                    let fk = 1.0 - (-dt * 7.5).exp();
                    self.drag_active *= 1.0 - fk;
                } else {
                    self.drag_active = 0.0;
                }
            }
        }
        self.prev_lbtn = lbtn;
        for r in &mut self.ripples {
            if r.active {
                r.age += dt;
                if r.age > 2.4 {
                    r.active = false;
                }
            }
        }
    }

    fn spawn_ripple(&mut self, u: f32, v: f32) {
        self.ripples[self.next_ripple] = RipplePulse {
            u,
            v,
            age: 0.0,
            active: true,
        };
        self.next_ripple = (self.next_ripple + 1) % self.ripples.len();
    }

    #[allow(clippy::too_many_lines)]
    fn render_all(
        &mut self,
        mode: LiveWallpaperMode,
        time_sec: f32,
        audio_peak: f32,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let Some(ref renderer) = self.renderer else {
            return;
        };
        let mode_id = match mode {
            LiveWallpaperMode::LiquidMesh => 0.0,
            LiveWallpaperMode::AuroraWave => 1.0,
            LiveWallpaperMode::GlassRain => 2.0,
            LiveWallpaperMode::StarParallax => 3.0,
            LiveWallpaperMode::SakuraBloom => 4.0,
            LiveWallpaperMode::WinterGlow => 5.0,
            LiveWallpaperMode::Off => return,
        };
        let audio = if guard.config.live_wallpaper_audio {
            (audio_peak * guard.config.spectrum_strength).clamp(0., 1.)
        } else {
            0.0
        };
        let luma = theme.tint_color[0] * 0.2126
            + theme.tint_color[1] * 0.7152
            + theme.tint_color[2] * 0.0722;
        let base_color = if luma < 0.45 {
            [
                theme.tint_color[0] * 0.6 + 0.02,
                theme.tint_color[1] * 0.6 + 0.03,
                theme.tint_color[2] * 0.65 + 0.06,
                1.0,
            ]
        } else {
            [0.14, 0.20, 0.34, 1.0]
        };
        let mut accent = theme.accent_color;
        if guard.config.sound_palette != "theme" {
            for (channel, sample) in accent.iter_mut().zip(guard.sound.palette) {
                *channel += (sample - *channel) * audio;
            }
        }
        if guard.config.waves_custom
            && guard.config.live_wallpaper_mode == LiveWallpaperMode::LiquidMesh
        {
            let [r, g, b] = guard.config.waves_color.map(|c| c.clamp(0., 1.));
            accent = [r, g, b, 0.];
        }
        let primary_color = [
            accent[0] * 0.75 + 0.08,
            accent[1] * 0.62 + 0.12,
            accent[2] * 0.85 + 0.12,
            1.0,
        ];
        let vb = self.virtual_bounds;
        let vw = vb.width().max(1) as f32;
        let vh = vb.height().max(1) as f32;
        let mut ripples_gpu = [[0.0_f32; 4]; 4];
        for (i, r) in self.ripples.iter().enumerate() {
            if r.active {
                ripples_gpu[i] = [r.u, r.v, r.age, 1.0];
            }
        }
        // Render every monitor from ONE seamless panoramic virtual canvas.
        let now = Instant::now();
        self.clock.next = None;
        for surf in &mut self.surfaces {
            let Some(m) = guard.monitors.iter().find(|m| m.id.0 == surf.monitor_id) else {
                continue;
            };
            if guard.fullscreen_on(m.id) || surf.occluded {
                surf.clock = FrameClock::default();
                if surf.occluded
                    && let Some(t) = self.occlusion_checked
                {
                    let wake = t + Duration::from_millis(500);
                    self.clock.next = self.clock.next.into_iter().chain(Some(wake)).min();
                }
                continue;
            }
            let hz = pacing::target(
                m.refresh_hz,
                guard.config.wallpaper_fps,
                guard.config.display.fps_cap,
            );
            let draw = surf.clock.due(now, hz);
            self.clock.next = self.clock.next.into_iter().chain(surf.clock.next).min();
            if !draw {
                continue;
            }
            let (sw, sh) = surf.dcomp.size();
            let span = guard.config.live_wallpaper_span;
            let mw = surf.bounds.width().max(1) as f32;
            let mh = surf.bounds.height().max(1) as f32;
            let (ox, oy) = (
                (surf.bounds.left - vb.left) as f32,
                (surf.bounds.top - vb.top) as f32,
            );
            let to_local = |[u, v]: [f32; 2]| -> [f32; 2] {
                if span {
                    [u, v]
                } else {
                    [(u * vw - ox) / mw, (v * vh - oy) / mh]
                }
            };
            let monitor_rect = if span {
                [ox / vw, oy / vh, mw / vw, mh / vh]
            } else {
                [0.0, 0.0, 1.0, 1.0]
            };
            let virtual_aspect = if span { vw / vh } else { mw / mh };
            let local_cursor = to_local(self.smooth_uv);
            let local_vel = if span {
                [
                    self.smooth_vel[0].clamp(-3.0, 3.0),
                    self.smooth_vel[1].clamp(-3.0, 3.0),
                ]
            } else {
                [
                    (self.smooth_vel[0] * vw / mw).clamp(-3.0, 3.0),
                    (self.smooth_vel[1] * vh / mh).clamp(-3.0, 3.0),
                ]
            };
            let local_ripples = std::array::from_fn(|i| {
                let r = ripples_gpu[i];
                if r[3] < 0.5 || span {
                    r
                } else {
                    let [lu, lv] = to_local([r[0], r[1]]);
                    if (-0.2..=1.2).contains(&lu) && (-0.2..=1.2).contains(&lv) {
                        [lu, lv, r[2], r[3]]
                    } else {
                        [0.0; 4]
                    }
                }
            });
            let [d0x, d0y] = to_local([self.drag_rect[0], self.drag_rect[1]]);
            let [d1x, d1y] = to_local([self.drag_rect[2], self.drag_rect[3]]);
            let local_drag = if span {
                self.drag_rect
            } else {
                [d0x, d0y, d1x, d1y]
            };
            let local_trail = std::array::from_fn(|i| {
                let p = self.trail.points[i];
                if p[3] < 0.5 || span {
                    p
                } else {
                    let [lu, lv] = to_local([p[0], p[1]]);
                    [lu, lv, p[2], p[3]]
                }
            });
            renderer.render(
                &rctx.gpu.context,
                surf.dcomp.rtv(),
                sw,
                sh,
                &LiveWallpaperUniforms {
                    surface_size: [sw as f32, sh as f32],
                    cursor_uv: local_cursor,
                    cursor_vel: local_vel,
                    drag_active: self.drag_active,
                    virtual_aspect,
                    monitor_rect,
                    drag_rect: local_drag,
                    ripples: local_ripples,
                    primary_color,
                    accent_color: accent,
                    base_color,
                    time_sec,
                    audio_level: audio,
                    sound: guard
                        .sound
                        .scaled(&guard.config, guard.config.live_wallpaper_audio),
                    finger: local_trail,
                    mode: mode_id,
                    speed: guard.config.live_wallpaper_speed,
                    intensity: guard.config.live_wallpaper_intensity.clamp(0.3, 2.2),
                    interactive: guard.config.live_wallpaper_interactive.clamp(0.0, 1.6),
                    bloom: guard.config.live_wallpaper_bloom.clamp(0.0, 1.6),
                    detail: guard.config.live_wallpaper_detail.clamp(0.0, 1.6),
                },
            );
            rctx.wallpapers.publish(&rctx.gpu, &surf.dcomp, surf.bounds);
            let _ = surf.dcomp.present_immediate();
        }
    }

    #[allow(clippy::too_many_lines)]
    fn rebuild(&mut self, monitors: &[MonitorInfo], rctx: &mut RenderContext) {
        self.clear();
        rctx.wallpapers.clear();
        let shader_dir = PathBuf::from("assets/shaders");
        let dir_opt = shader_dir.exists().then_some(shader_dir.as_path());
        let Ok(mut renderer) = LiveWallpaperRenderer::new(&rctx.gpu.device, dir_opt) else {
            tracing::warn!("unable to compile live wallpaper shader");
            return;
        };
        const RAIN_JPG: &[u8] = include_bytes!("../../../assets/previews/rain_city_bg.jpg");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(RAIN_JPG, 1280, 720)
        {
            renderer.set_rain_backdrop_rgba(&rctx.gpu.device, 1280, 720, &rgba);
        }
        const SAKURA_JPG: &[u8] = include_bytes!("../../../assets/previews/sakura_bg.jpg");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(SAKURA_JPG, 1920, 1080)
        {
            renderer.set_sakura_backdrop_rgba(&rctx.gpu.device, 1920, 1080, &rgba);
        }
        const WINTER_JPG: &[u8] = include_bytes!("../../../assets/previews/winter_bg.jpg");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(WINTER_JPG, 1920, 1080)
        {
            renderer.set_winter_backdrop_rgba(&rctx.gpu.device, 1920, 1080, &rgba);
        }
        const SAKURA_PETALS_PNG: &[u8] =
            include_bytes!("../../../assets/previews/sakura_petals.png");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(SAKURA_PETALS_PNG, 1024, 1024)
        {
            renderer.set_sakura_petals_rgba(&rctx.gpu.device, 1024, 1024, &rgba);
        }
        const AURORA_JPG: &[u8] = include_bytes!("../../../assets/previews/aurora_bg.jpg");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(AURORA_JPG, 1920, 1080)
        {
            renderer.set_aurora_backdrop_rgba(&rctx.gpu.device, 1920, 1080, &rgba);
        }
        const SPACE_JPG: &[u8] = include_bytes!("../../../assets/previews/space_bg.jpg");
        if let Some(rgba) =
            win_platform::image_decode::decode_bytes_scaled_rgba(SPACE_JPG, 1920, 1080)
        {
            renderer.set_space_backdrop_rgba(&rctx.gpu.device, 1920, 1080, &rgba);
        }
        let min_l = monitors.iter().map(|m| m.bounds.left).min().unwrap_or(0);
        let min_t = monitors.iter().map(|m| m.bounds.top).min().unwrap_or(0);
        let max_r = monitors
            .iter()
            .map(|m| m.bounds.right)
            .max()
            .unwrap_or(1920);
        let max_b = monitors
            .iter()
            .map(|m| m.bounds.bottom)
            .max()
            .unwrap_or(1080);
        self.virtual_bounds = PhysicalRect {
            left: min_l,
            top: min_t,
            right: max_r,
            bottom: max_b,
        };
        let mut next = Vec::with_capacity(monitors.len());
        for mon in monitors {
            let host = match LiveDesktopHost::create(mon.bounds) {
                Ok(h) => h,
                Err(err) => {
                    tracing::warn!(monitor = mon.id.0, %err, "unable to attach live wallpaper host");
                    continue;
                }
            };
            let dcomp = match DCompSurface::create(&rctx.gpu.device, host.hwnd(), mon.bounds) {
                Ok(d) => d,
                Err(err) => {
                    tracing::warn!(monitor = mon.id.0, %err, "unable to create live wallpaper DComp surface");
                    continue;
                }
            };
            tracing::info!(
                monitor = mon.id.0,
                layer = host.layer_mode(),
                w = mon.bounds.width(),
                h = mon.bounds.height(),
                "attached live wallpaper host"
            );
            next.push(MonitorWallpaperSurface {
                monitor_id: mon.id.0,
                clock: FrameClock::default(),
                bounds: mon.bounds,
                occluded: false,
                _host: host,
                dcomp,
            });
        }
        if !next.is_empty() {
            self.surfaces = next;
            self.renderer = Some(renderer);
            self.clock = FrameClock::default();
        }
    }
}

#[derive(Default)]
struct PointerTrail {
    points: [[f32; 4]; 12],
    hold: f32,
}
impl PointerTrail {
    fn sample(&mut self, pos: Option<[f32; 2]>, dt: f32) {
        if self.points[0][3] <= 0.0 && pos.is_none() {
            return;
        }
        self.hold += dt;
        if self.points[0][3] > 0.0 {
            for point in &mut self.points {
                if point[3] > 0.0 {
                    point[2] += dt;
                    if point[2] >= 1.4 {
                        point[3] = 0.;
                    }
                }
            }
        }
        let Some([x, y]) = pos else { return };
        let p = self.points[0];
        let d = (x - p[0]).hypot(y - p[1]);
        if p[3] > 0. && d < 0.0005 {
            return;
        }
        if d > 0.14 || p[2] > 0.35 {
            self.points = [[0.; 4]; 12];
        }
        if self.hold > 0.068 || d > 0.025 {
            self.points.rotate_right(1);
            self.hold = 0.;
        }
        self.points[0] = [x, y, 0., 1.];
    }
}

#[cfg(test)]
mod contact_tests {
    use super::*;
    #[test]
    fn strokes_follow_turns_expire_and_do_not_bridge_teleports() {
        let mut t = PointerTrail::default();
        for p in [[0.5, 0.5], [0.55, 0.5], [0.55, 0.55]] {
            t.sample(Some(p), 0.08);
        }
        assert_eq!(t.points[2][3], 1.);
        assert_eq!(t.points[1][0], 0.55);
        t.sample(Some([0.1, 0.9]), 0.01);
        assert_eq!(t.points[1][3], 0.);
        for _ in 0..100 {
            t.sample(None, 0.02);
        }
        assert!(t.points.iter().all(|p| p[3] == 0.));
    }
}
