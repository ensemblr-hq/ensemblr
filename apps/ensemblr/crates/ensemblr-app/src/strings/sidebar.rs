//! The sidebar's words: the nav, the rows' accessible names, the footer's
//! health phrases, and the dialogs its rows open (phase 7, Builder B).

use ensemblr_core::HarnessId;
use ensemblr_core::timeline::TurnFailure;

use crate::model::health::{Line, Phrase, Problem};
use crate::model::status::{self, MarkName};
use crate::model::workspace_mark::{Git, WorkspaceMark};

/// The raised button at the top, and its menu's other two ways to add a
/// Project (Open project… is [`OPEN_PROJECT`]).
pub(crate) const NEW_PROJECT: &str = "New Project";
pub(crate) const OPEN_GITHUB_PROJECT: &str = "Open GitHub Project…";
pub(crate) const QUICK_START: &str = "Quick Start…";
/// The search button's tooltip.
pub(crate) const SEARCH: &str = "Search Projects and Workspaces";
/// The filter field's placeholder.
pub(crate) const FILTER_PLACEHOLDER: &str = "Filter Projects and Workspaces";
/// The nav's rows.
pub(crate) const BOARD: &str = "Board";
/// History.
pub(crate) const HISTORY: &str = "History";
/// The Issues view, while a Linear account is connected.
pub(crate) const LINEAR: &str = "Linear";
/// Needs you.
pub(crate) const NEEDS_YOU: &str = "Needs you";
/// The pinned group's header.
pub(crate) const PINNED: &str = "Pinned";
/// The Projects' header, below the pinned group.
pub(crate) const PROJECTS: &str = "Projects";
/// A Project header's + button's tooltip, naming the Project it adds to.
pub(crate) fn new_in(project: &str) -> String {
    format!("New Workspace in {project}")
}
/// A row's menu button.
pub(crate) const ROW_MENU: &str = "More";
/// The empty sidebar.
pub(crate) const NO_PROJECTS: &str = "No Projects yet.";
/// Its action.
pub(crate) const OPEN_PROJECT: &str = "Open Project";
/// New project's menu item that opens a folder.
pub(crate) const OPEN_PROJECT_ITEM: &str = "Open Project…";
/// The folder picker's button.
pub(crate) const OPEN_PROJECT_PROMPT: &str = "Open";
/// A filter that matches nothing.
pub(crate) const NO_MATCHES: &str = "No Projects or Workspaces match.";
/// The footer's help button.
pub(crate) const SHORTCUTS: &str = "Keyboard shortcuts";

/// The rename dialog.
pub(crate) const RENAME_TITLE: &str = "Rename Workspace";
/// Its button.
pub(crate) const RENAME: &str = "Rename";
/// Its note: what follows the name.
pub(crate) const RENAME_NOTE: &str = "A branch this Workspace made follows the new name.";

/// The archive dialog's title.
pub(crate) fn archive_title(name: &str) -> String {
    format!("Archive {name}?")
}
/// Its body.
pub(crate) const ARCHIVE_BODY: &str = "Its worktree is removed; History keeps its work to restore.";
/// Its button.
pub(crate) const ARCHIVE: &str = "Archive";
/// The delete dialog's title.
pub(crate) fn delete_title(name: &str) -> String {
    format!("Delete {name}?")
}
/// Its body.
pub(crate) const DELETE_BODY: &str =
    "Its archived work, its worktree and the branch it made go for good.";
/// Its button.
pub(crate) const DELETE: &str = "Delete";
/// Cancel, in every dialog.
pub(crate) const CANCEL: &str = "Cancel";

/// A Harness's name.
pub(crate) const fn harness(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "Claude Code",
        HarnessId::Codex => "Codex",
        HarnessId::Pi => "Pi",
        HarnessId::Fake => "The test agent",
    }
}

/// What a mark says to a screen reader and in its tooltip.
pub(crate) const fn mark_name(name: MarkName) -> &'static str {
    match name {
        MarkName::Idle => "Idle",
        MarkName::Working => "Working",
        MarkName::NeedsApproval => "Needs you: approval",
        MarkName::NeedsAnswer => "Needs you: a question",
        MarkName::NeedsPassword => "Needs you: a password",
        MarkName::NeedsReview => "Needs you: a plan to review",
        MarkName::Failed(failure) => failed(failure),
        MarkName::Finished => "Finished, unread",
    }
}

