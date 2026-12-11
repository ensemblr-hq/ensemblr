//! The wizard's words (phase 15, Builder C), from the catalogue's
//! `onboarding.ftl`.

use ensemblr_core::setup::{CheckState, Fix};
use ensemblr_lang::Msg;

use crate::model::onboarding::{Consequence, Forges, Start, Step};
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// A step's title; the forge step's names the forge `forges` picked.
pub(crate) fn title(step: Step, forges: Forges) -> String {
    match step {
        Step::Welcome => tr("onboarding-title-welcome").to_owned(),
        Step::Harness => tr("onboarding-title-harness").to_owned(),
        Step::Github => tr_with("onboarding-title-forge", &[forge_arg(forges.forge())]),
        Step::Linear => tr("onboarding-title-linear").to_owned(),
        Step::Ready => tr("onboarding-title-ready").to_owned(),
    }
}

/// The sentence under a step's title; the forge step's names the CLI of the
/// forge `forges` picked.
pub(crate) fn line(step: Step, forges: Forges) -> String {
    match step {
        Step::Welcome => tr("onboarding-line-welcome").to_owned(),
        Step::Harness => tr("onboarding-line-harness").to_owned(),
        Step::Github => tr_with("onboarding-line-forge", &[forge_arg(forges.forge())]),
        Step::Linear => tr("onboarding-line-linear").to_owned(),
        Step::Ready => tr("onboarding-line-ready").to_owned(),
    }
}

/// The forge step's question, over its choice.
pub(crate) const FORGE_LABEL: Msg = msg("onboarding-forge-label");

/// The label of one choice on the forge step.
pub(crate) fn forges_choice(forges: Forges) -> &'static str {
    match forges {
        Forges::Github => tr("onboarding-forge-github"),
        Forges::Gitlab => tr("onboarding-forge-gitlab"),
        Forges::Both => tr("onboarding-forge-both"),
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

/// A start card's title, with GitHub as the forge.
pub(crate) fn start(start: Start) -> String {
    start_for(start, Forges::Github)
}

/// A start card's title; the forge start names the forge `forges` picked.
pub(crate) fn start_for(start: Start, forges: Forges) -> String {
    match start {
        Start::Github => tr_with("onboarding-start-forge", &[forge_arg(forges.forge())]),
        Start::Folder => tr("onboarding-start-folder").to_owned(),
        Start::New => tr("onboarding-start-new").to_owned(),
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
pub(crate) fn perform(start: Option<Start>, forges: Forges) -> String {
    match start {
        Some(Start::Github) => tr_with("onboarding-perform-forge", &[forge_arg(forges.forge())]),
        Some(Start::Folder) => tr("onboarding-perform-folder").to_owned(),
        Some(Start::New) => tr("onboarding-perform-new").to_owned(),
        None => OPEN_ENSEMBLR.get().to_owned(),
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
pub(crate) fn blocked(step: Step, forges: Forges) -> String {
    match step {
        Step::Harness => tr("onboarding-blocked-harness").to_owned(),
        Step::Github => tr_with("onboarding-blocked-forge", &[forge_arg(forges.forge())]),
        Step::Welcome | Step::Linear | Step::Ready => String::new(),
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
pub(crate) fn summary(step: Step, forges: Forges) -> String {
    match step {
        Step::Harness => tr("onboarding-summary-harness").to_owned(),
        Step::Github => tr_with("onboarding-summary-forge", &[forge_arg(forges.forge())]),
        Step::Linear => tr("onboarding-summary-linear").to_owned(),
        Step::Welcome | Step::Ready => String::new(),
    }
}

/// A resolved step, in Ready's summary: `harness` names the agent that is
/// ready.
pub(crate) fn done(step: Step, harness: Option<&str>) -> String {
    match (step, harness) {
        (Step::Harness, Some(harness)) => {
            tr_with("onboarding-done-harness", &[("harness", harness.into())])
        }
        (Step::Github, _) => tr("onboarding-done-forge").to_owned(),
        (Step::Linear, _) => tr("onboarding-done-linear").to_owned(),
        _ => tr("onboarding-done-other").to_owned(),
    }
}

/// Ready's title while no agent can start yet.
pub(crate) const ALMOST_READY: Msg = msg("onboarding-almost-ready");

/// What a missing step costs.
pub(crate) fn consequence(consequence: Consequence, forges: Forges) -> String {
    match consequence {
        Consequence::Agents => tr("onboarding-consequence-agents").to_owned(),
        Consequence::PullRequests => tr_with(
            "onboarding-consequence-pull-requests",
            &[forge_arg(forges.forge())],
        ),
        Consequence::Issues => tr("onboarding-consequence-issues").to_owned(),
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

#[cfg(test)]
mod forge_tests {
    use super::{blocked, consequence, perform, title};
    use crate::model::onboarding::{Consequence, Forges, Start, Step};

    #[test]
    fn the_forge_step_names_the_forge_picked_and_both_read_neutral() {
        assert_eq!(title(Step::Github, Forges::Github), "Set up GitHub");
        assert_eq!(title(Step::Github, Forges::Gitlab), "Set up GitLab");
        assert_eq!(
            title(Step::Github, Forges::Both),
            "Set up GitHub and GitLab"
        );
        assert!(blocked(Step::Github, Forges::Gitlab).contains("glab"));
        assert_eq!(blocked(Step::Linear, Forges::Gitlab), "");
    }

    #[test]
    fn ready_says_merge_requests_for_gitlab_and_names_the_start_for_it() {
        assert_eq!(
            consequence(Consequence::PullRequests, Forges::Gitlab),
            "Merge requests won't work until GitLab is signed in."
        );
        assert_eq!(
            consequence(Consequence::PullRequests, Forges::Github),
            "Pull requests won't work until GitHub is signed in."
        );
        assert_eq!(
            perform(Some(Start::Github), Forges::Gitlab),
            "Open a GitLab Project"
        );
    }
}
