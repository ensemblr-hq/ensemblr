//! Why the daemon isn't there, as far as the app can tell: folded from the
//! client's error, so the no-daemon screen can say why and what to do.

use std::path::PathBuf;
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
}

impl DaemonDown {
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
            ClientError::Spawn { .. } | ClientError::Launchd { .. } => Self::Stopped { log: None },
            _ => Self::NotAnswering,
        }
    }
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

    use super::{DaemonDown, RETRY, RETRY_MAX, next_wait};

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
