//! Where Release Ensemblr, the one channel users get, keeps what
//! Concierge looks for: its control file, beside its daemon's socket, its
//! data directory, which is there once Ensemblr has run on this computer,
//! and its root, which no Concierge Task writes. Pure: each daemon passes the variables it has. Ensemblr's
//! daemon tests that its own places for the Release channel are these, so
//! the two can't drift.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::file::FILE_NAME;

/// Release's directory under `XDG_RUNTIME_DIR` on Linux.
pub const XDG_DIR: &str = "ensemblr";

/// Release's directory under `XDG_DATA_HOME` on Linux.
const XDG_DATA_DIR: &str = "dev.ensemblr.app";

/// Release's directory under `~/Library/Application Support` on macOS: its
/// data, its config and its socket.
pub const MAC_SUPPORT_DIR: &str = "Ensemblr";

/// Release's root under the home directory, on both platforms.
pub const ROOT_DIR: &str = "Ensemblr";

/// The platform whose places apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// XDG directories.
    Linux,
    /// `~/Library/Application Support`.
    Macos,
}

impl Os {
    /// The platform this was built for.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Linux
        }
    }
}

/// Release's control file: `$XDG_RUNTIME_DIR/ensemblr/control.json` on
/// Linux, `~/Library/Application Support/Ensemblr/control.json` on macOS.
/// `None` on Linux without an absolute `XDG_RUNTIME_DIR`, where Ensemblr
/// has no socket either.
#[must_use]
pub fn control_file(os: Os, home: &Path, xdg_runtime_dir: Option<&OsStr>) -> Option<PathBuf> {
    match os {
        Os::Linux => xdg(xdg_runtime_dir).map(|dir| dir.join(XDG_DIR).join(FILE_NAME)),
        Os::Macos => Some(application_support(home).join(FILE_NAME)),
    }
}

/// Release's data directory: `$XDG_DATA_HOME/dev.ensemblr.app`, or
/// `~/.local/share/dev.ensemblr.app`, on Linux, and
/// `~/Library/Application Support/Ensemblr` on macOS.
#[must_use]
pub fn data_dir(os: Os, home: &Path, xdg_data_home: Option<&OsStr>) -> PathBuf {
    match os {
        Os::Linux => xdg(xdg_data_home)
            .unwrap_or_else(|| home.join(".local/share"))
            .join(XDG_DATA_DIR),
        Os::Macos => application_support(home),
    }
}

/// Release's root unless the user moved it: `~/Ensemblr`, which holds its
/// Projects' clones and Workspaces. A running Ensemblr names its own in its
/// control file.
#[must_use]
pub fn root(home: &Path) -> PathBuf {
    home.join(ROOT_DIR)
}

fn application_support(home: &Path) -> PathBuf {
    home.join("Library/Application Support")
        .join(MAC_SUPPORT_DIR)
}

/// An `XDG_*` variable, when it holds an absolute path; anything else is
/// ignored, as the XDG specification says.
fn xdg(value: Option<&OsStr>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    use super::{Os, control_file, data_dir, root};

    const HOME: &str = "/home/ada";

    /// Checks the distinct runtime and data paths used on Linux.
    #[test]
    fn on_linux_the_control_file_is_in_the_runtime_directory_and_the_data_in_xdg_data() {
        let home = Path::new(HOME);
        let runtime = Some(OsStr::new("/run/user/1000"));
        assert_eq!(
            control_file(Os::Linux, home, runtime),
            Some(PathBuf::from("/run/user/1000/ensemblr/control.json"))
        );
        assert_eq!(control_file(Os::Linux, home, None), None);
        assert_eq!(
            control_file(Os::Linux, home, Some(OsStr::new("run/user/1000"))),
            None
        );
        assert_eq!(
            data_dir(Os::Linux, home, None),
            PathBuf::from("/home/ada/.local/share/dev.ensemblr.app")
        );
        assert_eq!(
            data_dir(Os::Linux, home, Some(OsStr::new("/data"))),
            PathBuf::from("/data/dev.ensemblr.app")
        );
        assert_eq!(
            data_dir(Os::Linux, home, Some(OsStr::new("data"))),
            PathBuf::from("/home/ada/.local/share/dev.ensemblr.app")
        );
    }

    #[test]
    fn the_root_is_ensemblr_in_the_home_directory() {
        assert_eq!(root(Path::new(HOME)), PathBuf::from("/home/ada/Ensemblr"));
    }

    #[test]
    fn on_macos_both_are_in_application_support() {
        let home = Path::new("/Users/ada");
        let runtime = Some(OsStr::new("/run/user/1000"));
        let support = PathBuf::from("/Users/ada/Library/Application Support/Ensemblr");
        assert_eq!(
            control_file(Os::Macos, home, runtime),
            Some(support.join("control.json"))
        );
        assert_eq!(
            control_file(Os::Macos, home, None),
            Some(support.join("control.json"))
        );
        assert_eq!(
            data_dir(Os::Macos, home, Some(OsStr::new("/data"))),
            support
        );
    }
}
