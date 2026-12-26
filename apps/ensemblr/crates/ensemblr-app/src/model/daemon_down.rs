//! Why the daemon isn't there, as far as the app can tell: folded from the
//! client's error, so the no-daemon screen can say why and what to do.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::{ClientError, StartRefusal};

/// The first wait before trying again, and after the reason changes.
pub(crate) const RETRY: Duration = Duration::from_secs(2);

/// The longest wait while the same reason stands.
pub(crate) const RETRY_MAX: Duration = Duration::from_secs(30);

/// Why the daemon can't be reached.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum DaemonDown {
    /// Nothing answers yet; the app keeps trying.
    #[default]
    NotAnswering,
    /// The daemon it started refused to, and said why.
    Refused {
        /// Why.
        refusal: StartRefusal,
        /// What it is about: another channel's folder, or what sits where
        /// the socket goes.
        place: Option<PathBuf>,
        /// Where the daemon logs.
        log: PathBuf,
    },
    /// The daemon it started stopped, or couldn't be started, without a
    /// reason the app knows.
    Stopped {
        /// Where the daemon logs, when there is one to read.
        log: Option<PathBuf>,
    },
    /// The system's service manager didn't bring it up, or it hasn't answered
    /// since.
    Service {
        /// What the service manager said, with the unit and where it logs.
        reason: String,
    },
}

/// How many of the log's last lines the no-daemon screen shows.
pub(crate) const TAIL_LINES: usize = 4;

/// How much of the log's end is read for them.
const TAIL_BYTES: u64 = 8 * 1024;

impl DaemonDown {
    /// The daemon's log, when the screen points at one.
    pub(crate) fn log(&self) -> Option<&Path> {
        match self {
            Self::NotAnswering | Self::Stopped { log: None } | Self::Service { .. } => None,
            Self::Stopped { log: Some(log) } | Self::Refused { log, .. } => Some(log),
        }
    }

    /// What `error` says about the daemon.
    pub(crate) fn of(error: &ClientError) -> Self {
        match error {
            ClientError::DaemonRefused {
                refusal,
                place,
                log,
            } => Self::Refused {
                refusal: *refusal,
                place: place.clone(),
                log: log.clone(),
            },
            ClientError::DaemonFailed { log, .. } | ClientError::NotReady { log, .. } => {
                Self::Stopped {
                    log: Some(log.clone()),
                }
            }
            ClientError::Service { reason } => Self::Service {
                reason: reason.clone(),
            },
            ClientError::Spawn { .. } | ClientError::AppImageCache { .. } => {
                Self::Stopped { log: None }
            }
            _ => Self::NotAnswering,
        }
    }
}

/// The last [`TAIL_LINES`] lines of the log at `log`, or none when it
/// can't be read: what the daemon said as it stopped.
pub(crate) fn log_tail(log: &Path) -> Vec<String> {
    let read = || -> std::io::Result<String> {
        let mut file = std::fs::File::open(log)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    read().map_or_else(|_| Vec::new(), |text| tail(&text, TAIL_LINES))
}

/// `text`'s last `count` lines that hold something, without the terminal
/// colour codes the daemon's log may carry.
fn tail(text: &str, count: usize) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .rev()
        .map(|line| plain(line).trim_end().to_owned())
        .filter(|line| !line.is_empty())
        .take(count)
        .collect();
    lines.reverse();
    lines
}

/// `line` without ANSI escape sequences (`ESC [ … letter`).
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // Skip to the sequence's final letter.
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// How long to wait before the next try: [`RETRY`] the first time and when
/// the reason changed, else twice the last wait, up to [`RETRY_MAX`].
pub(crate) fn next_wait(last: Option<Duration>, same_reason: bool) -> Duration {
    match last {
        Some(last) if same_reason => (last * 2).min(RETRY_MAX),
        _ => RETRY,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use ensemblr_client::{ClientError, StartRefusal};

    use super::{DaemonDown, RETRY, RETRY_MAX, log_tail, next_wait, tail};

    #[test]
    fn the_logs_last_lines_show_without_colour_codes_or_blank_lines() {
        let text = "one\ntwo\n\n\u{1b}[2m2026-11-07\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m the daemon stopped\n\n";
        assert_eq!(
            tail(text, 2),
            ["two", "2026-11-07 ERROR the daemon stopped"]
        );
        assert_eq!(tail("", 4), Vec::<String>::new());
        assert_eq!(
            log_tail(std::path::Path::new("/nonexistent/daemon.log")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_wait_grows_to_half_a_minute_and_starts_over_when_the_reason_changes() {
        let mut waits = Vec::new();
        let mut last = None;
        for _ in 0..7 {
            let wait = next_wait(last, true);
            waits.push(wait.as_secs());
            last = Some(wait);
        }
        assert_eq!(waits, [2, 4, 8, 16, 30, 30, 30]);
        assert_eq!(next_wait(Some(RETRY_MAX), false), RETRY);
        assert_eq!(next_wait(None, false), Duration::from_secs(2));
    }

    #[test]
    fn a_refusal_keeps_its_reason_and_place() {
        let log = PathBuf::from("/h/ensemblr/data/daemon.log");
        let place = PathBuf::from("/h/ensemblr/root");
        let down = DaemonDown::of(&ClientError::DaemonRefused {
            refusal: StartRefusal::ForbiddenPlace,
            place: Some(place.clone()),
            log: log.clone(),
        });
        assert_eq!(
            down,
            DaemonDown::Refused {
                refusal: StartRefusal::ForbiddenPlace,
                place: Some(place),
                log: log.clone(),
            }
        );
        let stopped = DaemonDown::of(&ClientError::DaemonFailed {
            status: Some(1),
            log: log.clone(),
        });
        assert_eq!(stopped, DaemonDown::Stopped { log: Some(log) });
        let absent = DaemonDown::of(&ClientError::Disconnected);
        assert_eq!(absent, DaemonDown::NotAnswering);
    }
}
