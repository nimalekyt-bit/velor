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

    #[must_use]
    pub fn format_date_full(&self, is_ru: bool) -> String {
        if is_ru {
            format!(
                "{} {} {}",
                self.day,
                month_name_gen(u32::from(self.month)),
                self.year
            )
        } else {
            format!(
                "{} {}, {}",
                month_name(u32::from(self.month), false),
                self.day,
                self.year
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

#[must_use]
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

#[must_use]
pub fn monday_weekday(mut y: i32, m: u32, d: u32) -> u32 {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if m < 3 {
        y -= 1;
    }
    let sun0 =
        (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + d as i32).rem_euclid(7) as u32;
    (sun0 + 6) % 7
}

#[must_use]
pub fn month_name(m: u32, is_ru: bool) -> &'static str {
    const RU: [&str; 13] = [
        "",
        "Январь",
        "Февраль",
        "Март",
        "Апрель",
        "Май",
        "Июнь",
        "Июль",
        "Август",
        "Сентябрь",
        "Октябрь",
        "Ноябрь",
        "Декабрь",
    ];
    const EN: [&str; 13] = [
        "",
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let arr = if is_ru { RU } else { EN };
    arr.get(m as usize).copied().unwrap_or("")
}

#[must_use]
pub fn month_name_gen(m: u32) -> &'static str {
    const RU: [&str; 13] = [
        "",
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    RU.get(m as usize).copied().unwrap_or("")
}
