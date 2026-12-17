#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

impl WindowsVersion {
    #[must_use]
    pub const fn is_win11(&self) -> bool {
        self.build >= 22000
    }

    #[must_use]
    pub const fn is_win11_24h2_or_newer(&self) -> bool {
        self.build >= 26100
    }

    #[must_use]
    pub const fn supports_wda_exclude_from_capture(&self) -> bool {
        self.build >= 19041
    }
}

#[must_use]
pub fn detect_windows_version() -> WindowsVersion {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
    use windows::core::{PCSTR, w};

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;

    // SAFETY: Querying ntdll!RtlGetVersion with a zeroed OSVERSIONINFOW struct.
    unsafe {
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        if let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll"))
            && let Some(proc_addr) = GetProcAddress(ntdll, PCSTR(c"RtlGetVersion".as_ptr().cast()))
        {
            let rtl_get_version: RtlGetVersionFn = std::mem::transmute(proc_addr);
            if rtl_get_version(&mut info) == 0 {
                return WindowsVersion {
                    major: info.dwMajorVersion,
                    minor: info.dwMinorVersion,
                    build: info.dwBuildNumber,
                };
            }
        }
    }

    WindowsVersion {
        major: 10,
        minor: 0,
        build: 22621,
    }
}
