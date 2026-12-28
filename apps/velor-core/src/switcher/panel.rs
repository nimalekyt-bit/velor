use super::*;
use crate::glass_panel::{GlassPanelParams, render_glass_panel_with_icons};
use core_types::{MaterialKind, PhysicalRect};
use render_engine::{DCompSurface, OverlayDrawCmd as Draw, OverlayTextAlign};
use std::sync::mpsc::{self, Receiver};
use win_platform::thumbnail::{LiveThumbnail, ThumbnailOverlayHost};
use win_platform::window_host::{HostWindow, HostWindowEvent};

mod captions;
mod glass;
struct Tile {
    thumb: LiveThumbnail,
    host: ThumbnailOverlayHost,
    ready: std::cell::Cell<bool>,
}
pub(super) struct Panel {
    tiles: Vec<Option<Tile>>,
    captions: Vec<(String, String)>,
    capture: Option<render_engine::capture_dxgi::DesktopCaptureRoi>,
    last_sample: Option<Instant>,
    source: Option<(bool, config::schema::LiveWallpaperMode)>,
    surface: DCompSurface,
    host: HostWindow,
    events: Receiver<HostWindowEvent>,
    bounds: PhysicalRect,
    scale: f32,
    width: f32,
    count: usize,
    offset: usize,
    focus: f32,
    alpha: f32,
    wheel: i32,
    hover: Option<(i32, i32)>,
    velocity: f32,
    icons: crate::spotlight::icons::SearchIcons,
}
const PAD: f32 = 34.;
const HEIGHT: f32 = 240.;
impl Panel {
    pub fn create(mon: &MonitorInfo, n: usize, r: &RenderContext) -> Result<Self, String> {
        let b = mon.work_area;
        if n == 0 || b.width() <= 0 || b.height() <= 0 {
            return Err("empty switcher work area".into());
        }
        let scale = mon
            .scale_factor()
            .factor()
            .min(b.height() as f32 / HEIGHT)
            .min(b.width() as f32 / (174. + PAD * 2.));
        let span = b.width() as f32 / scale - 2. * PAD;
        let count = n.min(((span / 174.) as usize).clamp(1, 5));
        let width = (span / count as f32).min(228.);
        let w = ((width * count as f32 + 2. * PAD) * scale).round() as i32;
        let h = (HEIGHT * scale).round() as i32;
        let left = b.left + (b.width() - w) / 2;
        let top = b.top + (b.height() - h) / 2;
        let bounds = PhysicalRect {
            left,
            top,
            right: left + w,
            bottom: top + h,
        };
        let (tx, events) = mpsc::channel();
        let host = HostWindow::create_no_activate(bounds, r.use_capture, tx)?;
        let surface = DCompSurface::create(&r.gpu.device, host.hwnd(), bounds)?;
        Ok(Self {
            tiles: vec![],
            captions: vec![],
            capture: render_engine::capture_dxgi::DesktopCaptureRoi::new(
                &r.gpu.device,
                w as u32,
                h as u32,
            )
            .ok(),
            source: None,
            last_sample: None,
            surface,
            host,
            events,
            bounds,
            scale,
            width,
            count,
            offset: usize::MAX,
            focus: 0.,
            alpha: 0.,
            wheel: 0,
            hover: None,
            velocity: 0.,
            icons: Default::default(),
        })
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.bounds.left..self.bounds.right).contains(&x)
            && (self.bounds.top..self.bounds.bottom).contains(&y)
    }
    pub fn event(&mut self, selected: &mut usize, total: usize) -> Option<u8> {
        let hit = |x, y| {
            card_index(
                (x as f32 / self.scale, y as f32 / self.scale),
                self.width,
                self.count,
                self.offset,
                total,
            )
        };
        for ev in self.events.try_iter() {
            match ev {
                HostWindowEvent::CursorMoved(x, y) => {
                    let prev = self.hover.replace((x, y));
                    if prev.is_some_and(|p| p != (x, y))
                        && let Some(index) = hit(x, y)
                    {
                        *selected = index;
                    }
                }
                HostWindowEvent::CursorLeft => self.hover = None,
                HostWindowEvent::LeftClick(x, y) => {
                    if let Some(index) = hit(x, y) {
                        *selected = index;
                        return Some(ACCEPT);
                    }
                    return Some(CANCEL);
                }
                HostWindowEvent::MiddleClick(x, y) => {
                    if let Some(index) = hit(x, y) {
                        *selected = index;
                        return Some(CLOSE);
                    }
                }
                HostWindowEvent::MouseWheel { delta, .. } => {
                    self.wheel += i32::from(delta);
                    if self.wheel.abs() >= 120 {
                        *selected = wheel_index(*selected, total, self.wheel / 120);
                        self.wheel %= 120;
                    }
                }
                HostWindowEvent::FocusLost
                | HostWindowEvent::Closed
                | HostWindowEvent::DisplayChanged
                | HostWindowEvent::DpiChanged(_)
                | HostWindowEvent::RightClick { .. } => return Some(CANCEL),
                _ => {}
            }
        }
        None
    }
    fn bind(&mut self, entries: &[TrackedWindow], offset: usize) {
        let previous = self.offset;
        let mut old = std::mem::take(&mut self.tiles);
        self.offset = offset;
        for (idx, w) in entries[offset..offset + self.count].iter().enumerate() {
            if let Some(slot) = (offset + idx)
                .checked_sub(previous)
                .and_then(|n| old.get_mut(n))
                && slot.is_some()
            {
                self.tiles.push(slot.take());
                continue;
            }
            let tile = ThumbnailOverlayHost::create(self.bounds)
                .ok()
                .and_then(|host| {
                    let thumb = LiveThumbnail::attach(&host, w.id)?;
                    Some(Tile {
                        thumb,
                        host,
                        ready: std::cell::Cell::new(false),
                    })
                });
            self.tiles.push(tile);
        }
    }
    pub fn paint(
        &mut self,
        entries: &[TrackedWindow],
        selected: usize,
        g: &VelorAppState,
        theme: &ThemeConfig,
        r: &mut RenderContext,
        dt: f32,
    ) -> Result<(), String> {
        let offset = page_start(selected, self.count, entries.len(), self.offset);
        let local = (selected - offset) as f32;
        let icons_changed = self.icons.collect(g.config.uniform_macos_icons, r);
        let changed = offset != self.offset;
        if changed {
            let before = self.offset;
            self.bind(entries, offset);
            self.focus = if before == usize::MAX {
                local
            } else {
                (self.focus + before as f32 - offset as f32).clamp(0., self.count as f32 - 1.)
            };
            self.velocity = 0.;
        }
        let reduced = g.config.animation_preset == config::schema::AnimationPreset::ReduceMotion;
        let backdrop_changed = self.sample_backdrop(g, r, reduced);
        if !self.animate(dt, reduced, local, changed, icons_changed) && !backdrop_changed {
            return Ok(());
        }
        self.paint_glass(entries, offset, g, theme, r);
        let mut cmds = self.layers(theme, entries.len(), selected);
        let overlay = r.overlay.as_ref().ok_or("Direct2D unavailable")?;
        if changed {
            self.captions = entries[offset..offset + self.count]
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    captions::make(
                        w,
                        offset + i,
                        entries.len(),
                        self.width,
                        self.scale,
                        overlay,
                    )
                })
                .collect();
        }
        self.cards(entries, offset, &mut cmds, changed);
        overlay.draw_on_surface(&self.surface.backbuffer_surface()?, &cmds);
        self.surface.present_immediate()?;
        if changed {
            self.host.show();
            for tile in self.tiles.iter().flatten() {
                if tile.ready.get() {
                    tile.host.show();
                }
            }
        }
        Ok(())
    }

    fn animate(
        &mut self,
        dt: f32,
        reduced: bool,
        local: f32,
        changed: bool,
        icons_changed: bool,
    ) -> bool {
        let k = if reduced { 1. } else { 1. - (-dt * 28.).exp() };
        let old = self.focus;
        if !changed
            && !icons_changed
            && old == local
            && self.velocity.abs() < 0.01
            && self.alpha == 1.
        {
            return false;
        }
        let mut focus = physics::Spring::new(self.focus);
        focus.velocity = self.velocity;
        focus.set_target(local);
        focus.step(
            dt,
            physics::SpringParams {
                stiffness: 760.,
                damping: 50.,
            },
        );
        self.focus = if reduced {
            local
        } else {
            focus.value.clamp(0., self.count as f32 - 1.)
        };
        self.velocity = focus.velocity;

        if (self.focus - local).abs() < 0.003 {
            self.focus = local;
            self.velocity = 0.;
        }
        self.alpha += (1. - self.alpha) * k;
        if self.alpha > 0.992 {
            self.alpha = 1.;
        }

        true
    }
    fn cards(&self, entries: &[TrackedWindow], offset: usize, cmds: &mut Vec<Draw>, changed: bool) {
        let a = self.alpha;
        let s = self.scale;
        for (idx, tile) in self.tiles.iter().enumerate() {
            let x = PAD + self.width * idx as f32;
            let target = &entries[offset + idx];
            let focus = (1. - (self.focus - idx as f32).abs()).max(0.);
            let text = |title: String, y: f32, size: f32, bold: bool, opacity: f32| Draw::Text {
                text: title,
                x: (x + if y > 150. { 51. } else { 10. }) * s,
                y: y * s,
                w: (self.width - if y > 150. { 60. } else { 20. }) * s,
                h: 22. * s,
                size_px: size * s,
                bold,
                color: [0.94, 0.97, 1., opacity * a],
                align: if y > 150. {
                    OverlayTextAlign::Left
                } else {
                    OverlayTextAlign::Center
                },
            };
            let name = std::path::Path::new(&target.exe_path)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            if let Some(tile) = tile {
                let w = ((self.width - 40. + 12. * focus) * s) as i32;
                let h = ((100. + 10. * focus) * s) as i32;
                let fit =
                    crate::preview_popup::fit_aspect_rect(tile.thumb.query_source_size(), w, h);
                let left = self.bounds.left + ((x + 20. - 6. * focus) * s) as i32 + fit.left;
                let top = self.bounds.top + ((48. + 4. * (1. - focus)) * s) as i32 + fit.top;
                let width = fit.width().max(1);
                let height = fit.height().max(1);
                tile.host.set_bounds(PhysicalRect {
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                });
                if !tile.thumb.update(
                    PhysicalRect {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: height,
                    },
                    (a * (184. + 71. * focus)) as u8,
                    true,
                ) {
                    tile.ready.set(false);
                    tile.host.hide();
                    cmds.push(text(name.to_string(), 91., 18., true, 0.8));
                } else if !tile.ready.replace(true) && !changed {
                    tile.host.show();
                }
            } else {
                cmds.push(text(name.to_string(), 91., 18., true, 0.8));
            }
            let captions = &self.captions[idx];
            cmds.push(text(
                captions.0.clone(),
                159.,
                12.,
                true,
                0.72 + 0.28 * focus,
            ));
            cmds.push(text(
                captions.1.clone(),
                179.,
                10.5,
                false,
                0.65 + 0.23 * focus,
            ));
        }
    }
}

