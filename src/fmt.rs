//! Numbers the way people say them.

use crate::snapshot::{GB, KB, MB};

/// Memory: 1 GB is 1024 MB, like Activity Monitor and Task Manager.
pub fn mem(bytes: u64) -> String {
    match bytes {
        b if b >= 100 * GB => format!("{} GB", b / GB),
        b if b as f64 >= 999.5 * MB as f64 => format!("{:.1} GB", b as f64 / GB as f64),
        b if b >= MB => format!("{:.0} MB", b as f64 / MB as f64),
        b => format!("{} KB", b / KB),
    }
}

/// Disk space: 1 GB is 1000 MB, like the label on the drive.
pub fn disk(bytes: u64) -> String {
    match bytes as f64 {
        b if b >= 1e12 => format!("{:.1} TB", b / 1e12),
        b if b >= 1e10 => format!("{:.0} GB", b / 1e9),
        b if b >= 1e9 => format!("{:.1} GB", b / 1e9),
        b => format!("{:.0} MB", b / 1e6),
    }
}

pub fn rate(per_s: f64) -> String {
    match per_s / 1e6 {
        m if m >= 1000.0 => format!("{:.1} GB/s", m / 1000.0),
        m if m >= 10.0 => format!("{m:.0} MB/s"),
        m if m >= 0.1 => format!("{m:.1} MB/s"),
        _ => format!("{:.0} KB/s", per_s / 1e3),
    }
}

/// 100 percent of one core is "1 core".
pub fn cores(percent: f32) -> String {
    let n = percent / 100.0;
    if n < 0.95 {
        return format!("{percent:.0}% of a core");
    }
    let text = format!("{n:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    if text == "1" { "1 core".into() } else { format!("{text} cores") }
}

pub fn duration(secs: u64) -> String {
    let unit = |n: u64, name: &str| format!("{n} {name}{}", if n == 1 { "" } else { "s" });
    match secs {
        s if s >= 2 * 86_400 => unit(s / 86_400, "day"),
        s if s >= 2 * 3600 => unit(s / 3600, "hour"),
        s if s >= 60 => unit(s / 60, "minute"),
        s => unit(s, "second"),
    }
}

/// "a, b and c"
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Upper-cases the first letter, for app names like "a code build" at the start of a sentence.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_naturally() {
        assert_eq!(mem(6 * GB + 200 * MB), "6.2 GB");
        assert_eq!(mem(1023 * MB), "1.0 GB");
        assert_eq!(mem(512 * MB), "512 MB");
        assert_eq!(disk(28_400_000_000), "28 GB");
        assert_eq!(rate(42_300_000.0), "42 MB/s");
        assert_eq!(cores(100.0), "1 core");
        assert_eq!(cores(210.0), "2.1 cores");
        assert_eq!(cores(40.0), "40% of a core");
        assert_eq!(duration(86_400 * 12), "12 days");
        assert_eq!(duration(90), "1 minute");
        assert_eq!(list(&["a".into(), "b".into(), "c".into()]), "a, b and c");
        assert_eq!(capital("a code build"), "A code build");
    }
}
