//! The app starting the daemon through its service manager while nothing
//! answers on the socket (ADR 0064), and what it tells the user meanwhile.

use super::status::{Connection, Notice, Remedy, Severity};
use crate::words::{tr, tr_with};

/// Where the app stands in starting a daemon that doesn't answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum ServiceStart {
    /// Nothing asked since the daemon last answered.
    #[default]
    Idle,
    /// The service manager is being asked to start it. `started` counts
    /// the times it did since the daemon last answered.
    Asking {
        /// How many times the service manager started it before.
        started: u32,
    },
    /// The service manager started it and the app waits for it to answer.
    Started {
        /// How many times, since the daemon last answered.
        times: u32,
    },
    /// The service manager couldn't start it.
    Failed {
        /// What it said.
        message: String,
    },
}

impl ServiceStart {
    /// How many times the service manager started the daemon since it last
    /// answered.
    const fn started(&self) -> u32 {
        match self {
            Self::Asking { started } | Self::Started { times: started } => *started,
            Self::Idle | Self::Failed { .. } => 0,
        }
    }

    /// The state while the service manager is asked again.
    pub(crate) const fn asking(&self) -> Self {
        Self::Asking {
            started: self.started(),
        }
    }

    /// The state the service manager's answer leaves.
    pub(crate) fn answered(&self, outcome: Result<(), String>) -> Self {
        match outcome {
            Ok(()) => Self::Started {
                times: self.started() + 1,
            },
            Err(message) => Self::Failed { message },
        }
    }

    /// The daemon was started and still doesn't answer: it stops again, or
    /// never gets as far as listening.
    const fn stalls(&self) -> bool {
        match self {
            Self::Asking { started } => *started >= 1,
            Self::Started { times } => *times >= 2,
            Self::Idle | Self::Failed { .. } => false,
        }
    }
}

/// What restarting a daemon that can't be asked to restart goes through,
/// for Settings to say.
pub(crate) fn restarts_through() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("composer-parts-service-restarts-launchd")
    } else {
        tr("composer-parts-service-restarts-systemd")
    }
}

/// Where the daemon's log is, for a daemon that doesn't stay up.
fn stops_notice_detail() -> String {
    if cfg!(target_os = "macos") {
        tr_with(
            "composer-parts-service-stopping-detail",
            &[("log", "~/Library/Logs/Concierge/daemon.log".into())],
        )
    } else {
        tr_with(
            "composer-parts-service-stopping-detail",
            &[(
                "log",
                "run \"journalctl --user -u concierge-daemon\"".into(),
            )],
        )
    }
}

/// The notice while the app starts a daemon that doesn't answer, or
/// `None` when the connection's own notice says enough.
pub(crate) fn start_notice(connection: &Connection, start: &ServiceStart) -> Option<Notice> {
    let unreachable = match connection {
        Connection::Unreachable { .. } => true,
        // The connection may still come back by itself, as after a
        // restart the user asked for.
        Connection::Reconnecting => !matches!(start, ServiceStart::Idle),
        _ => false,
    };
    if !unreachable {
        return None;
    }
    Some(match start {
        ServiceStart::Failed { message } => Notice::new(
            Severity::Error,
            tr("composer-parts-service-failed-title"),
            Some(tr_with(
                "composer-parts-service-failed-detail",
                &[("reason", message.trim_end_matches('.').into())],
            )),
            Some(Remedy::Reconnect),
        ),
        start if start.stalls() => Notice::new(
            Severity::Error,
            tr("composer-parts-service-stopping-title"),
            Some(stops_notice_detail()),
            Some(Remedy::Reconnect),
        ),
        ServiceStart::Idle | ServiceStart::Asking { .. } | ServiceStart::Started { .. } => {
            Notice::new(
                Severity::Info,
                tr("composer-parts-service-starting"),
                None,
                None,
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{ServiceStart, start_notice};
    use crate::model::status::{Connection, Remedy, Severity};

    fn unreachable() -> Connection {
        Connection::Unreachable {
            message: "Nothing answers at /run/user/1000/concierge/daemon.sock".to_owned(),
        }
    }

    fn title(connection: &Connection, start: &ServiceStart) -> Option<String> {
        start_notice(connection, start).map(|notice| notice.title)
    }

    #[test]
    fn a_daemon_that_isnt_running_is_being_started() {
        for start in [
            ServiceStart::Idle,
            ServiceStart::Idle.asking(),
            ServiceStart::Idle.asking().answered(Ok(())),
        ] {
            let notice = start_notice(&unreachable(), &start).unwrap();

            assert_eq!(notice.title, "Starting Concierge…");
            assert_eq!(notice.severity, Severity::Info);
            assert_eq!(notice.remedy, None);
        }
    }

    #[test]
    fn a_start_that_failed_says_what_the_service_manager_said() {
        let failed = ServiceStart::Idle
            .asking()
            .answered(Err("Unit concierge-daemon.service not found.".to_owned()));

        let notice = start_notice(&unreachable(), &failed).unwrap();

        assert_eq!(notice.title, "Couldn't start Concierge in the background.");
        assert_eq!(
            notice.detail.as_deref(),
            Some(
                "Choose Try again, or wait: Concierge keeps trying. (Unit \
                 concierge-daemon.service not found)"
            )
        );
        assert_eq!(notice.remedy, Some(Remedy::Reconnect));
    }

    #[test]
    fn a_daemon_started_again_and_again_points_at_its_log() {
        let once = ServiceStart::Idle.asking().answered(Ok(()));
        let again = once.asking();

        for start in [again.clone(), again.answered(Ok(()))] {
            let notice = start_notice(&unreachable(), &start).unwrap();

            assert_eq!(notice.title, "Concierge keeps stopping in the background.");
            let detail = notice.detail.unwrap();
            let log = if cfg!(target_os = "macos") {
                "~/Library/Logs/Concierge/daemon.log"
            } else {
                "journalctl --user -u concierge-daemon"
            };
            assert!(detail.contains(log), "{detail}");
        }
    }

    #[test]
    fn a_failure_counts_starts_from_scratch() {
        let started = ServiceStart::Idle.asking().answered(Ok(()));
        let failed = started.asking().answered(Err("refused".to_owned()));

        assert_eq!(
            failed.asking().answered(Ok(())),
            ServiceStart::Started { times: 1 }
        );
    }

    #[test]
    fn a_dropped_connection_reconnects_on_its_own_until_the_app_steps_in() {
        assert_eq!(title(&Connection::Reconnecting, &ServiceStart::Idle), None);
        assert_eq!(
            title(&Connection::Reconnecting, &ServiceStart::Idle.asking()).as_deref(),
            Some("Starting Concierge…")
        );
    }

    #[test]
    fn a_daemon_that_answers_leaves_nothing_to_say() {
        let failed = ServiceStart::Failed {
            message: "refused".to_owned(),
        };

        for connection in [
            Connection::Ready,
            Connection::Connecting,
            Connection::Unanswered {
                message: "the handshake timed out".to_owned(),
            },
        ] {
            assert_eq!(title(&connection, &failed), None);
        }
    }
}
