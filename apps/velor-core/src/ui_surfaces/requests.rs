use super::*;
pub(super) fn dismiss_transient_popups(surfaces: &mut UiSurfaces) {
    if let Some(panel) = &mut surfaces.notifications {
        panel.request_close();
    }
    if let Some(ref mut p) = surfaces.control_center {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.spotlight {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.calendar {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.tray_popover {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.stack_popover {
        p.request_close();
    }
}

pub(super) fn dismiss_all_popups(surfaces: &mut UiSurfaces) {
    dismiss_transient_popups(surfaces);
    if let Some(ref mut p) = surfaces.popup {
        p.request_close();
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn handle_open_requests(
    mon: &MonitorInfo,
    i18n: &I18nService,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    if guard.dismiss_transient_requested {
        guard.dismiss_transient_requested = false;
        dismiss_transient_popups(surfaces);
    }
    if guard.dismiss_popups_requested {
        guard.dismiss_popups_requested = false;
        dismiss_all_popups(surfaces);
    }
    let target_mon = surfaces
        .popup_monitor
        .clone()
        .unwrap_or_else(|| mon.clone());
    let outputs = std::mem::take(&mut guard.show_outputs_requested);
    if guard.toggle_control_center_requested || outputs {
        guard.toggle_control_center_requested = false;
        let was = surfaces
            .control_center
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if outputs || !was {
            surfaces.control_center =
                ControlCenterPopup::open(&target_mon, theme, guard, rctx).ok();
            if outputs && let Some(cc) = &mut surfaces.control_center {
                cc.show_outputs();
            }
        }
    }
    let history = std::mem::take(&mut guard.show_history_requested);
    if (guard.toggle_spotlight_requested || history) && !guard.session_locked {
        guard.toggle_spotlight_requested = false;
        let was = surfaces
            .spotlight
            .as_ref()
            .is_some_and(|p| !p.is_closing() && p.in_history() == history);
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.spotlight = SpotlightPopup::open(&target_mon, guard, rctx, i18n).ok();
            if history && let Some(sp) = &mut surfaces.spotlight {
                sp.show_history(guard, i18n);
            }
        }
    }
    if guard.toggle_calendar_requested {
        guard.toggle_calendar_requested = false;
        let was = surfaces.calendar.as_ref().is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.calendar = CalendarPopover::open(&target_mon, guard, rctx).ok();
        }
    }
    if std::mem::take(&mut guard.toggle_notifications_requested) {
        let was = surfaces
            .notifications
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.notifications =
                crate::notification_panel::NotificationPanel::open(&target_mon, guard, rctx).ok();
        }
    }
    if let Some(anchor_raw) = guard.toggle_tray_requested.take() {
        let was = surfaces
            .tray_popover
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            let anchor_x = if anchor_raw < 0 {
                target_mon.bounds.right - (180.0 * target_mon.scale_factor().factor()) as i32
            } else {
                anchor_raw
            };
            surfaces.tray_popover =
                TrayPopover::open(&target_mon, anchor_x, &surfaces.tray_bridge, guard, rctx).ok();
        }
    }
    if let Some(anchor_raw) = guard.toggle_stack_requested.take() {
        let was = surfaces
            .stack_popover
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            let ax = if anchor_raw < 0 {
                target_mon.bounds.right - (180.0 * target_mon.scale_factor().factor()) as i32
            } else {
                anchor_raw
            };
            surfaces.stack_popover =
                StackPopover::open(&target_mon, ax, guard.config.position, guard, rctx).ok();
        }
    }
    if guard.open_settings_requested {
        guard.open_settings_requested = false;
        if !open_external(surfaces) {
            match surfaces.settings {
                Some(ref win) => win.bring_to_front(),
                None => surfaces.settings = SettingsWindow::open(mon, guard, rctx).ok(),
            }
        }
    }
}
