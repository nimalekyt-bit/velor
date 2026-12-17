use windows::Win32::Graphics::Direct3D11::{ID3D11DeviceContext, ID3DUserDefinedAnnotation};
use windows::core::{Interface, PCWSTR};

pub struct GpuScope {
    annotation: Option<ID3DUserDefinedAnnotation>,
}

impl GpuScope {
    #[must_use]
    pub fn begin(context: &ID3D11DeviceContext, label: &str) -> Self {
        let annotation: Option<ID3DUserDefinedAnnotation> = context.cast().ok();
        if let Some(ref ann) = annotation {
            let wide: Vec<u16> = label.encode_utf16().chain(Some(0)).collect();
            // SAFETY: Valid null-terminated UTF-16 string passed to ID3DUserDefinedAnnotation::BeginEvent.
            unsafe {
                let _ = ann.BeginEvent(PCWSTR(wide.as_ptr()));
            }
        }
        Self { annotation }
    }
}

impl Drop for GpuScope {
    fn drop(&mut self) {
        if let Some(ref ann) = self.annotation {
            // SAFETY: Matches BeginEvent called in GpuScope::begin.
            unsafe {
                let _ = ann.EndEvent();
            }
        }
    }
}
