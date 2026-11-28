//! The wizard's words (phase 15, Builder C), from the catalogue's
//! `onboarding.ftl`.

use ensemblr_core::setup::{CheckState, Fix};
use ensemblr_lang::Msg;

use crate::model::onboarding::{Consequence, Start, Step};
use crate::strings::{msg, tr, tr_with};

/// A step's title.
pub(crate) fn title(step: Step) -> &'static str {
    match step {
        Step::Welcome => tr("onboarding-title-welcome"),
        Step::Harness => tr("onboarding-title-harness"),
        Step::Github => tr("onboarding-title-github"),
        Step::Linear => tr("onboarding-title-linear"),
        Step::Ready => tr("onboarding-title-ready"),
    }
}

/// The sentence under a step's title.
pub(crate) fn line(step: Step) -> &'static str {
    match step {
        Step::Welcome => tr("onboarding-line-welcome"),
        Step::Harness => tr("onboarding-line-harness"),
        Step::Github => tr("onboarding-line-github"),
        Step::Linear => tr("onboarding-line-linear"),
        Step::Ready => tr("onboarding-line-ready"),
    }
}

/// The progress line on a gated step: "Step 2 of 3".
pub(crate) fn progress(number: usize, of: usize) -> String {
    tr_with(
        "onboarding-progress",
        &[("number", number.into()), ("of", of.into())],
    )
}

/// Ready's tally, over its summary: how many gated steps are ready.
pub(crate) fn ready_tally(resolved: usize, of: usize) -> String {
    tr_with(
        "onboarding-ready-tally",
        &[("resolved", resolved.into()), ("of", of.into())],
    )
}

/// A start card's title.
pub(crate) fn start(start: Start) -> &'static str {
    match start {
        Start::Github => tr("onboarding-start-github"),
        Start::Folder => tr("onboarding-start-folder"),
        Start::New => tr("onboarding-start-new"),
    }
}

/// The line under a start card's title.
pub(crate) fn start_line(start: Start) -> &'static str {
    match start {
        Start::Github => tr("onboarding-start-line-github"),
        Start::Folder => tr("onboarding-start-line-folder"),
        Start::New => tr("onboarding-start-line-new"),
    }
}

/// Ready's primary for the start picked; `None` finishes without one.
pub(crate) fn perform(start: Option<Start>) -> &'static str {
    match start {
        Some(Start::Github) => tr("onboarding-perform-github"),
        Some(Start::Folder) => tr("onboarding-perform-folder"),
        Some(Start::New) => tr("onboarding-perform-new"),
        None => OPEN_ENSEMBLR.get(),
    }
}

/// Finishes the wizard without a start.
pub(crate) const OPEN_ENSEMBLR: Msg = msg("onboarding-open-ensemblr");

/// The footer's buttons.
pub(crate) const BACK: Msg = msg("onboarding-back");
/// Defers a step.
pub(crate) const LATER: Msg = msg("onboarding-later");
/// Runs the checks again.
pub(crate) const CHECK_AGAIN: Msg = msg("onboarding-check-again");
/// Goes on.
pub(crate) const CONTINUE: Msg = msg("onboarding-continue");
/// Finishes the wizard at once, leaving every step: Welcome's one way out.
/// Settings opens it again.
pub(crate) const SKIP: Msg = msg("onboarding-skip");

/// Why Continue is off on a gated step; empty where the step is not gated.
pub(crate) fn blocked(step: Step) -> &'static str {
    match step {
        Step::Harness => tr("onboarding-blocked-harness"),
        Step::Github => tr("onboarding-blocked-github"),
        Step::Welcome | Step::Linear | Step::Ready => "",
    }
}

/// A Harness card's pill: what its check says.
pub(crate) fn state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Pending => tr("onboarding-state-pending"),
        CheckState::Running => tr("onboarding-state-running"),
        CheckState::Passed => tr("onboarding-state-passed"),
        CheckState::Warning(problem) | CheckState::Failed(problem) => {
            crate::strings::setup::problem_word(problem)
        }
    }
}

/// What a Harness card says when its program isn't there.
pub(crate) const NO_PROGRAM: Msg = msg("onboarding-no-program");

/// A fix's button.
pub(crate) fn fix(fix: &Fix) -> &'static str {
    match fix {
        Fix::Copy { .. } | Fix::Install { .. } | Fix::SignIn { .. } => tr("onboarding-fix-copy"),
        Fix::OpenUrl { .. } => tr("onboarding-fix-open-guide"),
        Fix::OpenPane { .. } | Fix::ChooseExecutable { .. } | Fix::ChooseRoot => {
            tr("onboarding-fix-open-settings")
        }
        Fix::OpenFile { .. } => tr("onboarding-fix-open-file"),
    }
}

/// Linear's row on its step.
pub(crate) const LINEAR: Msg = msg("onboarding-linear");
/// What a disconnected Linear row says.
pub(crate) const LINEAR_LATER: Msg = msg("onboarding-linear-later");
/// Linear, connected.
pub(crate) const CONNECTED: Msg = msg("onboarding-connected");
/// Linear, not connected.
pub(crate) const NOT_CONNECTED: Msg = msg("onboarding-not-connected");

/// A gated step's name in Ready's summary; empty where the step is not gated.
pub(crate) fn summary(step: Step) -> &'static str {
    match step {
        Step::Harness => tr("onboarding-summary-harness"),
        Step::Github => tr("onboarding-summary-github"),
        Step::Linear => tr("onboarding-summary-linear"),
        Step::Welcome | Step::Ready => "",
    }
}

/// A resolved step, in Ready's summary: `harness` names the agent that is
/// ready.
pub(crate) fn done(step: Step, harness: Option<&str>) -> String {
    match (step, harness) {
        (Step::Harness, Some(harness)) => {
            tr_with("onboarding-done-harness", &[("harness", harness.into())])
        }
        (Step::Github, _) => tr("onboarding-done-github").to_owned(),
        (Step::Linear, _) => tr("onboarding-done-linear").to_owned(),
        _ => tr("onboarding-done-other").to_owned(),
    }
}

/// Ready's title while no agent can start yet.
pub(crate) const ALMOST_READY: Msg = msg("onboarding-almost-ready");

/// What a missing step costs.
pub(crate) fn consequence(consequence: Consequence) -> &'static str {
    match consequence {
        Consequence::Agents => tr("onboarding-consequence-agents"),
        Consequence::PullRequests => tr("onboarding-consequence-pull-requests"),
        Consequence::Issues => tr("onboarding-consequence-issues"),
    }
}

/// The folder prompt's button for Open a folder.
pub(crate) const OPEN_FOLDER_PROMPT: Msg = msg("onboarding-open-folder-prompt");

/// Why onboarding can't connect Linear yet.
pub(crate) const LINEAR_STORE_FIRST: Msg = msg("onboarding-linear-store-first");

#[cfg(test)]
mod tests {
    use super::progress;

    #[test]
    fn the_progress_line_reads_as_words() {
        assert_eq!(progress(2, 3), "Step 2 of 3");
    }
}
