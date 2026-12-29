use crate::{
    frame_render::RenderContext,
    glass_panel::{FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel},
    popup_host::PopupHost,
    state::VelorAppState,
};
use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use tray_widgets::notifications::{Access, Command, Listener, Snapshot};
use win_platform::window_host::HostWindowEvent;
mod draw;
const W: f32 = 384.;
const H: f32 = 588.;
const ROWS: usize = 4;
pub struct NotificationPanel {
    popup: PopupHost,
    bounds: PhysicalRect,
    scale: f32,
    spring: Spring,
    closing: bool,
    dirty: bool,
    listener: Option<Listener>,
    revision: u64,
    snapshot: Snapshot,
    offset: usize,
    focus: usize,
}
impl NotificationPanel {
    pub fn open(
        mon: &MonitorInfo,
        g: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let (scale, bounds) =
            crate::popup_host::top_right(mon.work_area, mon.scale_factor().factor(), W, H);
        let popup = PopupHost::open(mon, bounds, g, rctx)?;
        let listener = open_listener();
        let snapshot = if listener.is_none() {
            Snapshot {
                access: Access::Unavailable,
                ..Default::default()
            }
        } else {
            Snapshot::default()
        };
        Ok(Self {
            popup,
            bounds,
            scale,
            spring: crate::popup_host::new_bloom_spring(),
            closing: false,
            dirty: true,
            listener,
            revision: 0,
            snapshot,
            offset: 0,
            focus: 0,
        })
    }
    pub fn is_closing(&self) -> bool {
        self.closing
    }
    pub fn dismiss_rect(&self) -> (isize, PhysicalRect) {
        (self.popup.host.hwnd().0 as isize, self.bounds)
    }
    pub fn request_close(&mut self) {
        self.closing = true;
    }
    pub fn animating(&self) -> bool {
        !self.spring.is_settled()
    }
    pub fn tick(
        &mut self,
        dt: f32,
        i18n: &I18nService,
        g: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        while let Ok(event) = self.popup.ev_rx.try_recv() {
            match event {
                HostWindowEvent::LeftClick(x, y) => {
                    let x = x as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let y = y as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if let Some(button) = hit(x, y) {
                        self.activate(button);
                    }
                }
                HostWindowEvent::MouseWheel { delta, .. } => {
                    self.offset = self
                        .offset
                        .saturating_add_signed(if delta < 0 { 1 } else { -1 })
                        .min(self.snapshot.entries.len().saturating_sub(ROWS));
                    self.dirty = true;
                }
                HostWindowEvent::KeyDown(9 | 37 | 39) => {
                    self.focus = (self.focus + 1) % 4;
                    self.dirty = true;
                }
                HostWindowEvent::KeyDown(13 | 32) => self.activate(self.focus),
                ref e if crate::popup_host::dismiss(e) => self.request_close(),
                _ => {}
            }
        }
        if let Some(listener) = &self.listener
            && let Some(snapshot) = listener.snapshot_if_changed(&mut self.revision)
        {
            self.snapshot = snapshot;
            self.offset = self
                .offset
                .min(self.snapshot.entries.len().saturating_sub(ROWS));
            self.dirty = true;
        }
        let active = crate::popup_host::step_popup_bloom(
            &mut self.spring,
            self.closing,
            dt,
            g.config.animation_preset,
        );
        if self.closing && self.spring.value <= 0.025 {
            return true;
        }
        let dirty = std::mem::take(&mut self.dirty);
        if active || dirty {
            self.render(i18n, g, theme, rctx);
        }
        false
    }
    fn activate(&mut self, button: usize) {
        match button {
            0 => settings("ms-settings:notifications"),
            1 => {
                if self.snapshot.focus.is_some() {
                    if let Some(l) = &self.listener {
                        l.send(Command::ToggleFocus);
                    }
                } else {
                    settings("ms-settings:quiethours");
                }
            }
            2 => settings("ms-settings:notifications"),
            3 => {
                if let Some(l) = &self.listener {
                    l.send(if self.snapshot.access == Access::Unspecified {
                        Command::RequestAccess
                    } else {
                        Command::Refresh
                    });
                }
            }
            _ => {}
        }
        self.focus = button;
        self.dirty = true;
    }
    fn render(
        &self,
        i18n: &I18nService,
        g: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.spring.value.clamp(0., 1.);
        render_glass_panel(
            GlassPanelParams {
                dcomp: &self.popup.dcomp,
                capture: self.popup.capture.as_ref(),
                theme,
                material_override: Some(MaterialKind::FrostedGlass),
                background_luma: g.background_luma,
                scale: self.scale,
                shadow_pad_dip: FLOATING_SHADOW_PAD,
                corner_radius_dip: 22.,
                squircle_power: 2.,
                refraction_ior: 1.02,
                chromatic_aberration: 0.1,
                specular_strength: 0.5,
                tint_color: [
                    theme.tint_color[0],
                    theme.tint_color[1],
                    theme.tint_color[2],
                    0.72,
                ],
                rim_color: theme.rim_color,
                size_k: 0.94 + 0.06 * alpha,
                alpha,
                time_sec: 0.,
            },
            rctx,
        );
        if let Some(overlay) = &rctx.overlay
            && let Ok(surface) = self.popup.dcomp.backbuffer_surface()
        {
            let mut commands = draw::commands(
                &self.snapshot,
                self.offset,
                self.focus,
                self.scale,
                alpha,
                theme,
                g.background_luma,
                i18n,
                overlay,
            );
            offset_overlay_cmds(
                &mut commands,
                FLOATING_SHADOW_PAD * self.scale,
                FLOATING_SHADOW_PAD * self.scale,
            );
            overlay.draw_on_surface(&surface, &commands);
        }
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.popup.dcomp, rctx);
        let _ = self.popup.dcomp.present_immediate();
    }
}
fn open_listener() -> Option<Listener> {
    #[cfg(all(test, debug_assertions))]
    if crate::popup_frames::enabled() {
        return None;
    }
    Listener::open()
}
fn settings(uri: &str) {
    let _ = win_platform::jump_lists::open_target_default(std::path::Path::new(uri));
}
fn hit(x: f32, y: f32) -> Option<usize> {
    if !(12.0..W - 12.).contains(&x) {
        return None;
    }
    if (44.0..78.).contains(&y) {
        Some(0)
    } else if (82.0..116.).contains(&y) {
        Some(1)
    } else if (544.0..578.).contains(&y) {
        Some(if x < W / 2. { 2 } else { 3 })
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_and_focus_have_separate_accessible_targets() {
        assert_eq!(hit(30., 50.), Some(0));
        assert_eq!(hit(30., 90.), Some(1));
        assert_eq!(hit(30., 560.), Some(2));
        assert_eq!(hit(300., 560.), Some(3));
        assert_eq!(hit(-1., 560.), None);
    }
    #[test]
    fn export_notification_status_frames() {
        let Some(mut studio) = crate::popup_frames::Studio::new() else {
            return;
        };
        for kind in crate::popup_frames::KINDS {
            let mut panel =
                NotificationPanel::open(&studio.mon, &mut studio.guard, &studio.ctx).unwrap();
            panel.listener = None;
            panel.snapshot = Snapshot {
                access: Access::NoIdentity,
                ..Default::default()
            };
            let size = panel.popup.dcomp.size();
            studio.background(
                panel.popup.capture.as_mut().unwrap(),
                size,
                kind,
                "notifications",
            );
            panel.spring = Spring::new(1.);
            panel.render(
                &studio.locale,
                &studio.guard,
                &crate::popup_frames::theme(kind),
                &mut studio.ctx,
            );
            studio.save(size, kind, "notifications");
        }
    }
}
