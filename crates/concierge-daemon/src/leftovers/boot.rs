//! Which boot of the machine this is: what tells a record the last boot
//! left from one this boot wrote. Pids start over with every boot, and on
//! macOS the records outlive one.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux::read;
#[cfg(target_os = "macos")]
use macos::read;

/// A token that is the same all through one boot and differs between boots,
/// or `None` if the system won't say. Only compared with another reading of
/// the same platform, never interpreted.
pub(super) fn id() -> Option<String> {
    read()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boot_has_one_identity_all_the_way_through() {
        let first = id().unwrap();

        assert_ne!(first, "");
        assert_eq!(Some(first), id());
    }
}
