//! The boot from `/proc/sys/kernel/random/boot_id`: a UUID made at boot.

use std::fs;

/// The kernel's boot id.
pub(super) fn read() -> Option<String> {
    parse(&fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?)
}

/// What the file held, trimmed, or `None` for nothing.
fn parse(contents: &str) -> Option<String> {
    let id = contents.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_the_line_without_its_newline() {
        assert_eq!(
            parse("5f0d1c1e-0000-4000-8000-123456789abc\n").as_deref(),
            Some("5f0d1c1e-0000-4000-8000-123456789abc")
        );
    }

    #[test]
    fn an_empty_file_is_no_id() {
        assert_eq!(parse("\n"), None);
    }
}
