//! The log each process sets up, filtered by a variable of its own, and the
//! log file one names.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use tracing_subscriber::Layer as _;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

/// What the environment variable `variable` asks to be logged, as
/// `tracing` targets; everything from `INFO` up when it is unset or wrong.
#[must_use]
pub fn filter(variable: &str) -> Targets {
    std::env::var(variable)
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO))
}

/// Logs plain lines to stderr, filtered by `variable` as [`filter`] reads
/// it.
pub fn to_stderr(variable: &str) {
    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_writer(io::stderr)
                .with_filter(filter(variable)),
        )
        .init();
}

/// The log file `value` names: an absolute path, or one that starts with
/// `~/`, under `home`. A bare `~` names no file.
#[must_use]
pub fn file_path(value: &OsStr, home: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(value);
    let Ok(rest) = path.strip_prefix("~") else {
        return path.is_absolute().then(|| path.to_path_buf());
    };
    if rest.as_os_str().is_empty() {
        return None;
    }
    let path = home?.join(rest);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::file_path;

    #[test]
    fn the_log_file_is_absolute_or_under_the_home_folder() {
        let home = Some(Path::new("/home/me"));
        let path = |value: &str| file_path(value.as_ref(), home);

        assert_eq!(
            path("~/logs/daemon.log"),
            Some(PathBuf::from("/home/me/logs/daemon.log"))
        );
        assert_eq!(
            path("/var/log/daemon.log"),
            Some(PathBuf::from("/var/log/daemon.log"))
        );
        for refused in ["", "~", "~/", "daemon.log", "~other/daemon.log"] {
            assert_eq!(path(refused), None, "{refused:?}");
        }
        assert_eq!(file_path("~/daemon.log".as_ref(), None), None);
    }
}
