use super::spectrum::{Analyzer, Levels};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_NOPERSIST,
    IAudioCaptureClient, IAudioClient, IMMDevice, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::core::GUID;

const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

#[derive(Debug, Clone, Copy)]
enum Encoding {
    F32,
    I16,
    I24,
    I32,
}

impl Encoding {
    fn decode(self, x: &[u8]) -> f32 {
        match self {
            Self::F32 => f32::from_le_bytes([x[0], x[1], x[2], x[3]]),
            Self::I16 => i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.,
            Self::I24 => i32::from_le_bytes([0, x[0], x[1], x[2]]) as f32 / 2147483648.,
            Self::I32 => i32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f32 / 2147483648.,
        }
    }
}

struct Format {
    encoding: Encoding,
    stride: usize,
    sample_bytes: usize,
    rate: u32,
    channels: usize,
}

impl Format {
    unsafe fn parse(ptr: *const WAVEFORMATEX) -> Option<Self> {
        // SAFETY: GetMixFormat owns at least a packed WAVEFORMATEX followed by cbSize bytes.
        let fmt = unsafe { ptr.read_unaligned() };
        let kind = match fmt.wFormatTag {
            1 => PCM,
            3 => FLOAT,
            0xfffe
                if usize::from(fmt.cbSize)
                    >= size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>() =>
            {
                // SAFETY: checked the length above. Read the packed GUID by value.
                unsafe {
                    ptr.cast::<WAVEFORMATEXTENSIBLE>()
                        .read_unaligned()
                        .SubFormat
                }
            }
            _ => return None,
        };
        let encoding = match (kind, fmt.wBitsPerSample) {
            (FLOAT, 32) => Encoding::F32,
            (PCM, 16) => Encoding::I16,
            (PCM, 24) => Encoding::I24,
            (PCM, 32) => Encoding::I32,
            _ => return None,
        };
        let channels = usize::from(fmt.nChannels);
        let stride = usize::from(fmt.nBlockAlign);
        let rate = fmt.nSamplesPerSec;
        let sample_bytes = usize::from(fmt.wBitsPerSample / 8);
        if !(1..=32).contains(&channels)
            || !(8000..=384000).contains(&rate)
            || stride != channels * sample_bytes
        {
            return None;
        }
        Some(Self {
            encoding,
            stride,
            sample_bytes,
            rate,
            channels,
        })
    }
}

pub(super) struct Stream {
    capture: IAudioCaptureClient,
    client: IAudioClient,
    format: Format,
    analyzer: Analyzer,
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: initialized on this COM thread, no buffers outstanding.
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

impl Stream {
    pub fn open(device: &IMMDevice, wake: Option<HANDLE>) -> Option<Self> {
        // Use a fresh IAudioClient for drivers rejecting event-driven
        // loopback. Re-initialising a failed client isn't supported.
        wake.and_then(|h| Self::init(device, Some(h)))
            .or_else(|| Self::init(device, None))
    }

    fn init(device: &IMMDevice, wake: Option<HANDLE>) -> Option<Self> {
        // SAFETY: device comes exclusively from EnumAudioEndpoints(eRender).
        // Mix format memory stays valid through Initialize and is always freed.
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
            let ptr = client.GetMixFormat().ok()?;
            if ptr.is_null() {
                return None;
            }
            let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
                | AUDCLNT_STREAMFLAGS_NOPERSIST
                | if wake.is_some() {
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                } else {
                    0
                };
            let format = Format::parse(ptr).and_then(|fmt| {
                client
                    .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, ptr, None)
                    .ok()?;
                Some(fmt)
            });
            CoTaskMemFree(Some(ptr.cast()));
            let format = format?;
            if let Some(event) = wake {
                client.SetEventHandle(event).ok()?;
            }
            let capture = client.GetService().ok()?;
            let analyzer = Analyzer::new(format.rate, format.channels);
            client.Start().ok()?;
            Some(Self {
                client,
                capture,
                format,
                analyzer,
            })
        }
    }

    pub fn sample(&mut self, out: &mut Levels) -> windows::core::Result<bool> {
        let mut received = false;
        // SAFETY: get/release pairs stay on this worker. Access only the interleaved
        // frames reported by the driver. Silent buffers may have a null data pointer.
        unsafe {
            for _ in 0..16 {
                if self.capture.GetNextPacketSize()? == 0 {
                    break;
                }
                let (mut ptr, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture
                    .GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
                if frames == 0 {
                    break;
                }
                received = true;
                if flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0 {
                    self.analyzer.clear();
                }
                if ptr.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    self.analyzer.clear();
                } else {
                    let fmt = &self.format;
                    let bytes = std::slice::from_raw_parts(ptr, frames as usize * fmt.stride);
                    // Several virtual mixers send real packets of zeroes without
                    // AUDCLNT_BUFFERFLAGS_SILENT. Skip the whole filter bank.
                    if bytes.iter().all(|&b| b == 0) {
                        self.analyzer.clear();
                    } else {
                        for frame in bytes.chunks_exact(fmt.stride) {
                            for (ch, sample) in frame.chunks_exact(fmt.sample_bytes).enumerate() {
                                self.analyzer.push(ch, fmt.encoding.decode(sample), out);
                            }
                        }
                    }
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(received)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_decoding_preserves_sign_and_float_support() {
        assert_eq!(Encoding::I16.decode(&[0, 128]), -1.0);
        assert_eq!(Encoding::I24.decode(&[0, 0, 192]), -0.5);
        assert_eq!(Encoding::I32.decode(&[0, 0, 0, 64]), 0.5);
        assert_eq!(Encoding::F32.decode(&0.25f32.to_le_bytes()), 0.25);
    }
    #[test]
    fn extensible_float_and_invalid_alignment() {
        let mut wave = WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: 0xfffe,
                nChannels: 2,
                nSamplesPerSec: 48000,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 22,
                ..Default::default()
            },
            SubFormat: FLOAT,
            ..Default::default()
        };
        // SAFETY: local packed object has room for the entire format.
        unsafe {
            assert_eq!(Format::parse(&raw const wave.Format).unwrap().channels, 2);
            wave.Format.nBlockAlign = 3;
            assert!(Format::parse(&raw const wave.Format).is_none());
            wave.Format.cbSize = 0;
            assert!(Format::parse(&raw const wave.Format).is_none());
        }
    }
}
