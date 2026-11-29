//! `SMAppService`, through which the Mac app registers what starts at login:
//! the daemon's launchd agent, which the app carries, and the app itself as
//! a login item (ADR 0067). Only the app started from its bundle has either;
//! the binary `just app` builds uses the agent `just daemon-start` installs.
//!
//! The rules built on it, in `service` and `login_item`, build on Linux too
//! for their tests. Only the `macos` half talks to the system.

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub(crate) use macos::{SystemService, from_bundle};

use crate::model::open_at_login::LOGIN_ITEMS;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The daemon's launchd agent, by the name of the plist the app carries in
/// `Contents/Library/LaunchAgents`, and `just daemon-start` installs in
/// `~/Library/LaunchAgents`.
pub(crate) const DAEMON_AGENT: &str = "dev.ensemblr.concierge.daemon.plist";

/// What the system says about something the app registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// It isn't registered, so it doesn't start at login.
    NotRegistered,
    /// It is registered and may run.
    Enabled,
    /// It is registered, but the user turned it off in System Settings.
    RequiresApproval,
    /// The app doesn't carry it.
    NotFound,
}

impl Status {
    /// What the system's answer means for an agent whose plist the app
    /// `carries` in `Contents/Library/LaunchAgents`, or doesn't. macOS says
    /// "not found" for an agent the app doesn't carry, and also for one it
    /// has never registered, whose Background Task Management record doesn't
    /// exist yet; only the bundle tells the two apart.
    pub(crate) const fn of_agent(self, carries: bool) -> Self {
        match self {
            Self::NotFound if carries => Self::NotRegistered,
            status => status,
        }
    }
}

/// Why the system refused to register the daemon's agent, in words the user
/// can act on. `said` is the system's description, which for the refusals
/// below names no cause ("Operation not permitted"); `code` is the error's
/// code when it is one of `SMAppService`'s own. Any other refusal keeps the
/// system's words, with that code to look up.
pub(crate) fn agent_refusal(code: Option<isize>, said: &str) -> String {
    match code {
        Some(LAUNCH_DENIED_BY_USER) => turned_off(),
        Some(INVALID_SIGNATURE) => tr("app-bad-signature").to_owned(),
        Some(JOB_PLIST_NOT_FOUND) => NOT_CARRIED.to_string(),
        Some(code) => tr_with(
            "app-service-error",
            &[("said", said.into()), ("code", code.to_string().into())],
        ),
        None => said.to_owned(),
    }
}

/// Why the daemon can't start from an app without its agent.
pub(crate) const NOT_CARRIED: Msg = msg("app-missing-part");

/// Why the daemon doesn't start while the user has its agent turned off.
pub(crate) fn turned_off() -> String {
    tr_with("app-agent-turned-off", &[("where", LOGIN_ITEMS.into())])
}

/// `kSMErrorInvalidSignature`.
const INVALID_SIGNATURE: isize = 3;
/// `kSMErrorJobPlistNotFound`.
const JOB_PLIST_NOT_FOUND: isize = 8;
/// `kSMErrorLaunchDeniedByUser`.
const LAUNCH_DENIED_BY_USER: isize = 11;

/// Something the app registers with `SMAppService`. Each call asks the
/// system and may block for a moment, so none of them runs on the main
/// thread.
pub(crate) trait Registration: std::fmt::Debug {
    /// What the system says about it now.
    fn status(&self) -> Status;

    /// Registers it, which starts an agent at once. Registering what is
    /// registered already succeeds. `Err` says what the system refused.
    fn register(&self) -> Result<(), String>;

    /// Unregisters it, which stops an agent.
    fn unregister(&self) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::{Status, agent_refusal};

    #[test]
    fn an_agent_the_app_carries_but_macos_doesnt_know_yet_reads_as_unregistered() {
        assert_eq!(Status::NotFound.of_agent(true), Status::NotRegistered);
    }

    #[test]
    fn an_agent_the_app_doesnt_carry_stays_not_found() {
        assert_eq!(Status::NotFound.of_agent(false), Status::NotFound);
    }

    #[test]
    fn what_macos_says_of_a_registered_agent_stands() {
        for status in [
            Status::NotRegistered,
            Status::Enabled,
            Status::RequiresApproval,
        ] {
            assert_eq!(status.of_agent(true), status);
            assert_eq!(status.of_agent(false), status);
        }
    }

    #[test]
    fn a_refusal_the_user_can_act_on_names_where() {
        let said = agent_refusal(Some(11), "Operation not permitted");

        assert!(said.contains("Login Items"), "{said}");
    }

    #[test]
    fn a_refused_signature_says_so() {
        let said = agent_refusal(Some(3), "Invalid argument");

        assert!(said.contains("signature"), "{said}");
    }

    #[test]
    fn another_refusal_keeps_the_systems_words_and_its_code() {
        assert_eq!(
            agent_refusal(Some(2), "Internal failure"),
            "Internal failure (SMAppService error 2)"
        );
    }

    #[test]
    fn an_error_from_elsewhere_keeps_the_systems_words() {
        assert_eq!(agent_refusal(None, "No such process"), "No such process");
    }
}
