use core_types::QualityTier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareSnapshot {
    pub gpu_description: String,
    pub dedicated_vram_mb: u64,
    pub on_battery: bool,
    pub is_software_adapter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRenderProfile {
    pub tier: QualityTier,
    pub blur_half_res: bool,
    pub allow_desktop_duplication: bool,
    pub target_fps_cap: Option<u32>,
}

#[must_use]
pub fn resolve_render_profile(
    requested: QualityTier,
    hw: &HardwareSnapshot,
) -> ResolvedRenderProfile {
    let effective = match requested {
        QualityTier::Auto => {
            if hw.on_battery || hw.is_software_adapter {
                QualityTier::Eco
            } else if hw.dedicated_vram_mb >= 1024 {
                QualityTier::Ultra
            } else {
                QualityTier::Balanced
            }
        }
        other => other,
    };

    match effective {
        QualityTier::Ultra | QualityTier::Auto => ResolvedRenderProfile {
            tier: QualityTier::Ultra,
            blur_half_res: false,
            allow_desktop_duplication: true,
            target_fps_cap: None,
        },
        QualityTier::Balanced => ResolvedRenderProfile {
            tier: QualityTier::Balanced,
            blur_half_res: true,
            allow_desktop_duplication: true,
            target_fps_cap: Some(120),
        },
        QualityTier::Eco => ResolvedRenderProfile {
            tier: QualityTier::Eco,
            blur_half_res: true,
            allow_desktop_duplication: false,
            target_fps_cap: Some(60),
        },
    }
}
