//! The wizard's words (phase 15, Builder C).

use ensemblr_core::setup::{CheckProblem, CheckState, Fix, HarnessProblem};

use crate::model::onboarding::{Consequence, Start, Step};

/// A step's title.
pub(crate) const fn title(step: Step) -> &'static str {
    match step {
        Step::Welcome => "Welcome to Ensemblr",
        Step::Harness => "Choose an agent",
        Step::Github => "Sign in to GitHub",
        Step::Linear => "Connect Linear",
        Step::Ready => "Ready to start",
    }
}

/// The sentence under a step's title.
pub(crate) const fn line(step: Step) -> &'static str {
    match step {
        Step::Welcome => "Each agent works in a workspace of its own. How do you want to start?",
        Step::Harness => {
            "Ensemblr drives the agent programs you already use. One installed and signed in \
             is enough."
        }
        Step::Github => {
            "Ensemblr uses gh to clone your repositories and open pull requests from a \
             workspace."
        }
        Step::Linear => "Optional. Agents can read the issue they work on and move it along.",
        Step::Ready => "Here is what is set up. You can change any of it later in Settings.",
    }
}

/// The progress line on a gated step: "Step 2 of 3".
pub(crate) fn progress(number: usize, of: usize) -> String {
    format!("Step {number} of {of}")
}

/// Ready's tally, over its summary: how many gated steps are ready.
pub(crate) fn ready_tally(resolved: usize, of: usize) -> String {
    format!("{resolved} of {of} ready")
}

/// A start card's title.
pub(crate) const fn start(start: Start) -> &'static str {
    match start {
        Start::Github => "Open a GitHub project",
        Start::Folder => "Open a project",
        Start::New => "Quick start",
    }
}

/// The line under a start card's title.
pub(crate) const fn start_line(start: Start) -> &'static str {
    match start {
        Start::Github => "Clone one of your repositories, or any by its URL.",
        Start::Folder => "A checkout already on this computer, used where it is.",
        Start::New => "A new private repository, created for you.",
    }
}

/// Ready's primary for the start picked; `None` finishes without one.
pub(crate) const fn perform(start: Option<Start>) -> &'static str {
    match start {
        Some(Start::Github) => "Open a GitHub project…",
        Some(Start::Folder) => "Open a folder…",
        Some(Start::New) => "Create a project…",
        None => OPEN_ENSEMBLR,
    }
}

/// Finishes the wizard without a start.
pub(crate) const OPEN_ENSEMBLR: &str = "Open Ensemblr";

/// The footer's buttons.
pub(crate) const BACK: &str = "Back";
/// Defers a step.
pub(crate) const LATER: &str = "Do this later";
/// Runs the checks again.
pub(crate) const CHECK_AGAIN: &str = "Check again";
/// Goes on.
pub(crate) const CONTINUE: &str = "Continue";
/// Welcome without a pick: the setup steps go on.
pub(crate) const DECIDE_LATER: &str = "Continue without picking";
/// Finishes the wizard at once, leaving every step.
pub(crate) const SKIP: &str = "Skip setup";

/// Why Continue is off on a gated step.
pub(crate) const fn blocked(step: Step) -> &'static str {
    match step {
        Step::Harness => "Get one agent ready first, or do this later.",
        Step::Github => "Sign in to GitHub first, or do this later.",
        Step::Welcome | Step::Linear | Step::Ready => "",
    }
}

/// Why Continue is off on Welcome.
pub(crate) const PICK_FIRST: &str = "Pick how to start, or continue without picking.";

/// A Harness card's pill: what its check says.
pub(crate) const fn state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Pending => "Not checked yet",
        CheckState::Running => "Checking…",
        CheckState::Passed => "Ready",
        CheckState::Warning(problem) | CheckState::Failed(problem) => problem_word(problem),
    }
}

/// The pill of a Harness that isn't needed because another is ready.
pub(crate) const OPTIONAL: &str = "Optional";

/// A check's problem in a pill's few words.
const fn problem_word(problem: &CheckProblem) -> &'static str {
    match problem {
        CheckProblem::Harness { problem } => match problem {
            HarnessProblem::NotInstalled => "Not installed",
            HarnessProblem::NotExecutable { .. } => "Can't be run",
            HarnessProblem::VersionUnreadable => "Version unknown",
            HarnessProblem::NotSignedIn => "Not signed in",
            HarnessProblem::NoModels => "No models",
            HarnessProblem::ProbeTimedOut => "Didn't answer",
            HarnessProblem::Untested { .. } => crate::strings::setup::UNTESTED,
        },
        CheckProblem::GhMissing => "Not installed",
        CheckProblem::GhSignedOut => "Not signed in",
        CheckProblem::LinearNotConnected => "Not connected",
        CheckProblem::LinearReconnect { .. } => "Needs signing in again",
        CheckProblem::TimedOut => "Didn't answer",
        CheckProblem::Exited { .. } => "Failed",
        _ => "Needs attention",
    }
}

/// What a Harness card says when its program isn't there.
pub(crate) const NO_PROGRAM: &str = "Not found on PATH";

/// A fix's button.
pub(crate) const fn fix(fix: &Fix) -> &'static str {
    match fix {
        Fix::Copy { .. } => "Copy",
        Fix::OpenUrl { .. } => "Open guide",
        Fix::OpenPane { .. } | Fix::ChooseExecutable { .. } | Fix::ChooseRoot => "Open settings",
        Fix::OpenFile { .. } => "Open file",
    }
}

/// Linear's row on its step.
pub(crate) const LINEAR: &str = "Linear";
/// What a disconnected Linear row says.
pub(crate) const LINEAR_LATER: &str = "Connect now, or do it later in Settings.";
/// Linear, connected.
pub(crate) const CONNECTED: &str = "Connected";
/// Linear, not connected.
pub(crate) const NOT_CONNECTED: &str = "Not connected";

/// A gated step's name in Ready's summary.
pub(crate) const fn summary(step: Step) -> &'static str {
    match step {
        Step::Harness => "An agent",
        Step::Github => "GitHub",
        Step::Linear => "Linear",
        Step::Welcome | Step::Ready => "",
    }
}

/// A resolved step, in Ready's summary: `harness` names the agent that is
/// ready.
pub(crate) fn done(step: Step, harness: Option<&str>) -> String {
    match (step, harness) {
        (Step::Harness, Some(harness)) => format!("{harness} is ready."),
        (Step::Github, _) => "Signed in.".to_owned(),
        (Step::Linear, _) => "Connected.".to_owned(),
        _ => "Set up.".to_owned(),
    }
}

/// Ready's title while no agent can start yet.
pub(crate) const ALMOST_READY: &str = "Almost ready";

/// What a missing step costs.
pub(crate) const fn consequence(consequence: Consequence) -> &'static str {
    match consequence {
        Consequence::Agents => "No agent can start until one is installed and signed in.",
        Consequence::PullRequests => "Pull requests won't work until GitHub is signed in.",
        Consequence::Issues => "Workspaces won't link to Linear issues.",
    }
}

/// The folder prompt's button for Open a folder….
pub(crate) const OPEN_FOLDER_PROMPT: &str = "Open";

/// Why onboarding can't connect Linear yet.
pub(crate) const LINEAR_STORE_FIRST: &str =
    "Choose a secret store in Settings before connecting Linear.";

#[cfg(test)]
mod tests {
    use super::progress;

    #[test]
    fn the_progress_line_reads_as_words() {
        assert_eq!(progress(2, 3), "Step 2 of 3");
    }
}
