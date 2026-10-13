//! The boot from `kern.bootsessionuuid`, the UUID of the boot session,
//! which needs no `unsafe` through `sysctl`. `kern.boottime` would do worse:
//! the system moves it when the clock is set.

use std::process::{Command, Stdio};

/// `sysctl` by its path, so the one on the dev shell's `PATH` can't stand in.
const SYSCTL: &str = "/usr/sbin/sysctl";

/// The boot session's UUID.
pub(super) fn read() -> Option<String> {
    let output = Command::new(SYSCTL)
        .args(["-n", "kern.bootsessionuuid"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse(&String::from_utf8_lossy(&output.stdout))
}

/// What `sysctl` printed, trimmed, or `None` for nothing.
fn parse(printed: &str) -> Option<String> {
    let id = printed.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_what_sysctl_printed_without_its_newline() {
        assert_eq!(
            parse("5F0D1C1E-0000-4000-8000-123456789ABC\n").as_deref(),
            Some("5F0D1C1E-0000-4000-8000-123456789ABC")
        );
    }

    #[test]
    fn nothing_printed_is_no_id() {
        assert_eq!(parse("\n"), None);
    }
}
