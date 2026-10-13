//! When a process started, as the system says: what tells a process from
//! the one that took its pid after it.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux::read;
#[cfg(target_os = "macos")]
use macos::read;

/// When the process `pid` started, in whatever spelling the platform gives,
/// or `None` if there is no such process or the system won't say. Only
/// compared with another reading of the same platform, never interpreted.
pub(super) fn of(pid: u32) -> Option<String> {
    read(pid)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn a_running_process_has_the_same_start_time_every_time() {
        let first = of(std::process::id()).unwrap();
        let second = of(std::process::id()).unwrap();

        assert_ne!(first, "");
        assert_eq!(first, second);
    }

    #[test]
    fn a_process_that_is_gone_has_no_start_time() {
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();

        assert_eq!(of(pid), None);
    }
}
