use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSnapshot {
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub formatted_hm: String,
}

#[must_use]
pub fn read_local_clock() -> ClockSnapshot {
    // SAFETY: GetLocalTime writes into an owned SYSTEMTIME struct.
    let st = unsafe { GetLocalTime() };
    ClockSnapshot {
        hour: st.wHour,
        minute: st.wMinute,
        second: st.wSecond,
        formatted_hm: format!("{:02}:{:02}", st.wHour, st.wMinute),
    }
}
