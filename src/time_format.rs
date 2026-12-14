//! Formats times the way the user's Windows settings say (like .NET's "T"/"t" formats in the
//! C# version): 19:19:33 with Italian settings, 7:19:33 PM with US settings.

use chrono::Timelike;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{GetTimeFormatEx, TIME_FORMAT_FLAGS, TIME_NOSECONDS};
use windows::core::PCWSTR;

/// With seconds, e.g. "19:19:33" (lock screen)
pub fn long_time(time: chrono::DateTime<chrono::Local>) -> String {
    format(time, TIME_FORMAT_FLAGS(0), "%H:%M:%S")
}

/// Without seconds, e.g. "19:19" (main window preview)
pub fn short_time(time: chrono::DateTime<chrono::Local>) -> String {
    format(time, TIME_NOSECONDS, "%H:%M")
}

/// The current time as a Unix time in milliseconds, the format shared with paired devices.
/// It's the time the paired devices agree on, which may be a few seconds off this PC's clock
/// (see sync/clock.rs).
pub fn now_ms() -> u64 {
    crate::sync::now_ms()
}

/// A day starts at 5:00, so working past midnight still belongs to the evening before
pub const DAY_STARTS_AT_HOUR: i64 = 5;

/// When the day that `now` belongs to began (5:00), as a Unix time in milliseconds
pub fn day_start_ms(now: chrono::DateTime<chrono::Local>) -> u64 {
    use chrono::TimeZone;
    let day = (now.naive_local() - chrono::Duration::hours(DAY_STARTS_AT_HOUR)).date();
    let start = day.and_hms_opt(DAY_STARTS_AT_HOUR as u32, 0, 0).unwrap_or_default();
    // Daylight saving time never changes the clock at 5:00, but just in case: the earlier one
    chrono::Local.from_local_datetime(&start).earliest().map_or(0, |t| t.timestamp_millis().max(0) as u64)
}

/// Time left on a timer, e.g. "24:59" or "1:05:00". Rounded up, so it only shows 00:00 when the
/// time is actually up.
pub fn countdown(remaining: std::time::Duration) -> String {
    let secs = remaining.as_secs_f64().ceil() as u64;
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

fn format(time: chrono::DateTime<chrono::Local>, flags: TIME_FORMAT_FLAGS, fallback: &str) -> String {
    // Only the time fields matter: GetTimeFormatEx ignores the date
    let system_time = SYSTEMTIME {
        wHour: time.hour() as u16,
        wMinute: time.minute() as u16,
        wSecond: time.second() as u16,
        ..Default::default()
    };
    let mut buffer = [0u16; 64];
    // Null locale and format = the current user's locale and its default time format
    let len = unsafe { GetTimeFormatEx(PCWSTR::null(), flags, Some(&system_time), PCWSTR::null(), Some(&mut buffer)) };
    if len > 1 {
        // `len` counts the terminating zero
        String::from_utf16_lossy(&buffer[..len as usize - 1])
    } else {
        time.format(fallback).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample() -> chrono::DateTime<chrono::Local> {
        chrono::Local.with_ymd_and_hms(2026, 10, 11, 19, 19, 33).unwrap()
    }

    #[test]
    fn long_time_has_seconds() {
        let text = long_time(sample());
        println!("long: {text}");
        // 24-hour ("19:19:33") or 12-hour ("7:19:33 PM") depending on the PC's settings
        assert!(text.contains("19:33"), "unexpected format: {text}");
    }

    #[test]
    fn countdown_rounds_up() {
        use std::time::Duration;
        assert_eq!(countdown(Duration::from_millis(1500)), "00:02");
        assert_eq!(countdown(Duration::from_secs(25 * 60)), "25:00");
        assert_eq!(countdown(Duration::from_secs(3900)), "1:05:00");
    }

    #[test]
    fn short_time_has_no_seconds() {
        let text = short_time(sample());
        println!("short: {text}");
        assert!(text.contains("19") && !text.contains("33"), "unexpected format: {text}");
    }

    #[test]
    fn the_day_starts_at_five() {
        use chrono::TimeZone;
        let at = |d, h| chrono::Local.with_ymd_and_hms(2026, 12, d, h, 0, 0).unwrap();
        let five = at(14, 5).timestamp_millis() as u64;
        assert_eq!(day_start_ms(at(14, 5)), five);
        assert_eq!(day_start_ms(at(14, 23)), five);
        // In the night it's still the day before
        assert_eq!(day_start_ms(at(15, 4)), five);
        assert_eq!(day_start_ms(at(14, 4)), at(13, 5).timestamp_millis() as u64);
    }
}
