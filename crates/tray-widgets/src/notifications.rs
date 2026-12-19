#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBadgeCount {
    pub app_id: String,
    pub count: u32,
}

#[must_use]
pub fn extract_unread_from_title(title: &str) -> u32 {
    parse_bracketed_count(title, '(', ')')
        .or_else(|| parse_bracketed_count(title, '[', ']'))
        .unwrap_or(0)
}

#[must_use]
pub fn compute_app_badge_count(title: &str, is_flashing: bool) -> u32 {
    extract_unread_from_title(title).max(u32::from(is_flashing))
}

fn parse_bracketed_count(title: &str, open: char, close: char) -> Option<u32> {
    let mut start = 0_usize;
    while let Some(rel) = title[start..].find(open) {
        let abs_open = start + rel + open.len_utf8();
        let Some(rel_close) = title[abs_open..].find(close) else {
            break;
        };
        let inside = title[abs_open..abs_open + rel_close].trim();
        let digits = inside.strip_suffix('+').unwrap_or(inside);
        if (1..=3).contains(&digits.len())
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = digits.parse::<u32>()
            && (1..=999).contains(&n)
        {
            return Some(n);
        }
        start = abs_open + rel_close + close.len_utf8();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_unread_counts_and_ignores_years() {
        assert_eq!(extract_unread_from_title("(3) Telegram"), 3);
        assert_eq!(extract_unread_from_title("Discord (12)"), 12);
        assert_eq!(extract_unread_from_title("[5] Slack"), 5);
        assert_eq!(extract_unread_from_title("• (99+) Inbox"), 99);
        assert_eq!(extract_unread_from_title("Report (2026)"), 0);
        assert_eq!(compute_app_badge_count("Notepad", true), 1);
        assert_eq!(compute_app_badge_count("(7) Mail", true), 7);
    }
}