fn card_index(
    (x, y): (f32, f32),
    width: f32,
    count: usize,
    offset: usize,
    total: usize,
) -> Option<usize> {
    if offset >= total || !(PAD..HEIGHT - PAD).contains(&y) || width <= 0. {
        return None;
    }
    let u = (x - PAD) / width;
    if !(0.0..count as f32).contains(&u) {
        return None;
    }
    offset.checked_add(u as usize).filter(|&i| i < total)
}

fn wheel_index(index: usize, total: usize, ticks: i32) -> usize {
    (index as i64 - i64::from(ticks)).rem_euclid(total as i64) as usize
}
fn page_start(selected: usize, count: usize, total: usize, previous: usize) -> usize {
    let last = total - count;
    if previous == usize::MAX {
        return selected.saturating_sub(count / 2).min(last);
    }
    previous
        .min(selected)
        .max((selected + 1).saturating_sub(count))
        .min(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_test_rejects_unbound_stale_and_outside_tiles() {
        assert_eq!(card_index((40., 60.), 200., 5, usize::MAX, 7), None);
        assert_eq!(card_index((34., 34.), 200., 5, 2, 7), Some(2));
        assert_eq!(card_index((234., 34.), 200., 5, 2, 7), Some(3));
        assert_eq!(card_index((634., 34.), 200., 5, 2, 5), None);
        assert_eq!(card_index((34., 206.), 200., 5, 2, 7), None);
        assert_eq!(card_index((33., 60.), 200., 5, 2, 7), None);
    }
    #[test]
    fn fast_wheel_does_not_lose_steps() {
        assert_eq!(wheel_index(0, 12, 3), 9);
        assert_eq!(wheel_index(11, 12, -3), 2);
        assert_eq!(wheel_index(2, 5, 12), 0);
    }
    #[test]
    fn continuous_scroll_reuses_four_of_five_cards() {
        let mut offset = 0;
        for i in (0..12).chain((0..12).rev()) {
            let next = page_start(i, 5, 12, offset);
            assert!(next.abs_diff(offset) <= 1);
            assert!((next..next + 5).contains(&i));
            offset = next;
        }
    }
    #[test]
    fn all_windows_have_a_card_including_partial_pages() {
        for total in 1..70 {
            for count in 1..=total.min(5) {
                for selected in 0..total {
                    let start = page_start(selected, count, total, usize::MAX);
                    assert!((start..start + count).contains(&selected));
                    assert!(start + count <= total);
                }
            }
        }
    }
}
