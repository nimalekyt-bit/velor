use config::ThemeConfig;
use config::schema::{StackFolder, StackView};
use core_types::{DockPosition, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use tray_widgets::stacks::{StackEntry, scan_stack_entries};
#[cfg(all(test, debug_assertions))]
mod frames;
pub(crate) mod layout;
mod render;
use layout::*;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{is_dark_tint, new_bloom_spring, step_popup_bloom};
use crate::frame_render::RenderContext;
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::state::VelorAppState;

const STACK_W: f32 = 324.0;
const HEADER_H: f32 = 42.0;
const ROW_H: f32 = 40.0;
const FOOTER_H: f32 = 44.0;
const MAX_ITEMS: usize = 9;

pub struct StackPopover {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    folder: PathBuf,
    folders: Vec<(String, PathBuf)>,
    folder_index: usize,
    view: StackView,
    drag_origin: Option<(usize, i32, i32)>,
    suppress_click: bool,
    entries: Vec<StackEntry>,
    inner_h: f32,
    open_spring: Spring,
    hovered_row: Option<usize>,
    footer_hovered: bool,
    closing: bool,
    needs_redraw: bool,
}

impl StackPopover {
    pub fn open(
        mon: &MonitorInfo,
        anchor_x: i32,
        pos: DockPosition,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let folders = resolve_folders(&guard.config.stacks.folders);
        let folder = folders
            .first()
            .ok_or("No stack folders configured")?
            .1
            .clone();
        let view = guard.config.stacks.view;
        let entries = scan_stack_entries(&folder, MAX_ITEMS);
        let inner_h = HEADER_H + MAX_ITEMS as f32 * ROW_H + FOOTER_H;
        let (scale, bounds) = compute_stack_bounds(mon, anchor_x, pos, inner_h);

        let crate::popup_host::PopupHost {
            host,
            ev_rx,
            dcomp,
            capture,
        } = crate::popup_host::PopupHost::open(mon, bounds, guard, rctx)?;
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            folder,
            folders,
            folder_index: 0,
            view,
            drag_origin: None,
            suppress_click: false,
            entries,
            inner_h,
            open_spring: new_bloom_spring(),
            hovered_row: None,
            footer_hovered: false,
            closing: false,
            needs_redraw: true,
        })
    }

    pub const fn is_closing(&self) -> bool {
        self.closing
    }
    pub fn animating(&self) -> bool {
        !self.open_spring.is_settled()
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
        guard: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        self.process_events(guard);
        let mut active = step_popup_bloom(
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
            active = true;
        }
        if self.needs_redraw || active || guard.sound.repaint {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn process_events(&mut self, guard: &mut VelorAppState) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::LeftDown(px, py) => {
                    let x = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let y = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.drag_origin =
                        hit_stack_item(self.view, x, y, self.entries.len()).map(|i| (i, px, py));
                }
                HostWindowEvent::CursorMoved(px, py) => {
                    if let Some((i, x, y)) = self.drag_origin
                        && (px - x).abs().max((py - y).abs()) > (6. * self.scale) as i32
                    {
                        self.drag_origin = None;
                        self.suppress_click = true;
                        if win_platform::stack_files::drag_file(&self.entries[i].path).is_ok() {
                            self.host.hide();
                            self.request_close();
                        }
                    }
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let next_row = hit_stack_item(self.view, lx, ly, self.entries.len());
                    let next_foot = (12.0..=STACK_W - 12.0).contains(&lx)
                        && (self.inner_h - FOOTER_H + 6.0..=self.inner_h - 8.0).contains(&ly);
                    if next_row != self.hovered_row || next_foot != self.footer_hovered {
                        self.hovered_row = next_row;
                        self.footer_hovered = next_foot;
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::CursorLeft => {
                    if self.hovered_row.take().is_some() || std::mem::take(&mut self.footer_hovered)
                    {
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::LeftClick(px, py) => self.click(px, py, guard),
                HostWindowEvent::KeyDown(13 | 32) => {
                    if let Some(entry) = self.hovered_row.and_then(|i| self.entries.get(i)) {
                        let _ = win_platform::jump_lists::open_target_default(&entry.path);
                        self.request_close();
                    }
                }
                HostWindowEvent::KeyDown(key) if key != 27 => {
                    if let Some(i) = crate::popup_host::navigate(
                        key,
                        self.hovered_row,
                        self.entries.len(),
                        if self.view == StackView::Grid { 3 } else { 1 },
                    ) {
                        self.hovered_row = Some(i);
                        self.footer_hovered = false;
                        self.needs_redraw = true;
                    }
                }
                ref event if crate::popup_host::dismiss(event) => self.request_close(),
                _ => {}
            }
        }
    }
    fn click(&mut self, px: i32, py: i32, guard: &mut VelorAppState) {
        self.drag_origin = None;
        if std::mem::take(&mut self.suppress_click) {
            return;
        }
        let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
        let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
        if (0.0..HEADER_H).contains(&ly) && (0.0..STACK_W).contains(&lx) {
            if lx >= STACK_W - 86. {
                self.view = if self.view == StackView::Fan {
                    StackView::Grid
                } else {
                    StackView::Fan
                };
                guard.config.stacks.view = self.view;
                guard.config_dirty = true;
            } else {
                self.folder_index = (self.folder_index + 1) % self.folders.len();
                self.folder = self.folders[self.folder_index].1.clone();
                self.entries = scan_stack_entries(&self.folder, MAX_ITEMS);
            }
            self.hovered_row = None;
            self.needs_redraw = true;
        } else if let Some(idx) = hit_stack_item(self.view, lx, ly, self.entries.len()) {
            let _ = win_platform::jump_lists::open_target_default(&self.entries[idx].path);
            self.request_close();
        } else if (12.0..=STACK_W - 12.0).contains(&lx)
            && (self.inner_h - FOOTER_H + 6.0..=self.inner_h - 8.0).contains(&ly)
        {
            let _ = win_platform::jump_lists::open_target_default(&self.folder);
            self.request_close();
        }
    }
}
