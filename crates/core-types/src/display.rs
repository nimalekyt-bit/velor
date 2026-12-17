use serde::{Deserialize, Serialize};

use crate::geometry::{DipRect, PhysicalRect, ScaleFactor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MonitorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayAspect {
    Standard,
    Ultrawide,
    SuperUltrawide,
    Portrait,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: MonitorId,
    pub device_name: String,
    pub bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub dpi: u32,
    pub refresh_hz: u32,
    pub is_primary: bool,
    pub is_hdr: bool,
    pub is_oled_hint: bool,
}

impl MonitorInfo {
    #[must_use]
    pub fn scale_factor(&self) -> ScaleFactor {
        ScaleFactor::from_dpi(self.dpi)
    }

    #[must_use]
    pub fn logical_size(&self) -> (f32, f32) {
        let s = self.scale_factor().factor();
        (
            self.bounds.width() as f32 / s,
            self.bounds.height() as f32 / s,
        )
    }

    #[must_use]
    pub fn work_area_logical(&self) -> DipRect {
        let s = self.scale_factor().factor();
        let rel_x = (self.work_area.left - self.bounds.left) as f32 / s;
        let rel_y = (self.work_area.top - self.bounds.top) as f32 / s;
        let w = (self.work_area.width().max(1) as f32) / s;
        let h = (self.work_area.height().max(1) as f32) / s;
        DipRect::new(rel_x, rel_y, w, h)
    }

    #[must_use]
    pub fn aspect(&self) -> DisplayAspect {
        let w = self.bounds.width().max(1) as f32;
        let h = self.bounds.height().max(1) as f32;
        if h > w {
            DisplayAspect::Portrait
        } else {
            let ratio = w / h;
            if ratio >= 3.1 {
                DisplayAspect::SuperUltrawide
            } else if ratio >= 2.1 {
                DisplayAspect::Ultrawide
            } else {
                DisplayAspect::Standard
            }
        }
    }
}
