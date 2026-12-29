use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use tray_widgets::clock::{days_in_month, monday_weekday, month_name, read_local_clock};
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::state::VelorAppState;

const CAL_W_DIP: f32 = 304.0;
const CAL_H_DIP: f32 = 326.0;

pub struct CalendarPopover {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    open_spring: Spring,
    closing: bool,
    view_year: i32,
    view_month: u32,
    cursor_local: Option<(f32, f32)>,
    last_sec: u16,
    needs_redraw: bool,
}

impl CalendarPopover {
    pub fn open(
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let w_px = (CAL_W_DIP * scale).round() as i32;
        let h_px = (CAL_H_DIP * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = (mon.bounds.right - w_px - (12.0 * scale) as i32).max(mon.bounds.left + 8);
        let inner_top = mon.bounds.top + (34.0 * scale) as i32;
        let bounds = PhysicalRect {
            left: inner_left - pad_px,
            top: inner_top - pad_px,
            right: inner_left + w_px + pad_px,
            bottom: inner_top + h_px + pad_px,
        };
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_popup(bounds, rctx.use_capture, tx)?;
        let dcomp = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds)?;
        let mut capture = DesktopCaptureRoi::new(
            &rctx.gpu.device,
            bounds.width().max(1) as u32,
            bounds.height().max(1) as u32,
        )
        .ok();
        if !rctx.use_capture
            && let Some(ref mut cap) = capture
        {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let open_spring = new_bloom_spring();
        let now = read_local_clock();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            open_spring,
            closing: false,
            view_year: i32::from(now.year),
            view_month: u32::from(now.month),
            cursor_local: None,
            last_sec: now.second,
            needs_redraw: true,
        })
    }

    pub const fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn dismiss_rect(&self) -> (isize, PhysicalRect) {
        (self.host.hwnd().0 as isize, self.bounds)
    }

    pub fn request_close(&mut self) {
        if !self.closing {
            self.closing = true;
            self.needs_redraw = true;
        }
    }

    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        let mut dirty = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            dirty = true;
            match ev {
                HostWindowEvent::CursorMoved(px, py) => {
                    self.cursor_local = Some((
                        px as f32 / self.scale - FLOATING_SHADOW_PAD,
                        py as f32 / self.scale - FLOATING_SHADOW_PAD,
                    ));
                }
                HostWindowEvent::CursorLeft => self.cursor_local = None,
                HostWindowEvent::LeftClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.handle_click(lx, ly);
                }
                HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
                _ => {}
            }
        }
        let sec = read_local_clock().second;
        if sec != self.last_sec {
            self.last_sec = sec;
            dirty = true;
        }
        dirty |= step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            dirty = true;
        }
        if self.needs_redraw || dirty || guard.sound.repaint {
            self.needs_redraw = false;
            self.render(time_sec, i18n, theme, rctx);
        }
        false
    }

    fn handle_click(&mut self, lx: f32, ly: f32) {
        if (74.0..=104.0).contains(&ly) {
            if (226.0..=254.0).contains(&lx) {
                self.shift_month(-1);
            } else if (258.0..=288.0).contains(&lx) {
                self.shift_month(1);
            } else if (16.0..=180.0).contains(&lx) {
                let now = read_local_clock();
                self.view_year = i32::from(now.year);
                self.view_month = u32::from(now.month);
            }
        } else if (16.0..=72.0).contains(&ly) && (220.0..=288.0).contains(&lx) {
            let now = read_local_clock();
            self.view_year = i32::from(now.year);
            self.view_month = u32::from(now.month);
        }
    }

    fn shift_month(&mut self, delta: i32) {
        let idx = self.view_year * 12 + (self.view_month as i32 - 1) + delta;
        self.view_year = idx.div_euclid(12);
        self.view_month = (idx.rem_euclid(12) + 1) as u32;
    }

    fn render(
        &self,
        time_sec: f32,
        i18n: &I18nService,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = 0.2126 * theme.tint_color[0]
            + 0.7152 * theme.tint_color[1]
            + 0.0722 * theme.tint_color[2]
            < 0.46;
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.22]
        } else {
            [0.93, 0.96, 1.00, 0.32]
        };
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let scale_k = 0.89 + 0.11 * alpha;
        let slide_y = -(1.0 - alpha) * 14.0 * self.scale;
        rects[0] = [
            pad_px + (CAL_W_DIP * 0.5) * self.scale,
            pad_px + (CAL_H_DIP * 0.5) * self.scale + slide_y,
            (CAL_W_DIP * 0.5) * self.scale * scale_k,
            (CAL_H_DIP * 0.5) * self.scale * scale_k,
        ];
        flags[0] = [
            24.0 * self.scale * scale_k,
            0.0,
            if self.cursor_local.is_some() {
                1.0
            } else {
                0.0
            },
            0.0,
        ];
        let cursor_px = self
            .cursor_local
            .map_or([sw as f32 * 0.5, sh as f32 * 0.5], |(cx, cy)| {
                [pad_px + cx * self.scale, pad_px + cy * self.scale]
            });
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: self.dcomp.rtv(),
                width: sw,
                height: sh,
                bg_srv,
                bg_generation: self.capture.as_ref().map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
                    surface_size: [sw as f32, sh as f32],
                    count: 1.0,
                    alpha,
                    tint_color: tint,
                    rim_color: [1.0, 1.0, 1.0, 0.78],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px,
                    rects,
                    radii_flags: flags,
                },
                icons: &[],
            },
        );
        self.draw_overlay(alpha, dark, i18n, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(&self, alpha: f32, dark: bool, i18n: &I18nService, rctx: &RenderContext) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let fg = if dark {
            [1.0, 1.0, 1.0, 0.98 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.65 * alpha];
        let is_ru = i18n.active_locale().starts_with("ru");
        let now = read_local_clock();
        let mut cmds = Vec::with_capacity(96);
        self.push_cal_header(&now, is_ru, alpha, fg, i18n, &mut cmds);
        self.push_grid_cmds(&now, is_ru, alpha, fg, sub, &mut cmds);
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px - (1.0 - alpha) * 14.0 * s);
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn push_cal_header(
        &self,
        now: &tray_widgets::clock::ClockSnapshot,
        is_ru: bool,
        alpha: f32,
        fg: [f32; 4],
        i18n: &I18nService,
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let s = self.scale;
        let hov = self.cursor_local;
        let today_hov =
            hov.is_some_and(|(x, y)| (222.0..=288.0).contains(&x) && (22.0..=46.0).contains(&y));
        let prev_hov =
            hov.is_some_and(|(x, y)| (226.0..=254.0).contains(&x) && (74.0..=104.0).contains(&y));
        let next_hov =
            hov.is_some_and(|(x, y)| (258.0..=288.0).contains(&x) && (74.0..=104.0).contains(&y));
        let hm = format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second);
        let t_a = if today_hov { 0.26 } else { 0.14 } * alpha;
        let sub_c = [fg[0], fg[1], fg[2], 0.65 * alpha];
        cmds.push(cal_txt(hm, [20., 14., 180., 32.], s, fg, 26., true, false));
        cmds.push(cal_txt(
            now.format_date_full(is_ru),
            [20., 48., 190., 18.],
            s,
            sub_c,
            11.4,
            false,
            false,
        ));
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: 222. * s,
            y: 22. * s,
            w: 66. * s,
            h: 24. * s,
            radius: 12. * s,
            fill: [fg[0], fg[1], fg[2], t_a],
            border: [1., 1., 1., 0.16 * alpha],
        });
        cmds.push(cal_txt(
            i18n.text("cal-today"),
            [222., 22., 66., 24.],
            s,
            fg,
            11.2,
            true,
            true,
        ));
        let m_title = format!("{} {}", month_name(self.view_month, is_ru), self.view_year);
        cmds.push(cal_txt(
            m_title,
            [20., 74., 190., 24.],
            s,
            fg,
            13.8,
            true,
            false,
        ));
        for (h, cx, ch, x) in [(prev_hov, 240., "‹", 228.), (next_hov, 272., "›", 260.)] {
            if h {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: cx * s,
                    cy: 86. * s,
                    r: 12. * s,
                    fill: [fg[0], fg[1], fg[2], 0.16 * alpha],
                });
            }
            cmds.push(cal_txt(
                ch.to_owned(),
                [x, 74., 24., 24.],
                s,
                fg,
                17.,
                true,
                true,
            ));
        }
    }

    fn push_grid_cmds(
        &self,
        now: &tray_widgets::clock::ClockSnapshot,
        is_ru: bool,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let s = self.scale;
        let wdays = if is_ru {
            ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
        } else {
            ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        };
        let col_w = (CAL_W_DIP - 32.0) / 7.0;
        for (c, lbl) in wdays.iter().enumerate() {
            let rx = 16.0 + c as f32 * col_w;
            cmds.push(cal_txt(
                (*lbl).to_owned(),
                [rx, 108., col_w, 18.],
                s,
                sub,
                11.,
                true,
                true,
            ));
        }
        let first_mon_idx = monday_weekday(self.view_year, self.view_month, 1);
        let days_cur = days_in_month(self.view_year, self.view_month);
        let (pm_y, pm_m) = if self.view_month == 1 {
            (self.view_year - 1, 12)
        } else {
            (self.view_year, self.view_month - 1)
        };
        let days_prev = days_in_month(pm_y, pm_m);

        for cell in 0..42_i32 {
            let row = cell / 7;
            let col = cell % 7;
            let x = 16.0 + col as f32 * col_w;
            let y = 132.0 + row as f32 * 30.0;
            let day_offset = cell - first_mon_idx as i32 + 1;
            let (num, in_month, is_today) = if day_offset <= 0 {
                (days_prev as i32 + day_offset, false, false)
            } else if day_offset > days_cur as i32 {
                (day_offset - days_cur as i32, false, false)
            } else {
                let today = self.view_year == i32::from(now.year)
                    && self.view_month == u32::from(now.month)
                    && day_offset == i32::from(now.day);
                (day_offset, true, today)
            };
            if is_today {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (x + col_w * 0.5) * s,
                    cy: (y + 13.0) * s,
                    r: 12.5 * s,
                    fill: [0.04, 0.52, 1.00, 0.96 * alpha],
                });
            } else if self
                .cursor_local
                .is_some_and(|(mx, my)| mx >= x && mx < x + col_w && my >= y && my < y + 28.0)
            {
                cmds.push(OverlayDrawCmd::Circle {
                    cx: (x + col_w * 0.5) * s,
                    cy: (y + 13.0) * s,
                    r: 12.0 * s,
                    fill: [fg[0], fg[1], fg[2], 0.14 * alpha],
                });
            }
            let tc = if is_today {
                [1.0, 1.0, 1.0, alpha]
            } else if in_month {
                fg
            } else {
                [sub[0], sub[1], sub[2], 0.36 * alpha]
            };
            cmds.push(cal_txt(
                num.to_string(),
                [x, y, col_w, 26.],
                s,
                tc,
                12.2,
                is_today,
                true,
            ));
        }
    }
}

fn cal_txt(
    text: String,
    r: [f32; 4],
    s: f32,
    color: [f32; 4],
    size_px: f32,
    bold: bool,
    center: bool,
) -> OverlayDrawCmd {
    OverlayDrawCmd::Text {
        text,
        x: r[0] * s,
        y: r[1] * s,
        w: r[2] * s,
        h: r[3] * s,
        color,
        size_px: size_px * s,
        bold,
        align: if center {
            OverlayTextAlign::Center
        } else {
            OverlayTextAlign::Left
        },
    }
}
