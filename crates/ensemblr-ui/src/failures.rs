//! What both apps say when a turn or an agent failed, and what a failed agent's
//! opened card shows (ADR 0211, 0327). A failed turn's own row is each app's:
//! they offer different ways out of it.

use ensemblr_base::{CancelledBy, Harness, Limit, TurnFailure};
use ensemblr_lang::Msg;
use gpui::SharedString;

use crate::timeline::{Detail, Failure};
use crate::words::{msg, tr, tr_with};

/// The button that starts a Harness's sign-in.
pub const SIGN_IN: Msg = msg("ui-failure-sign-in");

/// The button that opens the model picker.
pub const SWITCH_MODEL: Msg = msg("ui-failure-switch-model");

/// The button that opens [`status_page`].
pub const OPEN_STATUS_PAGE: Msg = msg("ui-failure-open-status-page");

/// The button that opens Settings, Diagnostics.
pub const OPEN_DIAGNOSTICS: Msg = msg("ui-failure-open-diagnostics");

/// The disclosure under a failure, closed at first.
pub const DETAILS: Msg = msg("ui-failure-details");

/// The program that signs Pi in: it has no sign-in an app can start.
pub const PI_SIGN_IN: &str = "pi";

/// What went wrong, in one sentence that names `agent`, the Harness's name or
/// what stands in for it. A turn the user stopped isn't a failure to them, so an
/// app words [`TurnFailure::Interrupted`] itself and never asks for it here.
#[must_use]
pub fn sentence(failure: TurnFailure, agent: &str) -> String {
    let args = [("agent", agent.into())];
    match failure {
        TurnFailure::RateLimit { .. } => tr_with("ui-failure-rate-limit", &args),
        TurnFailure::Billing => tr_with("ui-failure-billing", &args),
        TurnFailure::Refusal => tr_with("ui-failure-refusal", &args),
        TurnFailure::Crash { exit: Some(status) } => tr_with(
            "ui-failure-crash-status",
            &[("agent", agent.into()), ("status", status.into())],
        ),
        TurnFailure::Crash { exit: None } => tr_with("ui-failure-crash-killed", &args),
        TurnFailure::Disconnected => tr_with("ui-failure-disconnected", &args),
        TurnFailure::NotSignedIn => tr_with("ui-failure-not-signed-in", &args),
        TurnFailure::Other | TurnFailure::Interrupted => tr_with("ui-failure-other", &args),
        TurnFailure::AccountBlocked => tr_with("ui-failure-account-blocked", &args),
        TurnFailure::ProviderUnavailable => tr_with("ui-failure-provider-unavailable", &args),
        TurnFailure::InvalidRequest => tr_with("ui-failure-invalid-request", &args),
        TurnFailure::ModelUnavailable => tr_with("ui-failure-model-unavailable", &args),
        TurnFailure::ContextFull => tr_with("ui-failure-context-full", &args),
        TurnFailure::LimitReached { limit } => limit_sentence(limit, agent),
        TurnFailure::Cancelled {
            by: CancelledBy::Harness,
        } => tr_with("ui-failure-cancelled-harness", &args),
        TurnFailure::Cancelled {
            by: CancelledBy::Hook,
        } => tr_with("ui-failure-cancelled-hook", &args),
    }
}

/// The sentence for a turn of `agent` that reached `limit`.
fn limit_sentence(limit: Limit, agent: &str) -> String {
    let args = [("agent", agent.into())];
    match limit {
        Limit::Output => tr_with("ui-failure-limit-output", &args),
        Limit::Turns => tr_with("ui-failure-limit-turns", &args),
        Limit::Spend => tr_with("ui-failure-limit-spend", &args),
        Limit::Attempts => tr_with("ui-failure-limit-attempts", &args),
    }
}

/// The page that says whether `harness`'s provider is down: none for Pi, which
/// runs on any provider, and none for Muse Code, whose provider has none.
#[must_use]
pub const fn status_page(harness: Harness) -> Option<&'static str> {
    match harness {
        Harness::ClaudeCode => Some("https://status.claude.com"),
        Harness::Codex => Some("https://status.openai.com"),
        Harness::Pi | Harness::Muse => None,
    }
}

/// The command a user runs to sign `harness` in, when `failure` is about that
/// and no app can do it for them.
#[must_use]
pub fn sign_in_command(failure: TurnFailure, harness: Option<Harness>) -> Option<SharedString> {
    (failure == TurnFailure::NotSignedIn && harness == Some(Harness::Pi)).then(|| PI_SIGN_IN.into())
}

