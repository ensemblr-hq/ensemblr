//! `SMAppService`, through which the Mac app registers what starts at login:
//! the daemon's launchd agent, which the app carries, and the app itself as
//! a login item (ADR 0067). Only the app started from its bundle has either;
//! the binary `just app` builds uses the agent `just daemon-start` installs.
//!
//! The registration and the rules for the agent are `ensemblr-desktop`'s,
//! which Ensemblr uses too; this module holds what Concierge says about them.
//! The rules built on them, in `service` and `login_item`, build on Linux
//! too for their tests.

use ensemblr_desktop::launchd::AgentError;
pub(crate) use ensemblr_desktop::launchd::{Registration, Status};

use crate::model::open_at_login::LOGIN_ITEMS;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// Whether this process is the app started from its bundle, not a binary
/// cargo built, which has no bundle id.
#[cfg(target_os = "macos")]
pub(crate) fn from_bundle() -> bool {
    ensemblr_desktop::login::main_app::from_bundle(crate::app::APP_ID)
}

/// The daemon's launchd agent, by the name of the plist the app carries in
/// `Contents/Library/LaunchAgents`, and `just daemon-start` installs in
/// `~/Library/LaunchAgents`.
pub(crate) const DAEMON_AGENT: &str = "dev.ensemblr.concierge.daemon.plist";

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

/// What `error`, why the daemon's agent didn't start, says to the user.
pub(crate) fn agent_error(error: AgentError) -> String {
    match error {
        AgentError::TurnedOff => turned_off(),
        AgentError::NotCarried => NOT_CARRIED.to_string(),
        AgentError::Refused(refusal) => agent_refusal(refusal.code, &refusal.said),
        AgentError::Launchctl(said) => said,
    }
}

#[cfg(test)]
mod tests {
    use super::agent_refusal;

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
