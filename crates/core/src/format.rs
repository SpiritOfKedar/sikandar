//! Compact human-readable formatting shared by the CLI and the tray app.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current time in Unix seconds (0 if the clock is before the epoch).
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Formats a duration as `45s`, `12m`, `3h12m` or `2d4h`.
pub fn uptime(secs: u64) -> String {
    const MIN: u64 = 60;
    const HOUR: u64 = 60 * MIN;
    const DAY: u64 = 24 * HOUR;
    match secs {
        s if s < MIN => format!("{s}s"),
        s if s < HOUR => format!("{}m", s / MIN),
        s if s < DAY => match (s % HOUR) / MIN {
            0 => format!("{}h", s / HOUR),
            m => format!("{}h{m}m", s / HOUR),
        },
        s => match (s % DAY) / HOUR {
            0 => format!("{}d", s / DAY),
            h => format!("{}d{h}h", s / DAY),
        },
    }
}

/// Formats a byte count as `512 B`, `84.2 MB`, `1.3 GB`.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// Shortens `text` to at most `max` characters by replacing its middle with `…`.
pub fn truncate_middle(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max || max < 3 {
        return text.to_owned();
    }
    let keep = max - 1;
    let head = keep / 2;
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_buckets() {
        assert_eq!(uptime(0), "0s");
        assert_eq!(uptime(59), "59s");
        assert_eq!(uptime(12 * 60 + 5), "12m");
        assert_eq!(uptime(3 * 3600), "3h");
        assert_eq!(uptime(3 * 3600 + 12 * 60), "3h12m");
        assert_eq!(uptime(2 * 86400 + 4 * 3600), "2d4h");
    }

    #[test]
    fn byte_units() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(84 * 1024 * 1024), "84.0 MB");
    }

    #[test]
    fn middle_truncation() {
        assert_eq!(truncate_middle("short", 10), "short");
        assert_eq!(
            truncate_middle(r"C:\Users\me\src\roomies\web", 12),
            r"C:\Us…es\web"
        );
        assert_eq!(
            truncate_middle(r"C:\Users\me\src\roomies\web", 12)
                .chars()
                .count(),
            12
        );
    }
}
