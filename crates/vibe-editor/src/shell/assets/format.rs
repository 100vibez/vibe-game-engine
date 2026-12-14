//! Words for the counts, sizes and times that the Assets pane shows.

use std::time::{Duration, SystemTime};

/// How many items, as "1 item" or "12 items".
pub(super) fn items(count: usize) -> String {
    if count == 1 {
        "1 item".to_string()
    } else {
        format!("{count} items")
    }
}

/// The length of a file in units of 1000, as a file manager shows it: "880 B", "12.4 KB",
/// "3.1 MB".
pub(super) fn bytes(length: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if length < 1000 {
        return format!("{length} B");
    }
    let mut value = length as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// When a file was changed, as words relative to `now`: "Just now", "5 min ago", "3 h ago",
/// "2 days ago", and for older files the date, as "2026-11-02" (in UTC).
pub(super) fn changed(modified: Option<SystemTime>, now: SystemTime) -> String {
    let Some(modified) = modified else {
        return "—".to_string();
    };
    let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
    let minutes = age.as_secs() / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    match (minutes, hours, days) {
        (0, _, _) => "Just now".to_string(),
        (m, 0, _) => format!("{m} min ago"),
        (_, h, 0) => format!("{h} h ago"),
        (_, _, 1) => "Yesterday".to_string(),
        (_, _, d) if d < 7 => format!("{d} days ago"),
        _ => date(modified),
    }
}

/// The date of `time` in UTC, as "2026-11-02".
fn date(time: SystemTime) -> String {
    let seconds = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The year, month and day of `days` since 1970-01-01, in the proleptic Gregorian calendar
/// (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms", 2013).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_132_sizes_are_in_units_of_1000() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1000), "1.0 KB");
        assert_eq!(bytes(12_400), "12.4 KB");
        assert_eq!(bytes(345_000), "345 KB");
        assert_eq!(bytes(3_100_000), "3.1 MB");
    }

    #[test]
    fn req_editor_132_times_are_relative_then_dates() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_000);
        let ago = |secs| Some(now - Duration::from_secs(secs));
        assert_eq!(changed(ago(30), now), "Just now");
        assert_eq!(changed(ago(5 * 60), now), "5 min ago");
        assert_eq!(changed(ago(3 * 3600), now), "3 h ago");
        assert_eq!(changed(ago(30 * 3600), now), "Yesterday");
        assert_eq!(changed(ago(3 * 86_400), now), "3 days ago");
        assert_eq!(changed(None, now), "—");
        // 1 765 000 000 s after the epoch is 2025-12-06; thirty days before, 2025-11-06.
        assert_eq!(changed(ago(30 * 86_400), now), "2025-11-06");
    }

    #[test]
    fn req_editor_132_counts_of_items() {
        assert_eq!(items(1), "1 item");
        assert_eq!(items(0), "0 items");
        assert_eq!(items(66), "66 items");
    }
}
