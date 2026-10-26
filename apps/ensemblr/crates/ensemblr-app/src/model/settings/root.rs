//! The root directory's row and its confirmation, from the config
//! snapshot's `RootInfo` and a `RootVerdict` (phase 15, Builder C).

use std::path::{Path, PathBuf};

use ensemblr_core::root::{ManagedDir, RootInfo, RootProblem, RootSource, RootVerdict};

use super::rows::{Badge, Off};

/// The root's row in General → Storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RootRow {
    /// The folder, home written `~`.
    pub(crate) shown: String,
    /// Where it comes from: only the environment's has a badge.
    pub(crate) badge: Option<Badge>,
    /// Why Change… is off.
    pub(crate) off: Option<Off>,
}

/// `path` with `home` written `~`.
pub(crate) fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The root's row: an environment variable locks it.
pub(crate) fn row(root: &RootInfo, home: Option<&Path>, connected: bool) -> RootRow {
    let environment = root.source == RootSource::Environment;
    RootRow {
        shown: tilde(&root.path, home),
        badge: environment.then_some(Badge::Environment),
        off: if environment {
            Some(Off::Locked)
        } else if connected {
            None
        } else {
            Some(Off::Disconnected)
        },
    }
}

/// The root's confirmation: the folder picked and what the daemon said of
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Confirm {
    /// The folder picked.
    pub(crate) path: PathBuf,
    /// The folder, home written `~`, for the title.
    pub(crate) shown: String,
    /// The daemon's verdict.
    pub(crate) verdict: RootVerdict,
}

impl Confirm {
    /// `path`, as `verdict` judges it.
    pub(crate) fn of(path: PathBuf, verdict: RootVerdict, home: Option<&Path>) -> Self {
        Self {
            shown: tilde(&path, home),
            path,
            verdict,
        }
    }

    /// The folder can be used: Use this root is on.
    pub(crate) const fn usable(&self) -> bool {
        !matches!(self.verdict, RootVerdict::Refused { .. })
    }

    /// Why it can't, if it can't.
    pub(crate) const fn problem(&self) -> Option<RootProblem> {
        match self.verdict {
            RootVerdict::Refused { problem } => Some(problem),
            RootVerdict::Usable | RootVerdict::Shared { .. } => None,
        }
    }

    /// The managed folders that already hold something, for the warning.
    pub(crate) fn shared(&self) -> &[ManagedDir] {
        match &self.verdict {
            RootVerdict::Shared { dirs } => dirs,
            RootVerdict::Usable | RootVerdict::Refused { .. } => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_core::root::{ManagedDir, RootInfo, RootProblem, RootSource, RootVerdict};

    use super::{Confirm, row, tilde};
    use crate::model::settings::rows::{Badge, Off};

    #[test]
    fn home_is_written_as_a_tilde() {
        let home = Path::new("/home/me");
        assert_eq!(
            tilde(Path::new("/home/me/Ensemblr-next"), Some(home)),
            "~/Ensemblr-next"
        );
        assert_eq!(tilde(Path::new("/home/me"), Some(home)), "~");
        assert_eq!(tilde(Path::new("/srv/work"), Some(home)), "/srv/work");
    }

    #[test]
    fn a_root_from_the_environment_is_locked_and_says_so() {
        let root = RootInfo {
            path: PathBuf::from("/tmp/next"),
            source: RootSource::Environment,
        };
        let row = row(&root, None, true);
        assert_eq!(row.badge, Some(Badge::Environment));
        assert_eq!(row.off, Some(Off::Locked));
    }

    #[test]
    fn a_refused_folder_turns_use_this_root_off() {
        let refused = Confirm::of(
            PathBuf::from("/home/me/Work"),
            RootVerdict::Refused {
                problem: RootProblem::UnmanagedContent { entries: 3 },
            },
            Some(Path::new("/home/me")),
        );
        assert!(!refused.usable());
        assert_eq!(refused.shown, "~/Work");
        assert_eq!(
            refused.problem(),
            Some(RootProblem::UnmanagedContent { entries: 3 })
        );
        let shared = Confirm::of(
            PathBuf::from("/srv/root"),
            RootVerdict::Shared {
                dirs: vec![ManagedDir::Repos],
            },
            None,
        );
        assert!(shared.usable());
        assert_eq!(shared.shared(), [ManagedDir::Repos]);
    }
}
