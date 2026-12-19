use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIOutput6};
use windows::core::Interface;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdrOutputInfo {
    pub is_hdr: bool,
    pub max_luminance_nits: f32,
    pub specular_headroom_scale: f32,
}

impl Default for HdrOutputInfo {
    fn default() -> Self {
        Self {
            is_hdr: false,
            max_luminance_nits: 250.0,
            specular_headroom_scale: 1.0,
        }
    }
}

#[must_use]
pub fn reinhard_tonemap(linear: f32, hdr_white_nits: f32) -> f32 {
    let scale = (hdr_white_nits / 80.0).max(1.0);
    let x = (linear / scale).max(0.0);
    x / (1.0 + x)
}

#[must_use]
pub fn compute_specular_headroom(is_hdr: bool, max_luminance_nits: f32) -> f32 {
    if !is_hdr {
        return 1.0;
    }
    (0.72 + 0.20 * reinhard_tonemap(1.0, max_luminance_nits.max(400.0))).clamp(0.62, 0.90)
}

#[must_use]
pub fn query_primary_hdr_info(device: &ID3D11Device) -> HdrOutputInfo {
    // SAFETY: Querying IDXGIOutput6 descriptor for primary display output color space & peak luminance.
    unsafe {
        let Ok(dxgi_dev) = device.cast::<IDXGIDevice>() else {
            return HdrOutputInfo::default();
        };
        let Ok(adapter) = dxgi_dev.GetAdapter() else {
            return HdrOutputInfo::default();
        };
        let Ok(output) = adapter.EnumOutputs(0) else {
            return HdrOutputInfo::default();
        };
        let Ok(output6) = output.cast::<IDXGIOutput6>() else {
            return HdrOutputInfo::default();
        };
        let Ok(desc) = output6.GetDesc1() else {
            return HdrOutputInfo::default();
        };
        let is_hdr = desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
        let max_nits = if desc.MaxLuminance > 1.0 {
            desc.MaxLuminance
        } else if is_hdr {
            1000.0
        } else {
            250.0
        };
        HdrOutputInfo {
            is_hdr,
            max_luminance_nits: max_nits,
            specular_headroom_scale: compute_specular_headroom(is_hdr, max_nits),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_specular_headroom_tames_peak_highlights() {
        assert!((compute_specular_headroom(false, 250.0) - 1.0).abs() < f32::EPSILON);
        let h400 = compute_specular_headroom(true, 400.0);
        let h1000 = compute_specular_headroom(true, 1000.0);
        assert!((0.62..=0.90).contains(&h400));
        assert!((0.62..=0.90).contains(&h1000));
        assert!(h1000 < h400);
    }
}
