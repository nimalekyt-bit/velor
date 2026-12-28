use config::schema::AnimationPreset;
use core_types::{DockPosition, LayoutMode};
use physics::layout::LayoutFrame;
use physics::{Spring, SpringParams};
use std::collections::HashMap;

use crate::state::VelorAppState;

struct PreservedSprings {
    scale: Spring,
    axis: Spring,
    bounce: Spring,
    glow: Spring,
    focus: Spring,
}

impl VelorAppState {
    pub fn tick_hide_spring(&mut self, dt_sec: f32) -> bool {
        let target = if self.hidden_by_user || self.game_guard_paused || self.auto_hidden {
            0.0
        } else {
            1.0
        };
        self.hide_spring.set_target(target);
        let params = if self.config.animation_preset == AnimationPreset::ReduceMotion {
            SpringParams {
                stiffness: 1200.0,
                damping: 80.0,
            }
        } else if target > 0.5 {
            // Elastic organic rise on dock reveal
            SpringParams {
                stiffness: 245.0,
                damping: 21.5,
            }
        } else {
            // Velvety smooth deceleration on dock hide
            SpringParams {
                stiffness: 165.0,
                damping: 23.5,
            }
        };
        self.hide_spring.step(dt_sec, params)
    }

    fn reconcile_icon_springs(&mut self, frame: &LayoutFrame, horizontal: bool) {
        let mut prev: HashMap<String, PreservedSprings> = HashMap::new();
        for (idx, id) in self.icon_ids.drain(..).enumerate() {
            if let (Some(&sc), Some(&ax), Some(&bn)) = (
                self.icon_scales.get(idx),
                self.icon_x_offsets.get(idx),
                self.icon_bounce_y.get(idx),
            ) {
                let glow = self
                    .icon_glows
                    .get(idx)
                    .copied()
                    .unwrap_or(Spring::new(0.0));
                prev.insert(
                    id,
                    PreservedSprings {
                        scale: sc,
                        axis: ax,
                        bounce: bn,
                        glow,
                        focus: self
                            .icon_focus
                            .get(idx)
                            .copied()
                            .unwrap_or(Spring::new(0.0)),
                    },
                );
            }
        }
        let had_any = !prev.is_empty();
        let n = frame.items.len();
        let mut new_ids = Vec::with_capacity(n);
        let mut new_scales = Vec::with_capacity(n);
        let mut new_axes = Vec::with_capacity(n);
        let mut new_bounces = Vec::with_capacity(n);
        let mut new_glows = Vec::with_capacity(n);
        let mut new_focus = Vec::with_capacity(n);

        for (idx, item) in frame.items.iter().enumerate() {
            let id = self
                .apps
                .get(idx)
                .map_or_else(|| format!("slot-{idx}"), |a| a.id.clone());
            let target_axis = if horizontal {
                item.rect.x + item.rect.width * 0.5
            } else {
                item.rect.y + item.rect.height * 0.5
            };
            let previous = prev.remove(&id);
            new_focus.push(previous.as_ref().map_or(Spring::new(0.0), |p| p.focus));
            if let Some(p) = previous {
                new_scales.push(p.scale);
                new_axes.push(p.axis);
                new_bounces.push(p.bounce);
                new_glows.push(p.glow);
            } else if had_any {
                let mut sc = Spring::new(0.05);
                sc.velocity = 11.0;
                sc.set_target(item.scale);
                let mut bn = Spring::new(-16.0);
                bn.velocity = 340.0;
                new_scales.push(sc);
                new_axes.push(Spring::new(target_axis));
                new_bounces.push(bn);
                new_glows.push(Spring::new(0.9));
            } else {
                new_scales.push(Spring::new(item.scale));
                new_axes.push(Spring::new(target_axis));
                new_bounces.push(Spring::new(0.0));
                new_glows.push(Spring::new(0.0));
            }
            new_ids.push(id);
        }
        self.icon_ids = new_ids;
        self.icon_scales = new_scales;
        self.icon_x_offsets = new_axes;
        self.icon_bounce_y = new_bounces;
        self.icon_glows = new_glows;
        self.icon_focus = new_focus;
    }

