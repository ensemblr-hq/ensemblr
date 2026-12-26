//! A number of bytes the way a file manager says it, so both CLIs and
//! Concierge's UI print the same sizes (ADR 0051).

/// `bytes` the way a file manager says it: "512 bytes", "2.1 KB", "240 KB",
/// in powers of 1000. Returns the words.
#[must_use]
pub fn readable_size(bytes: u64) -> String {
    const UNITS: [(u128, &str); 4] = [
        (1_000, "KB"),
        (1_000_000, "MB"),
        (1_000_000_000, "GB"),
        (1_000_000_000_000, "TB"),
    ];
    if bytes < 1_000 {
        return format!("{bytes} bytes");
    }
    let bytes = u128::from(bytes);
    UNITS
        .iter()
        .enumerate()
        .find_map(|(n, &(scale, unit))| {
            // Rounded half up, to tenths under ten and to wholes above.
            let tenths = (bytes * 10 + scale / 2) / scale;
            let whole = (bytes + scale / 2) / scale;
            if tenths < 100 {
                Some(format!("{}.{} {unit}", tenths / 10, tenths % 10))
            } else if whole < 1_000 || n + 1 == UNITS.len() {
                Some(format!("{whole} {unit}"))
            } else {
                None
            }
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::readable_size;

    #[test]
    fn sizes_read_like_a_file_managers() {
        assert_eq!(readable_size(512), "512 bytes");
        assert_eq!(readable_size(2_140), "2.1 KB");
        assert_eq!(readable_size(240_400), "240 KB");
        assert_eq!(readable_size(9_960), "10 KB");
        assert_eq!(readable_size(999_999), "1.0 MB");
        assert_eq!(readable_size(1_400_000), "1.4 MB");
        assert_eq!(readable_size(3_200_000_000), "3.2 GB");
        assert_eq!(readable_size(u64::MAX), "18446744 TB");
    }
}
