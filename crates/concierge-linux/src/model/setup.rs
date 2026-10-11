//! The Setup screen: whether the Main window shows it in place of the
//! sidebar and the open Task, its two status rows, and the one action that
//! fixes the first row that fails (ADR 0050).

use std::time::Duration;

use concierge_client::claude::{signed_in_as, version_text};
use concierge_client::{ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress};

use super::status::Connection;

/// Claude Code's setup guide, which lists every way to install it.
pub(crate) const SETUP_GUIDE: &str = "https://code.claude.com/docs/en/setup";

/// How often the Setup screen asks the daemon again while it shows.
pub(crate) const POLL: Duration = Duration::from_secs(5);

/// How a status row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// It's done.
    Done,
    /// It's done, but something about it needs attention, such as an old
    /// version.
    Attention,
    /// It's what needs fixing.
    Problem,
    /// It waits on something else: the row above, or the browser.
    Waiting,
}

/// One of the Setup screen's two status rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) mark: Mark,
    /// What it checks, such as "Claude Code installed".
    pub(crate) label: &'static str,
    /// What it found, such as the version or the account.
    pub(crate) detail: String,
}

/// What the Setup screen offers, for the first row that fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// `claude` isn't installed: the setup guide, and "Check again".
    Install,
    /// The daemon found a `claude` and restarts to use it.
    Restarting,
    /// `claude` isn't signed in: sign in with a subscription or the Console.
    SignIn {
        /// Why the last sign-in ended without signing in.
        failed: Option<String>,
    },
    /// `claude auth login` waits for the user to finish in the browser.
    Waiting {
        /// What it signs in to.
        method: SignInMethod,
    },
}

/// What the Setup screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Setup {
    /// "Claude Code installed", then "Signed in".
    pub(crate) rows: [Row; 2],
    pub(crate) action: Action,
}

/// What the Setup screen shows, or `None` when the Main window shows the
/// sidebar and the open Task as usual. It shows while the latest check says
/// `claude` is missing or signed out, or the daemon restarts to use one it
/// found. Not before the first check answers, so a launch with everything
/// set up never shows it, and not while the daemon is unreachable, whose
/// notice says what to do. A dropped connection keeps it, since the daemon
/// drops it when it restarts.
pub(crate) fn setup(connection: &Connection, claude: Option<&ClaudeCheck>) -> Option<Setup> {
    let check = claude?;
    let connected = matches!(connection, Connection::Ready | Connection::Reconnecting);
    if !connected || !gates(check) {
        return None;
    }
    Some(Setup {
        rows: [installed(check), signed_in(check)],
        action: action(check),
    })
}

/// Whether `check` keeps the user out of the Main window: what it found
/// can't run a Task, and the user can fix it from the Setup screen. A check
/// that failed to run says `Unknown`, which only a notice reports.
const fn gates(check: &ClaudeCheck) -> bool {
    check.restarting
        || matches!(
            check.status,
            ClaudeStatus::Missing | ClaudeStatus::LoggedOut
        )
}

/// "Claude Code installed", with its version.
fn installed(check: &ClaudeCheck) -> Row {
    let label = "Claude Code installed";
    if check.status == ClaudeStatus::Missing && !check.restarting {
        return Row {
            mark: Mark::Problem,
            label,
            detail: "Not found".to_owned(),
        };
    }
    Row {
        mark: if check.outdated {
            Mark::Attention
        } else {
            Mark::Done
        },
        label,
        detail: version_text(check).unwrap_or_else(|| "Found".to_owned()),
    }
}

/// "Signed in", with the account.
fn signed_in(check: &ClaudeCheck) -> Row {
    let label = "Signed in";
    let (mark, detail) = match &check.status {
        _ if check.restarting && check.status == ClaudeStatus::Missing => (
            Mark::Waiting,
            "Checks once Concierge has restarted".to_owned(),
        ),
        ClaudeStatus::Missing => (Mark::Waiting, "Needs Claude Code first".to_owned()),
        ClaudeStatus::Ready => (
            Mark::Done,
            check
                .account
                .as_ref()
                .map_or_else(|| "Yes".to_owned(), signed_in_as),
        ),
        ClaudeStatus::LoggedOut => match check.sign_in {
            Some(SignInProgress::Waiting { .. }) => {
                (Mark::Waiting, "Waiting for the browser".to_owned())
            }
            Some(SignInProgress::Failed { .. }) | None => {
                (Mark::Problem, "Not signed in".to_owned())
            }
        },
        ClaudeStatus::Unknown { message } => (Mark::Problem, message.clone()),
    };
    Row {
        mark,
        label,
        detail,
    }
}