    pub fn sync_icon_springs(&mut self, frame: &LayoutFrame, dt_sec: f32) -> bool {
        let horizontal = matches!(
            self.config.position,
            DockPosition::Bottom | DockPosition::Top
        );
        let ids_mismatch = self.icon_ids.len() != frame.items.len()
            || self
                .icon_ids
                .iter()
                .zip(self.apps.iter())
                .any(|(id, app)| id != &app.id);
        if ids_mismatch || self.icon_scales.len() != frame.items.len() {
            self.reconcile_icon_springs(frame, horizontal);
        }

        let base_tuning: SpringParams = self.config.animation_preset.tuning().into();
        let leave_tuning = if self.cursor_local_dip.is_none()
            && self.config.animation_preset != AnimationPreset::ReduceMotion
        {
            SpringParams {
                stiffness: base_tuning.stiffness * 0.65,
                damping: base_tuning.damping * 0.84,
            }
        } else {
            base_tuning
        };

        let mut active = self.step_hover_presence_and_cursor(dt_sec, base_tuning);
        let prev_gap = self.external_drag_gap.value;
        self.external_drag_gap.set_target(
            if self.external_drag_active && self.external_drag_slot.is_some() {
                1.0
            } else {
                0.0
            },
        );
        active |= self.external_drag_gap.step(dt_sec, base_tuning);
        let gap_px = (frame.effective_icon_size + self.config.icon_spacing_dip)
            * self.external_drag_gap.value.clamp(0.0, 1.0);
        let drop_slot = self
            .external_drag_slot
            .unwrap_or(self.pinned_count)
            .min(frame.items.len());

        active |= self.step_island_and_gap(
            frame,
            horizontal,
            gap_px,
            prev_gap,
            drop_slot,
            dt_sec,
            leave_tuning,
        );
        active |= self.step_per_icon_springs(
            frame,
            horizontal,
            gap_px,
            drop_slot,
            dt_sec,
            base_tuning,
            leave_tuning,
        );
        active
    }

    #[allow(clippy::too_many_arguments)]
    fn step_per_icon_springs(
        &mut self,
        frame: &LayoutFrame,
        horizontal: bool,
        gap_px: f32,
        drop_slot: usize,
        dt_sec: f32,
        base_tuning: SpringParams,
        leave_tuning: SpringParams,
    ) -> bool {
        let mut active = false;
        let mag_span = (self.config.magnification_scale - 1.0).max(0.15);
        for (idx, item) in frame.items.iter().enumerate() {
            let mut axis_c = if horizontal {
                item.rect.x + item.rect.width * 0.5
            } else {
                item.rect.y + item.rect.height * 0.5
            };
            if gap_px > 0.1 {
                axis_c += if idx < drop_slot {
                    -gap_px * 0.5
                } else {
                    gap_px * 0.5
                };
            }
            let focused = self
                .apps
                .get(idx)
                .is_some_and(|app| app.state == core_types::WindowState::Focused);
            let focus = f32::from(focused);
            if self.icon_x_offsets[idx].value == 0.0 && self.icon_x_offsets[idx].target == 0.0 {
                // The first frame already knows every slot position.
                self.icon_x_offsets[idx] = Spring::new(axis_c);
            }
            if self.config.animation_preset == AnimationPreset::ReduceMotion {
                self.icon_scales[idx] = Spring::new(item.scale);
                self.icon_x_offsets[idx] = Spring::new(axis_c);
                self.icon_bounce_y[idx] = Spring::new(0.0);
                self.icon_glows[idx] = Spring::new(f32::from(self.hovered_index == Some(idx)));
                self.icon_focus[idx] = Spring::new(focus);
                continue;
            }
            self.icon_focus[idx].set_target(focus);
            active |= self.icon_focus[idx].step(
                dt_sec,
                SpringParams {
                    stiffness: 420.0,
                    damping: 35.0,
                },
            );
            let press = if self.pressed_index == Some(idx) && self.dragging_index.is_none() {
                0.936
            } else {
                1.0
            };
            self.icon_scales[idx].set_target(item.scale * press);
            self.icon_x_offsets[idx].set_target(axis_c);
            let bounce_target = if self.pressed_index == Some(idx) {
                -2.2
            } else {
                0.0
            };
            self.icon_bounce_y[idx].set_target(bounce_target);
            active |= self.icon_scales[idx].step(dt_sec, leave_tuning);
            active |= self.icon_x_offsets[idx].step(dt_sec, leave_tuning);
            active |= self.icon_bounce_y[idx].step(dt_sec, base_tuning);

            let glow_target = if self.hovered_index == Some(idx) {
                1.0
            } else {
                ((item.scale - 1.0) / mag_span).clamp(0.0, 0.72)
            };
            let glow_tuning = if glow_target > self.icon_glows[idx].value {
                SpringParams {
                    stiffness: 440.0,
                    damping: 34.0,
                }
            } else {
                // Luminous comet trail tail as cursor moves or leaves
                SpringParams {
                    stiffness: 155.0,
                    damping: 24.0,
                }
            };
            self.icon_glows[idx].set_target(glow_target);
            active |= self.icon_glows[idx].step(dt_sec, glow_tuning);
        }
        active
    }

