//! The marker file: present from the swap until the new daemon has started.
//! The watchdog rolls the swap back if it is still there at the deadline.

use std::fs;
use std::io;
use std::path::Path;

/// Creates the marker, naming the version being installed inside it.
///
/// # Errors
///
/// The file system's error when the file can't be written.
pub fn arm(marker: &Path, version: &str) -> io::Result<()> {
    fs::write(marker, version)
}

/// Removes the marker, which the new daemon does once it answers. A marker
/// that is already gone is not an error.
///
/// # Errors
///
/// The file system's error when removal fails for any reason but the file
/// not being there.
pub fn confirm(marker: &Path) -> io::Result<()> {
    match fs::remove_file(marker) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Whether the marker is still there.
#[must_use]
pub fn is_armed(marker: &Path) -> bool {
    marker.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_armed_until_confirmed() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let marker = folder.path().join("pending");
        assert!(!is_armed(&marker));
        arm(&marker, "0.3.1").expect("armed");
        assert!(is_armed(&marker));
        confirm(&marker).expect("confirmed");
        assert!(!is_armed(&marker));
        confirm(&marker).expect("confirming twice is fine");
    }
}
