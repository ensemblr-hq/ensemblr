//! Sizes and durations as a person reads them.

const BYTE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// A size in decimal units, one decimal above a kilobyte: `0 B`, `512 B`,
/// `1.4 MB`, `2.3 GB`.
#[must_use]
pub fn human_bytes(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let bytes = u128::from(bytes);
    let mut unit = 1;
    let mut size = 1000_u128;
    while unit < BYTE_UNITS.len() - 1 && bytes >= size * 1000 {
        unit += 1;
        size *= 1000;
    }
    let mut tenths = (bytes * 10 + size / 2) / size;
    if tenths >= 10_000 && unit < BYTE_UNITS.len() - 1 {
        // 999.96 KB rounds up to a whole megabyte, not to `1000.0 KB`.
        unit += 1;
        size *= 1000;
        tenths = (bytes * 10 + size / 2) / size;
    }
    let name = BYTE_UNITS.get(unit).copied().unwrap_or("TB");
    format!("{}.{} {name}", tenths / 10, tenths % 10)
}

/// A length of time to its two largest units, left to right: `45 s`,
/// `2 min`, `2 h 5 min`, `3 d 4 h`. Under a second reads as `0 s`.
#[must_use]
pub fn human_duration(ms: u64) -> String {
    let seconds = ms / 1000;
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{minutes} min"),
        3600..86_400 => join_parts(hours, "h", minutes % 60, "min"),
        _ => join_parts(days, "d", hours % 24, "h"),
    }
}

/// `major` and `minor` with their units, the minor left out when it is zero.
fn join_parts(major: u64, major_unit: &str, minor: u64, minor_unit: &str) -> String {
    if minor == 0 {
        format!("{major} {major_unit}")
    } else {
        format!("{major} {major_unit} {minor} {minor_unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::{human_bytes, human_duration};

    #[test]
    fn small_sizes_are_whole_bytes() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(999), "999 B");
    }

    #[test]
    fn larger_sizes_use_decimal_units_with_one_decimal() {
        assert_eq!(human_bytes(1000), "1.0 KB");
        assert_eq!(human_bytes(1_400_000), "1.4 MB");
        assert_eq!(human_bytes(2_300_000_000), "2.3 GB");
        assert_eq!(human_bytes(12_345_678), "12.3 MB");
    }

    #[test]
    fn a_size_that_rounds_up_to_the_next_unit_moves_to_it() {
        assert_eq!(human_bytes(999_950), "1.0 MB");
        assert_eq!(human_bytes(999_949), "999.9 KB");
    }

    #[test]
    fn the_largest_unit_is_terabytes() {
        assert_eq!(human_bytes(1_500_000_000_000), "1.5 TB");
        assert_eq!(human_bytes(u64::MAX), "18446744.1 TB");
    }

    #[test]
    fn durations_read_in_their_two_largest_units() {
        assert_eq!(human_duration(0), "0 s");
        assert_eq!(human_duration(999), "0 s");
        assert_eq!(human_duration(45_000), "45 s");
        assert_eq!(human_duration(120_000), "2 min");
        assert_eq!(human_duration(125_000), "2 min");
        assert_eq!(human_duration(7_500_000), "2 h 5 min");
        assert_eq!(human_duration(7_200_000), "2 h");
        assert_eq!(human_duration(273_600_000), "3 d 4 h");
        assert_eq!(human_duration(259_200_000), "3 d");
    }
}