    fn step_hover_presence_and_cursor(&mut self, dt_sec: f32, _base_tuning: SpringParams) -> bool {
        let mut active = false;
        let show = self.hovered_index.is_some()
            && self.dragging_index.is_none()
            && !self.external_drag_active
            && !self.preview_open;
        active |= self.tooltip.tick(
            dt_sec,
            show,
            self.config.animation_preset == AnimationPreset::ReduceMotion,
        );

        let hovering = self.cursor_local_dip.is_some();
        let presence_params = if hovering {
            SpringParams {
                stiffness: 260.0,
                damping: 24.0,
            }
        } else {
            SpringParams {
                stiffness: 105.0,
                damping: 18.0,
            }
        };
        self.hover_presence
            .set_target(if hovering { 1.0 } else { 0.0 });
        active |= self.hover_presence.step(dt_sec, presence_params);

        if let Some((cx, cy)) = self.cursor_local_dip {
            if !self.cursor_tracker_init {
                self.cursor_smooth_x = Spring::new(cx);
                self.cursor_smooth_y = Spring::new(cy);
                self.cursor_tracker_init = true;
            } else {
                let ptr_params = SpringParams {
                    stiffness: 280.0,
                    damping: 26.0,
                };
                self.cursor_smooth_x.set_target(cx);
                self.cursor_smooth_y.set_target(cy);
                active |= self.cursor_smooth_x.step(dt_sec, ptr_params);
                active |= self.cursor_smooth_y.step(dt_sec, ptr_params);
            }
        }
        active
    }

    #[allow(clippy::too_many_arguments)]
    fn step_island_and_gap(
        &mut self,
        frame: &LayoutFrame,
        horizontal: bool,
        gap_px: f32,
        prev_gap: f32,
        drop_slot: usize,
        dt_sec: f32,
        tuning: SpringParams,
    ) -> bool {
        let mut active = false;
        let island_idx = match self.config.layout {
            LayoutMode::SplitIslands | LayoutMode::DualBar => 1,
            _ => 0,
        };
        let island = frame
            .islands
            .get(island_idx)
            .or_else(|| frame.islands.first())
            .copied()
            .unwrap_or(frame.surface_bounds);
        let base_span = if horizontal {
            island.width
        } else {
            island.height
        };
        let target_span = base_span + gap_px;
        if self.island_width_spring.value <= 1.0 {
            self.island_width_spring = Spring::new(target_span);
        } else {
            self.island_width_spring.set_target(target_span);
            active |= self.island_width_spring.step(dt_sec, tuning);
        }
        let step_px = frame.effective_icon_size + self.config.icon_spacing_dip;
        let item_c = |i: usize| {
            let r = frame.items[i].rect;
            if horizontal {
                r.x + r.width * 0.5
            } else {
                r.y + r.height * 0.5
            }
        };
        let gap_c = if frame.items.is_empty() {
            if horizontal {
                island.x + island.width * 0.5
            } else {
                island.y + island.height * 0.5
            }
        } else if drop_slot == 0 {
            item_c(0) - step_px * 0.5
        } else if drop_slot < frame.items.len() {
            (item_c(drop_slot - 1) + item_c(drop_slot)) * 0.5
        } else {
            item_c(frame.items.len() - 1) + step_px * 0.5
        };
        if self.external_drag_active && prev_gap <= 0.02 {
            self.external_drag_axis_dip = Spring::new(gap_c);
        } else {
            self.external_drag_axis_dip.set_target(gap_c);
            active |= self.external_drag_axis_dip.step(dt_sec, tuning);
        }
        active
    }
}
