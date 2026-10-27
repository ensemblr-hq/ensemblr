//! The start time from `ps -o lstart=`, which needs no `unsafe`: a reading
//! like `Tue Oct 13 12:51:23 2026`, to the second.

use std::process::{Command, Stdio};

/// `ps` by its path, so the one on the dev shell's `PATH` can't stand in.
const PS: &str = "/bin/ps";

/// The start time of `pid`, as `ps` prints it.
///
/// The locale and the time zone are pinned, so two readings of one process
/// can't differ because the user's changed between them. It costs a
/// process, which a `claude` that takes seconds to start can afford.
pub(super) fn read(pid: u32) -> Option<String> {
    let output = Command::new(PS)
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse(&String::from_utf8_lossy(&output.stdout))
}

/// What `ps` printed, trimmed, or `None` for nothing.
fn parse(printed: &str) -> Option<String> {
    let started = printed.trim();
    (!started.is_empty()).then(|| started.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reading_is_what_ps_printed_without_the_padding() {
        assert_eq!(
            parse("Tue Oct 13 12:51:23 2026\n").as_deref(),
            Some("Tue Oct 13 12:51:23 2026")
        );
    }

    #[test]
    fn nothing_printed_is_no_start_time() {
        assert_eq!(parse(" \n"), None);
    }
}