/// The line that gives a failure's HTTP `status`.
#[must_use]
pub fn http_status(status: u16) -> String {
    tr_with("ui-failure-http-status", &[("status", status.into())])
}

/// The Details of a failure: `text`, what the Harness said, and its HTTP
/// `status`, closed unless the user has it `open`.
#[must_use]
pub fn detail(text: &str, status: Option<u16>, open: bool) -> Detail {
    Detail {
        label: DETAILS.into(),
        text: text.lines().map(str::to_owned).collect(),
        status: status.map(|status| http_status(status).into()),
        open,
    }
}

/// What the opened card of a failed agent says: what went wrong on `agent`, the
/// Harness's name, what to do about it, and what it said behind Details. The
/// agent is the Task's or Session's agent's to ask again, so the card has none of
/// a turn's ways on; an app adds the ones that help from there.
#[must_use]
pub fn of_agent(
    failure: TurnFailure,
    agent: &str,
    harness: Option<Harness>,
    detail: Option<Detail>,
) -> Failure {
    Failure {
        title: sentence(failure, agent).into(),
        next: Some(agent_next(failure, harness).into()),
        command: sign_in_command(failure, harness),
        detail,
        ..Failure::default()
    }
}

/// What to do about an agent once nothing stands in its way.
#[must_use]
pub fn ask_again() -> &'static str {
    tr("ui-failure-agent-next-again")
}

/// What to do about an agent on `harness` that ended in `failure`.
fn agent_next(failure: TurnFailure, harness: Option<Harness>) -> &'static str {
    match failure {
        TurnFailure::NotSignedIn if harness == Some(Harness::Pi) => tr("ui-failure-agent-next-pi"),
        TurnFailure::NotSignedIn => tr("ui-failure-agent-next-sign-in"),
        TurnFailure::RateLimit { .. } | TurnFailure::Billing => tr("ui-failure-agent-next-plan"),
        TurnFailure::ProviderUnavailable => tr("ui-failure-agent-next-wait"),
        TurnFailure::ModelUnavailable => tr("ui-failure-agent-next-model"),
        _ => ask_again(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_base::{CancelledBy, Harness, Limit, TurnFailure};
    use ensemblr_lang::Language;

    use super::{of_agent, sentence};

    /// Every failure an app words with [`sentence`].
    fn failures() -> Vec<TurnFailure> {
        let limits = [Limit::Output, Limit::Turns, Limit::Spend, Limit::Attempts]
            .map(|limit| TurnFailure::LimitReached { limit });
        let cancels =
            [CancelledBy::Harness, CancelledBy::Hook].map(|by| TurnFailure::Cancelled { by });
        [
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Billing,
            TurnFailure::Refusal,
            TurnFailure::Crash { exit: Some(101) },
            TurnFailure::Crash { exit: None },
            TurnFailure::Disconnected,
            TurnFailure::NotSignedIn,
            TurnFailure::Other,
            TurnFailure::AccountBlocked,
            TurnFailure::ProviderUnavailable,
            TurnFailure::InvalidRequest,
            TurnFailure::ModelUnavailable,
            TurnFailure::ContextFull,
        ]
        .into_iter()
        .chain(limits)
        .chain(cancels)
        .collect()
    }

    #[test]
    fn every_sentence_names_the_harness_in_every_language() {
        let _serial = ensemblr_lang::serial();
        for language in Language::ALL {
            ensemblr_lang::set(language);
            for failure in failures() {
                let said = sentence(failure, "Codex");
                assert!(said.contains("Codex"), "{language:?} {failure:?}: {said}");
            }
        }
    }

    #[test]
    fn a_failed_agent_says_what_to_do_and_gives_pis_command_alone() {
        let _serial = ensemblr_lang::serial();
        for failure in failures() {
            for harness in Harness::ALL {
                let row = of_agent(failure, harness.agent(), Some(harness), None);

                assert!(row.next.is_some(), "{failure:?}");
                assert_eq!(
                    row.command.is_some(),
                    harness == Harness::Pi && failure == TurnFailure::NotSignedIn,
                    "{harness:?} {failure:?}"
                );
                assert_eq!(row.recoveries, []);
            }
        }
    }
}
