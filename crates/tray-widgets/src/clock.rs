use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSnapshot {
    pub year: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub day: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub formatted_hm: String,
}

impl ClockSnapshot {
    #[must_use]
    pub fn format_macos_bar(&self, is_ru: bool) -> String {
        if is_ru {
            let days = ["Вс", "Пн", "Вт", "Ср", "Чт", "Пт", "Сб"];
            let months = [
                "", "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя",
                "дек",
            ];
            let dow = days.get(self.day_of_week as usize).copied().unwrap_or("");
            let mon = months.get(self.month as usize).copied().unwrap_or("");
            format!(
                "{dow}, {} {mon}  {:02}:{:02}",
                self.day, self.hour, self.minute
            )
        } else {
            let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            let months = [
                "", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                "Dec",
            ];
            let dow = days.get(self.day_of_week as usize).copied().unwrap_or("");
            let mon = months.get(self.month as usize).copied().unwrap_or("");
            format!(
                "{dow}, {mon} {}  {:02}:{:02}",
                self.day, self.hour, self.minute
            )
        }
    }
}

#[must_use]
pub fn read_local_clock() -> ClockSnapshot {
    // SAFETY: GetLocalTime writes into an owned SYSTEMTIME struct.
    let st = unsafe { GetLocalTime() };
    ClockSnapshot {
        year: st.wYear,
        hour: st.wHour,
        minute: st.wMinute,
        second: st.wSecond,
        day: st.wDay,
        month: st.wMonth,
        day_of_week: st.wDayOfWeek,
        formatted_hm: format!("{:02}:{:02}", st.wHour, st.wMinute),
    }
}