/// The one action that fixes the first row that fails.
fn action(check: &ClaudeCheck) -> Action {
    if check.restarting {
        return Action::Restarting;
    }
    if check.status == ClaudeStatus::Missing {
        return Action::Install;
    }
    match &check.sign_in {
        Some(SignInProgress::Waiting { method }) => Action::Waiting { method: *method },
        Some(SignInProgress::Failed { message, .. }) => Action::SignIn {
            failed: Some(message.clone()),
        },
        None => Action::SignIn { failed: None },
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress,
    };

    use super::{Action, Mark, setup};
    use crate::model::status::Connection;

    fn check(status: ClaudeStatus) -> ClaudeCheck {
        let found = status != ClaudeStatus::Missing;
        ClaudeCheck {
            status,
            program: found.then(|| "/home/ada/.local/bin/claude".into()),
            version: found.then(|| "2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: None,
            sign_in: None,
            restarting: false,
        }
    }

    #[test]
    fn nothing_shows_before_the_first_check_or_once_claude_is_ready() {
        assert_eq!(setup(&Connection::Ready, None), None);
        let mut ready = check(ClaudeStatus::Ready);
        ready.account = Some(ClaudeAccount {
            method: AuthMethod::ClaudeAi,
            email: Some("ada@example.com".to_owned()),
            organization: None,
            subscription: Some("max".to_owned()),
        });
        assert_eq!(setup(&Connection::Ready, Some(&ready)), None);
    }

    #[test]
    fn an_unknown_status_or_an_old_version_leaves_the_main_window_alone() {
        let unknown = check(ClaudeStatus::Unknown {
            message: "claude auth status timed out".to_owned(),
        });
        let mut outdated = check(ClaudeStatus::Ready);
        outdated.outdated = true;

        assert_eq!(setup(&Connection::Ready, Some(&unknown)), None);
        assert_eq!(setup(&Connection::Ready, Some(&outdated)), None);
    }

    #[test]
    fn a_missing_claude_offers_the_guide_and_waits_to_check_the_sign_in() {
        let shown = setup(&Connection::Ready, Some(&check(ClaudeStatus::Missing))).unwrap();

        assert_eq!(shown.action, Action::Install);
        assert_eq!(shown.rows[0].mark, Mark::Problem);
        assert_eq!(shown.rows[0].detail, "Not found");
        assert_eq!(shown.rows[1].mark, Mark::Waiting);
        assert_eq!(shown.rows[1].detail, "Needs Claude Code first");
    }

    #[test]
    fn an_unreachable_daemon_hides_the_screen_but_a_restart_keeps_it() {
        let missing = check(ClaudeStatus::Missing);
        let unreachable = Connection::Unreachable {
            message: "nothing answers".to_owned(),
        };

        assert_eq!(setup(&unreachable, Some(&missing)), None);
        assert!(setup(&Connection::Reconnecting, Some(&missing)).is_some());
    }

    #[test]
    fn a_signed_out_claude_offers_to_sign_in_and_says_why_the_last_try_failed() {
        let mut logged_out = check(ClaudeStatus::LoggedOut);
        let shown = setup(&Connection::Ready, Some(&logged_out)).unwrap();
        assert_eq!(shown.action, Action::SignIn { failed: None });
        assert_eq!(shown.rows[0].mark, Mark::Done);
        assert_eq!(shown.rows[0].detail, "2.1.296");
        assert_eq!(shown.rows[1].mark, Mark::Problem);

        logged_out.sign_in = Some(SignInProgress::Failed {
            method: SignInMethod::Console,
            message: "The sign-in timed out.".to_owned(),
        });
        let shown = setup(&Connection::Ready, Some(&logged_out)).unwrap();
        assert_eq!(
            shown.action,
            Action::SignIn {
                failed: Some("The sign-in timed out.".to_owned())
            }
        );
    }

    #[test]
    fn a_sign_in_in_the_browser_waits_for_it() {
        let mut waiting = check(ClaudeStatus::LoggedOut);
        waiting.sign_in = Some(SignInProgress::Waiting {
            method: SignInMethod::Subscription,
        });

        let shown = setup(&Connection::Ready, Some(&waiting)).unwrap();

        assert_eq!(
            shown.action,
            Action::Waiting {
                method: SignInMethod::Subscription
            }
        );
        assert_eq!(shown.rows[1].mark, Mark::Waiting);
    }

    #[test]
    fn a_claude_found_after_the_start_waits_for_the_restart() {
        let mut found = check(ClaudeStatus::Missing);
        found.restarting = true;
        found.version = Some("2.1.250".to_owned());
        found.outdated = true;

        let shown = setup(&Connection::Ready, Some(&found)).unwrap();

        assert_eq!(shown.action, Action::Restarting);
        assert_eq!(shown.rows[0].mark, Mark::Attention);
        assert_eq!(shown.rows[0].detail, "2.1.250, older than 2.1.290");
        assert_eq!(shown.rows[1].mark, Mark::Waiting);
    }

    #[test]
    fn a_restart_for_a_signed_in_claude_shows_the_account() {
        let mut found = check(ClaudeStatus::Ready);
        found.restarting = true;
        found.account = Some(ClaudeAccount {
            method: AuthMethod::CloudProvider {
                provider: "bedrock".to_owned(),
            },
            email: None,
            organization: None,
            subscription: None,
        });

        let shown = setup(&Connection::Ready, Some(&found)).unwrap();

        assert_eq!(shown.action, Action::Restarting);
        assert_eq!(shown.rows[1].mark, Mark::Done);
        assert_eq!(shown.rows[1].detail, "Amazon Bedrock");
    }
}
