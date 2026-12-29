use core_types::PhysicalRect;
use std::time::Instant;
use win_platform::window_tracker::poll_global_mouse_and_fg;

use crate::ui_surfaces::UiSurfaces;

pub fn check_and_dismiss_popups(surfaces: &mut UiSurfaces) {
    let active_pop = surfaces
        .control_center
        .as_ref()
        .filter(|p| !p.is_closing())
        .map(|p| p.dismiss_rect())
        .or_else(|| {
            surfaces
                .calendar
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        })
        .or_else(|| {
            surfaces
                .tray_popover
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        })
        .or_else(|| {
            surfaces
                .stack_popover
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        })
        .or_else(|| {
            surfaces
                .notifications
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        })
        .or_else(|| {
            surfaces
                .spotlight
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        })
        .or_else(|| {
            surfaces
                .popup
                .as_ref()
                .filter(|p| !p.is_closing())
                .map(|p| p.dismiss_rect())
        });
    if surfaces.popup_dismiss.check_should_dismiss(active_pop) {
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
        if let Some(ref mut p) = surfaces.popup {
            p.request_close();
        }
    }
}

pub struct PopupDismissGuard {
    active_hwnd: isize,
    opened_at: Instant,
    was_mouse_down: bool,
    initial_fg: isize,
}

impl Default for PopupDismissGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl PopupDismissGuard {
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_hwnd: 0,
            opened_at: Instant::now(),
            was_mouse_down: false,
            initial_fg: 0,
        }
    }

    pub fn check_should_dismiss(&mut self, active_popup: Option<(isize, PhysicalRect)>) -> bool {
        let (mouse_down, (cx, cy), fg, fg_pid) = poll_global_mouse_and_fg();
        let Some((hwnd, bounds)) = active_popup else {
            self.active_hwnd = 0;
            self.was_mouse_down = mouse_down;
            return false;
        };
        if hwnd != self.active_hwnd {
            self.active_hwnd = hwnd;
            self.opened_at = Instant::now();
            self.was_mouse_down = mouse_down;
            self.initial_fg = fg;
            return false;
        }
        let fresh_click = mouse_down && !self.was_mouse_down;
        self.was_mouse_down = mouse_down;
        if self.opened_at.elapsed().as_millis() < 140 {
            return false;
        }
        if fresh_click
            && (cx < bounds.left || cx >= bounds.right || cy < bounds.top || cy >= bounds.bottom)
        {
            return true;
        }
        if fg != 0
            && fg != self.active_hwnd
            && fg != self.initial_fg
            && fg_pid != std::process::id()
        {
            return true;
        }
        false
    }
}
