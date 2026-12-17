use config::profiles::HardwareSnapshot;
use thiserror::Error;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_DEBUG, D3D11_SDK_VERSION,
    D3D11CreateDevice, ID3D11Debug, ID3D11Device, ID3D11DeviceContext,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1,
};
use windows::core::Interface;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("DXGI/D3D11 initialization failed: {0}")]
    Win32(#[from] windows::core::Error),
}

#[derive(Debug, Clone)]
pub struct HardwareProbe {
    pub snapshot: HardwareSnapshot,
    pub selected_adapter_index: Option<u32>,
}

pub struct GpuDevice {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub probe: HardwareProbe,
    pub debug_enabled: bool,
}

impl GpuDevice {
    pub fn create_hardware_preferred(
        gpu_debug: bool,
        on_battery: bool,
    ) -> Result<Self, DeviceError> {
        let probe = probe_best_igpu_or_adapter(on_battery);
        let mut flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if gpu_debug {
            flags |= D3D11_CREATE_DEVICE_DEBUG;
        }

        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut device = None;
        let mut context = None;
        let mut out_level = D3D_FEATURE_LEVEL::default();

        // Try selected adapter first; if gpu_debug fails (Graphics Tools optional feature missing), retry without debug flag.
        let mut attempt = |dev_flags, use_adapter: bool| -> windows::core::Result<()> {
            if use_adapter && let Some(idx) = probe.selected_adapter_index {
                // SAFETY: Enumerating DXGI adapter and creating D3D11 device on it.
                unsafe {
                    let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
                    let adapter: IDXGIAdapter1 = factory.EnumAdapters1(idx)?;
                    return D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        None,
                        dev_flags,
                        Some(&feature_levels),
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        Some(&mut out_level),
                        Some(&mut context),
                    );
                }
            }
            // SAFETY: Creating default D3D11 hardware device.
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    dev_flags,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    Some(&mut out_level),
                    Some(&mut context),
                )
            }
        };

        let mut actual_debug = gpu_debug;
        if attempt(flags, true).is_err() {
            actual_debug = false;
            attempt(D3D11_CREATE_DEVICE_BGRA_SUPPORT, false)?;
        }

        Ok(Self {
            device: device.expect("D3D11 device created"),
            context: context.expect("D3D11 context created"),
            probe,
            debug_enabled: actual_debug,
        })
    }

    pub fn create_warp(gpu_debug: bool) -> Result<Self, DeviceError> {
        let mut flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if gpu_debug {
            flags |= D3D11_CREATE_DEVICE_DEBUG;
        }
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut device = None;
        let mut context = None;
        let mut out_level = D3D_FEATURE_LEVEL::default();

        // SAFETY: Creating standard D3D11 WARP software device for headless visual verification.
        let res = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                flags,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut out_level),
                Some(&mut context),
            )
        };
        let mut actual_debug = gpu_debug;
        if res.is_err() && gpu_debug {
            actual_debug = false;
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    Some(&mut out_level),
                    Some(&mut context),
                )?;
            }
        } else {
            res?;
        }

        Ok(Self {
            device: device.expect("WARP device created"),
            context: context.expect("WARP context created"),
            probe: HardwareProbe {
                snapshot: HardwareSnapshot {
                    gpu_description: "Microsoft Basic Render Driver (WARP)".to_owned(),
                    dedicated_vram_mb: 0,
                    on_battery: false,
                    is_software_adapter: true,
                },
                selected_adapter_index: None,
            },
            debug_enabled: actual_debug,
        })
    }

    pub fn is_device_lost(&self) -> bool {
        // SAFETY: Checking D3D11 device removal status.
        unsafe { self.device.GetDeviceRemovedReason().is_err() }
    }

    pub fn report_live_objects_if_debug(&self) {
        if !self.debug_enabled {
            return;
        }
        if let Ok(debug) = self.device.cast::<ID3D11Debug>() {
            use windows::Win32::Graphics::Direct3D11::{
                D3D11_RLDO_IGNORE_INTERNAL, D3D11_RLDO_SUMMARY,
            };
            // SAFETY: Calling ReportLiveDeviceObjects when debug layer is active.
            unsafe {
                let _ =
                    debug.ReportLiveDeviceObjects(D3D11_RLDO_SUMMARY | D3D11_RLDO_IGNORE_INTERNAL);
            }
        }
    }
}

#[must_use]
pub fn probe_best_igpu_or_adapter(on_battery: bool) -> HardwareProbe {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return HardwareProbe {
            snapshot: HardwareSnapshot {
                gpu_description: "Unknown DXGI Adapter".to_owned(),
                dedicated_vram_mb: 512,
                on_battery,
                is_software_adapter: false,
            },
            selected_adapter_index: None,
        };
    };

    let mut best_idx = None;
    let mut best_score = i64::MIN;
    let mut best_desc = "Default GPU".to_owned();
    let mut best_vram = 0_u64;
    let mut best_sw = false;

    for idx in 0_u32..8 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(idx) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        let is_sw = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
        let name_len = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..name_len]);
        let vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);

        // Prefer hardware iGPU (smaller dedicated VRAM, non-software) to avoid waking dGPU on Optimus laptops.
        let mut score = if is_sw { -10_000 } else { 1_000 };
        if !is_sw && vram_mb <= 1024 {
            score += 500;
        }
        if best_idx.is_none() || score > best_score {
            best_idx = Some(idx);
            best_score = score;
            best_desc = name;
            best_vram = vram_mb;
            best_sw = is_sw;
        }
    }

    HardwareProbe {
        snapshot: HardwareSnapshot {
            gpu_description: best_desc,
            dedicated_vram_mb: best_vram,
            on_battery,
            is_software_adapter: best_sw,
        },
        selected_adapter_index: best_idx,
    }
}
