//! Bounded first-frame WIC decode for an explicitly selected local file.
use super::*;
use windows::Win32::Graphics::Imaging::WICDecodeMetadataCacheOnDemand;
use windows::Win32::System::Com::CoUninitialize;

pub struct Picture {
    pub original: [u32; 2],
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

fn fit(width: u32, height: u32) -> Option<[u32; 2]> {
    if width == 0
        || height == 0
        || width.max(height) > 16_384
        || width.checked_mul(height)? > 32_000_000
    {
        return None;
    }
    let scale = (1008. / f64::from(width))
        .min(392. / f64::from(height))
        .min(1.);
    Some([width, height].map(|n| (f64::from(n) * scale).round().max(1.) as u32))
}

impl Picture {
    /// Copy at most the pixels we can display at 200% DPI. Input is premultiplied RGBA.
    pub fn from_rgba(width: u32, height: u32, src: &[u8]) -> Option<Self> {
        let [w, h] = fit(width, height)?;
        if src.len() != (width * height * 4) as usize {
            return None;
        }
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        if [w, h] == [width, height] {
            rgba.extend_from_slice(src);
        } else {
            for y in 0..h {
                let row = (2 * y + 1) * height / (2 * h) * width;
                for x in 0..w {
                    let offset = ((row + (2 * x + 1) * width / (2 * w)) * 4) as usize;
                    rgba.extend_from_slice(&src[offset..offset + 4]);
                }
            }
        }
        Some(Self {
            original: [width, height],
            size: [w, h],
            rgba,
        })
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: One successful CoInitializeEx on this thread, after all child objects drop.
        unsafe { CoUninitialize() };
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Option<Picture> {
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    // SAFETY: The stream borrows this immutable slice for the duration of the call.
    // Only the bounded scaled output is copied out of WIC.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let _apartment = Apartment;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&raw mut width, &raw mut height).ok()?;
        let [w, h] = fit(width, height)?;
        let rgba = scale_frame_to_rgba(&factory, &frame, w, h)?;
        Some(Picture {
            original: [width, height],
            size: [w, h],
            rgba,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_before_allocating_and_preserves_aspect() {
        assert_eq!(fit(1920, 1080), Some([697, 392]));
        assert_eq!(fit(3000, 1000), Some([1008, 336]));
        assert_eq!(fit(20, 16), Some([20, 16]));
        assert_eq!(fit(0, 1), None);
        assert_eq!(fit(u32::MAX, 1), None);
        assert_eq!(fit(8192, 8192), None);
        assert!(Picture::from_rgba(2, 2, &[255; 15]).is_none());
        let data = [21, 12, 14, 76].repeat(1040);
        let pic = Picture::from_rgba(1, 1040, &data).unwrap();
        assert_eq!(pic.original, [1, 1040]);
        assert_eq!(pic.size, [1, 392]);
        assert_eq!(pic.rgba, [21, 12, 14, 76].repeat(392));
    }
    #[test]
    fn wic_reads_only_a_bounded_first_frame() {
        let bytes = include_bytes!("../../../../assets/branding/velor-icon.png");
        let pic = decode(bytes).unwrap();
        assert!(pic.size[0] <= 1008 && pic.size[1] <= 392);
        assert_eq!(pic.rgba.len(), (pic.size[0] * pic.size[1] * 4) as usize);
        assert!(decode(&bytes[..8]).is_none());
    }
}