/// Why the last turn failed, as a mark says it.
const fn failed(failure: TurnFailure) -> &'static str {
    match failure {
        TurnFailure::RateLimit { .. } => "Failed: rate limited",
        TurnFailure::Refusal => "Failed: the model refused",
        TurnFailure::Crash { .. } => "Failed: the agent crashed",
        TurnFailure::Disconnected => "Failed: lost its connection",
        TurnFailure::Billing => "Failed: billing",
        TurnFailure::Interrupted => "Stopped",
        TurnFailure::NotSignedIn => "Failed: not signed in",
        TurnFailure::Other
        | TurnFailure::AccountBlocked
        | TurnFailure::ProviderUnavailable
        | TurnFailure::InvalidRequest
        | TurnFailure::ModelUnavailable
        | TurnFailure::ContextFull
        | TurnFailure::LimitReached { .. }
        | TurnFailure::Cancelled { .. } => "Failed",
    }
}

/// What a Workspace's mark says in its tooltip and to a screen reader:
/// its agents' state, or where its pull request stands.
pub(crate) fn workspace_mark_name(mark: WorkspaceMark, number: Option<u64>) -> String {
    match mark {
        WorkspaceMark::Agent(mark) => mark_name(status::name(&mark)).to_owned(),
        WorkspaceMark::Git(git) => git_name(git, number),
    }
}

/// Where a Workspace's branch and pull request stand, in words.
fn git_name(git: Git, number: Option<u64>) -> String {
    let pr = number.map_or_else(
        || "Pull request".to_owned(),
        |number| format!("Pull request #{number}"),
    );
    match git {
        Git::Branch => "No pull request yet".to_owned(),
        Git::Draft => format!("{pr} · draft"),
        Git::Open => format!("{pr} open"),
        Git::Checking => format!("{pr} open · checks running"),
        Git::Failing => format!("{pr} open · checks failing"),
        Git::Conflicting => format!("{pr} open · conflicts with its base"),
        Git::Ready => format!("{pr} open · ready to merge"),
        Git::Merged => format!("{pr} merged"),
        Git::Closed => format!("{pr} closed"),
        Git::Done => "Archived".to_owned(),
    }
}

/// The footer's phrase and each popover line's.
pub(crate) fn health(phrase: Phrase) -> String {
    match phrase {
        Phrase::Ready => "Ready".to_owned(),
        Phrase::Checking => "Checking agents".to_owned(),
        Phrase::Connecting => "Connecting".to_owned(),
        Phrase::Unreachable => "Daemon not running".to_owned(),
        Phrase::Incompatible => "Daemon needs a restart".to_owned(),
        Phrase::NoAgent => "No agent installed".to_owned(),
        Phrase::Harness(which, problem) => format!("{} {}", harness(which), problem_words(problem)),
        Phrase::Setup(check) => format!("{} needs fixing", crate::strings::setup::name(check)),
    }
}

/// A Harness's problem, after its name.
const fn problem_words(problem: Problem) -> &'static str {
    match problem {
        Problem::NotInstalled => "not installed",
        Problem::NotExecutable => "can't run",
        Problem::VersionUnreadable => "gave no version",
        Problem::NotSignedIn => "not signed in",
        Problem::NoModels => "offers no model",
        Problem::TimedOut => "didn't answer",
    }
}

/// What a popover line is about.
pub(crate) const fn line(line: Line) -> &'static str {
    match line {
        Line::Daemon => "Daemon",
        Line::Harness(which) => harness(which),
    }
}

/// A popover line's state, after its subject.
pub(crate) fn line_state(phrase: Phrase) -> String {
    match phrase {
        Phrase::Ready => "Ready".to_owned(),
        Phrase::Checking => "Checking".to_owned(),
        Phrase::Connecting => "Connecting".to_owned(),
        Phrase::Unreachable => "Not running".to_owned(),
        Phrase::Incompatible => "Another version".to_owned(),
        Phrase::NoAgent => "None installed".to_owned(),
        Phrase::Setup(_) => "Needs fixing".to_owned(),
        Phrase::Harness(_, problem) => {
            let words = problem_words(problem);
            let mut first = words.chars();
            first
                .next()
                .map(|letter| letter.to_uppercase().chain(first).collect())
                .unwrap_or_default()
        }
    }
}

/// What runs in a Workspace's dock, one line each, for the glyph on its
/// row: "dev runs on :3000", "bun runs in Terminal 2".
pub(crate) fn running(running: &[ensemblr_client::Running]) -> String {
    running
        .iter()
        .map(|program| match program {
            ensemblr_client::Running::RunScript {
                script,
                port: Some(port),
            } => format!("{script} runs on :{port}"),
            ensemblr_client::Running::RunScript { script, port: None } => {
                format!("{script} runs")
            }
            ensemblr_client::Running::Shell { ordinal, command } => {
                let shell =
                    crate::strings::terminals::tab(&crate::model::dock::Label::Shell(*ordinal));
                format!("{command} runs in {shell}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
