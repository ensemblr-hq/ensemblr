//! Whether the app and the daemon it talks to are the same build, and the
//! restart the user can ask for when they are not (ADR 0025).
//!
//! The protocol version has to match exactly or the daemon turns the app
//! away. The app version is softer: an app updated under a running daemon
//! still works while both speak the same protocol, so the app says the
//! daemon is out of date and lets the user restart it when it suits them.

use std::cmp::Ordering;

use concierge_client::PROTOCOL_VERSION;

use super::status::{Notice, Remedy, Severity};

/// How the running daemon's version compares with the app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Skew {
    /// The same version, or one of them isn't a version number.
    Matching,
    /// The daemon is older than the app: the app was updated under it.
    DaemonOlder,
    /// The daemon is newer than the app: the daemon was updated and the app
    /// still runs the old binary.
    DaemonNewer,
}

/// Compares the daemon's version with the app's, as `major.minor.patch`.
/// A pre-release or build suffix is ignored. A version that doesn't read
/// counts as matching: a notice about a version nobody can compare would
/// only worry the user.
pub(crate) fn skew(app: &str, daemon: &str) -> Skew {
    match (parse(app), parse(daemon)) {
        (Some(app), Some(daemon)) => match daemon.cmp(&app) {
            Ordering::Less => Skew::DaemonOlder,
            Ordering::Equal => Skew::Matching,
            Ordering::Greater => Skew::DaemonNewer,
        },
        _ => Skew::Matching,
    }
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Where a restart of the daemon the user asked for stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Restart {
    /// Nothing was asked.
    #[default]
    None,
    /// The request is on its way to the daemon.
    Asking,
    /// The daemon waits for the Tasks that work, then restarts.
    Waiting,
    /// The daemon restarts now; the connection drops and comes back.
    Restarting,
    /// The daemon couldn't be asked.
    Failed {
        /// What went wrong.
        message: String,
    },
}

/// The notice about an app and a daemon of different versions that still
/// speak the same protocol, or `None` when there is nothing to say. `busy`
/// is how many Tasks are working or waiting for an answer now.
pub(crate) fn skew_notice(
    app: &str,
    daemon: Option<&str>,
    restart: &Restart,
    busy: usize,
) -> Option<Notice> {
    let daemon = daemon?;
    match skew(app, daemon) {
        Skew::Matching => None,
        Skew::DaemonNewer => Some(Notice::new(
            Severity::Info,
            "This app is older than Concierge's background service.",
            Some(format!(
                "The service runs {daemon} and this app {app}. Quit this app and start Concierge \
                 again to get the newer one."
            )),
            None,
        )),
        Skew::DaemonOlder => Some(older_daemon_notice(app, daemon, restart, busy)),
    }
}

fn older_daemon_notice(app: &str, daemon: &str, restart: &Restart, busy: usize) -> Notice {
    match restart {
        Restart::None => Notice::new(
            Severity::Warning,
            "Concierge was updated. Restart its background service to finish.",
            Some(format!(
                "This app is {app} and the service still runs {daemon}. Restarting when idle \
                 waits for working Tasks. Restarting now stops them; they continue with your \
                 next message."
            )),
            Some(Remedy::RestartWhenIdle),
        )
        .also(Remedy::RestartNow),
        Restart::Asking => Notice::new(
            Severity::Info,
            "Asking the background service to restart…",
            None,
            None,
        ),
        Restart::Waiting if busy > 0 => Notice::new(
            Severity::Info,
            &waiting_title(busy),
            Some("It restarts as soon as they are done.".to_owned()),
            Some(Remedy::CancelRestart),
        )
        .also(Remedy::RestartNow),
        Restart::Waiting | Restart::Restarting => Notice::new(
            Severity::Info,
            "Restarting the background service…",
            None,
            None,
        ),
        Restart::Failed { message } => Notice::new(
            Severity::Warning,
            "Concierge couldn't ask its background service to restart.",
            Some(message.clone()),
            Some(Remedy::RestartWhenIdle),
        )
        .also(Remedy::RestartNow),
    }
}

fn waiting_title(busy: usize) -> String {
    if busy == 1 {
        "Restarting once 1 Task finishes…".to_owned()
    } else {
        format!("Restarting once {busy} Tasks finish…")
    }
}

/// The notice for a daemon that speaks another protocol version, which
/// won't talk to this app at all. `daemon` is the version it speaks, and
/// `reason` is its own explanation, used when the numbers don't say which
/// side is older.
pub(crate) fn incompatible_notice(daemon: u32, reason: &str) -> Notice {
    match daemon.cmp(&PROTOCOL_VERSION) {
        Ordering::Greater => Notice::new(
            Severity::Error,
            "This app is older than the Concierge daemon.",
            Some(format!(
                "The daemon speaks protocol version {daemon} and this app {PROTOCOL_VERSION}. \
                 Update Concierge, then start it again."
            )),
            Some(Remedy::Reconnect),
        ),
        Ordering::Less => Notice::new(
            Severity::Error,
            "The Concierge daemon is older than this app.",
            Some(format!(
                "The daemon speaks protocol version {daemon} and this app {PROTOCOL_VERSION}. \
                 Restarting the daemon loads the update. Tasks that are working stop, and \
                 continue with your next message."
            )),
            Some(Remedy::RestartService),
        )
        .also(Remedy::Reconnect),
        Ordering::Equal => Notice::new(
            Severity::Error,
            "This app and the Concierge daemon are different versions.",
            Some(reason.to_owned()),
            Some(Remedy::Reconnect),
        ),
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::PROTOCOL_VERSION;

    use super::{Restart, Skew, incompatible_notice, skew, skew_notice};
    use crate::model::status::{Remedy, Severity};

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert_eq!(skew("0.10.0", "0.9.9"), Skew::DaemonOlder);
        assert_eq!(skew("0.9.9", "0.10.0"), Skew::DaemonNewer);
        assert_eq!(skew("1.2.3", "1.2.3"), Skew::Matching);
    }

    #[test]
    fn a_pre_release_suffix_is_ignored_and_junk_matches() {
        assert_eq!(skew("0.2.0", "0.1.0-rc.1"), Skew::DaemonOlder);
        assert_eq!(skew("0.1.0+build5", "0.1.0"), Skew::Matching);
        assert_eq!(skew("0.1.0", "fake"), Skew::Matching);
        assert_eq!(skew("0.1", "0.1.0"), Skew::Matching);
        assert_eq!(skew("0.1.0.1", "0.1.0"), Skew::Matching);
    }

    #[test]
    fn a_daemon_that_matches_or_hasnt_said_leaves_nothing_to_say() {
        assert_eq!(skew_notice("0.1.0", Some("0.1.0"), &Restart::None, 0), None);
        assert_eq!(skew_notice("0.1.0", None, &Restart::None, 0), None);
    }

    #[test]
    fn an_app_updated_under_its_daemon_offers_both_kinds_of_restart() {
        let notice = skew_notice("0.2.0", Some("0.1.0"), &Restart::None, 0).unwrap();

        assert_eq!(
            notice.title,
            "Concierge was updated. Restart its background service to finish."
        );
        assert_eq!(notice.severity, Severity::Warning);
        assert_eq!(notice.remedy, Some(Remedy::RestartWhenIdle));
        assert_eq!(notice.also, Some(Remedy::RestartNow));
    }

    #[test]
    fn a_restart_that_waits_counts_the_tasks_it_waits_for() {
        let two = skew_notice("0.2.0", Some("0.1.0"), &Restart::Waiting, 2).unwrap();
        let one = skew_notice("0.2.0", Some("0.1.0"), &Restart::Waiting, 1).unwrap();

        assert_eq!(two.title, "Restarting once 2 Tasks finish…");
        assert_eq!(one.title, "Restarting once 1 Task finishes…");
        assert_eq!(two.remedy, Some(Remedy::CancelRestart));
        assert_eq!(two.also, Some(Remedy::RestartNow));
    }

    #[test]
    fn a_restart_nothing_holds_up_just_says_it_restarts() {
        for restart in [Restart::Waiting, Restart::Restarting] {
            let notice = skew_notice("0.2.0", Some("0.1.0"), &restart, 0).unwrap();

            assert_eq!(notice.title, "Restarting the background service…");
            assert_eq!(notice.remedy, None);
        }
    }

    #[test]
    fn a_restart_that_couldnt_be_asked_for_can_be_asked_again() {
        let failed = Restart::Failed {
            message: "Lost the connection.".to_owned(),
        };

        let notice = skew_notice("0.2.0", Some("0.1.0"), &failed, 0).unwrap();

        assert_eq!(notice.detail.as_deref(), Some("Lost the connection."));
        assert_eq!(notice.remedy, Some(Remedy::RestartWhenIdle));
    }

    #[test]
    fn a_daemon_updated_under_its_app_says_to_update_the_app() {
        let notice = skew_notice("0.1.0", Some("0.2.0"), &Restart::None, 0).unwrap();

        assert_eq!(
            notice.title,
            "This app is older than Concierge's background service."
        );
        assert_eq!(notice.severity, Severity::Info);
        assert_eq!(notice.remedy, None);
    }

    #[test]
    fn a_newer_daemon_protocol_says_to_update_the_app() {
        let notice = incompatible_notice(PROTOCOL_VERSION + 1, "reason");

        assert_eq!(notice.title, "This app is older than the Concierge daemon.");
        assert_eq!(notice.remedy, Some(Remedy::Reconnect));
        assert_eq!(notice.also, None);
    }

    #[test]
    fn an_older_daemon_protocol_offers_to_restart_the_service() {
        let notice = incompatible_notice(PROTOCOL_VERSION - 1, "reason");

        assert_eq!(notice.title, "The Concierge daemon is older than this app.");
        assert_eq!(notice.remedy, Some(Remedy::RestartService));
        assert_eq!(notice.also, Some(Remedy::Reconnect));
        assert!(
            notice
                .detail
                .as_deref()
                .unwrap()
                .contains("continue with your next message")
        );
    }

    #[test]
    fn the_same_protocol_refused_falls_back_to_the_daemons_reason() {
        let notice = incompatible_notice(PROTOCOL_VERSION, "Update whichever is older.");

        assert_eq!(notice.detail.as_deref(), Some("Update whichever is older."));
    }
}
