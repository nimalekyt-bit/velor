use windows::Win32::System::Registry::{
    HKEY, KEY_READ, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::core::{PCWSTR, PWSTR, w};

pub(super) struct Key(pub HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: only owned handles from RegOpenKeyExW are wrapped.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

pub(super) struct Record {
    pub name: String,
    pub start: u64,
    pub desktop: bool,
}

fn started(start: Option<u64>, stop: Option<u64>, now: u64) -> Option<u64> {
    // Never treat a missing timestamp, a permission flag, or a partially
    // written pair as an active capture. Only an explicit zero means open.
    start.filter(|t| *t > 0 && *t <= now && stop == Some(0))
}

impl Key {
    pub fn open(parent: HKEY, name: PCWSTR) -> Option<Self> {
        let mut key = HKEY::default();
        // SAFETY: parent outlives this call and name is a terminated UTF-16 string.
        unsafe { RegOpenKeyExW(parent, name, 0, KEY_READ, &mut key) }
            .ok()
            .ok()?;
        Some(Self(key))
    }
    fn qword(&self, name: PCWSTR) -> Option<u64> {
        let mut value = 0u64;
        let mut bytes = size_of::<u64>() as u32;
        // SAFETY: read into an aligned scalar with a strict REG_QWORD filter.
        unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                name,
                RRF_RT_REG_QWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut bytes),
            )
        }
        .ok()
        .ok()?;
        (bytes == size_of::<u64>() as u32).then_some(value)
    }

    pub fn active(&self) -> Vec<Record> {
        // SAFETY: system clock uses the same units as ConsentStore FILETIME.
        let stamp = unsafe { GetSystemTimeAsFileTime() };
        let now = (u64::from(stamp.dwHighDateTime) << 32) | u64::from(stamp.dwLowDateTime);
        let mut out = Vec::new();
        self.append(false, now, &mut out);
        out
    }

    fn append(&self, desktop: bool, now: u64, out: &mut Vec<Record>) {
        // Registry key names contain up to 255 UTF-16 code units.
        let mut buf = [0u16; 256];
        for idx in 0..4096 {
            let mut len = buf.len() as u32;
            // SAFETY: the buffer size is in WCHARs, including room for NUL.
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    idx,
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            if status.is_err() {
                break;
            }
            let Some(child) = Self::open(self.0, PCWSTR(buf.as_ptr())) else {
                continue;
            };
            let name = String::from_utf16_lossy(&buf[..len as usize]);
            if !desktop && name.eq_ignore_ascii_case("NonPackaged") {
                child.append(true, now, out);
                continue;
            }
            if let Some(start) = started(
                child.qword(w!("LastUsedTimeStart")),
                child.qword(w!("LastUsedTimeStop")),
                now,
            ) {
                out.push(Record {
                    name: name.to_lowercase(),
                    desktop,
                    start,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_open_interval_is_a_candidate() {
        assert_eq!(started(Some(42), Some(0), 50), Some(42));
        for (start, stop) in [
            (None, Some(0)),
            (Some(0), Some(0)),
            (Some(42), None),
            (Some(42), Some(40)),
            (Some(42), Some(44)),
            (Some(51), Some(0)),
        ] {
            assert_eq!(started(start, stop, 50), None);
        }
    }
}
