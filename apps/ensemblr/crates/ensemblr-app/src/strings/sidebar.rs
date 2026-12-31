//! The sidebar's words: the nav, the rows' accessible names, the footer's
//! health phrases, and the dialogs its rows open (phase 7, Builder B).

use ensemblr_core::HarnessId;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::forge::Forge;

use crate::model::health::{Line, Phrase, Problem};
use crate::model::workspace_mark::{Git, WorkspaceMark};
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The raised button at the top, and its menu's other two ways to add a
/// Project (Open project… is [`OPEN_PROJECT`]).
pub(crate) const NEW_PROJECT: Msg = msg("sidebar-new-project");
/// The menu row that opens a repository from any forge or git address.
pub(crate) const OPEN_HOSTED_PROJECT: Msg = msg("sidebar-open-hosted-project");
pub(crate) const QUICK_START: Msg = msg("sidebar-quick-start");
/// The search button's tooltip.
pub(crate) const SEARCH: Msg = msg("sidebar-search");
/// The filter field's placeholder.
pub(crate) const FILTER_PLACEHOLDER: Msg = msg("sidebar-filter-placeholder");
/// The nav's rows.
pub(crate) const BOARD: Msg = msg("sidebar-board");
/// History.
pub(crate) const HISTORY: Msg = msg("sidebar-history");
/// The Issues view, while a Linear account is connected.
pub(crate) const ISSUES: Msg = msg("sidebar-issues");
/// Needs you.
pub(crate) const NEEDS_YOU: Msg = msg("sidebar-needs-you");
/// The pinned group's header.
pub(crate) const PINNED: Msg = msg("sidebar-pinned");
/// The Projects' header, below the pinned group.
pub(crate) const PROJECTS: Msg = msg("sidebar-projects");
/// A Project header's + button's tooltip, naming the Project it adds to.
pub(crate) fn new_in(project: &str) -> String {
    tr_with("sidebar-new-in", &[("project", project.into())])
}
/// A row's menu button.
pub(crate) const ROW_MENU: Msg = msg("sidebar-row-menu");
/// The empty sidebar.
pub(crate) const NO_PROJECTS: Msg = msg("sidebar-no-projects");
/// Its action.
pub(crate) const OPEN_PROJECT: Msg = msg("sidebar-open-project");
/// New project's menu item that opens a folder.
pub(crate) const OPEN_PROJECT_ITEM: Msg = msg("sidebar-open-project-item");
/// The folder picker's button.
pub(crate) const OPEN_PROJECT_PROMPT: Msg = msg("sidebar-open-project-prompt");
/// A filter that matches nothing.
pub(crate) const NO_MATCHES: Msg = msg("sidebar-no-matches");
/// The footer's help button.
pub(crate) const SHORTCUTS: Msg = msg("sidebar-shortcuts");

/// The rename dialog.
pub(crate) const RENAME_TITLE: Msg = msg("sidebar-rename-title");
/// Its button.
pub(crate) const RENAME: Msg = msg("sidebar-rename");
/// Its note: what follows the name.
pub(crate) const RENAME_NOTE: Msg = msg("sidebar-rename-note");

/// The archive dialog's title.
pub(crate) fn archive_title(name: &str) -> String {
    tr_with("sidebar-archive-title", &[("name", name.into())])
}
/// Its body.
pub(crate) const ARCHIVE_BODY: Msg = msg("sidebar-archive-body");
/// Its button.
pub(crate) const ARCHIVE: Msg = msg("sidebar-archive");
/// The delete dialog's title.
pub(crate) fn delete_title(name: &str) -> String {
    tr_with("sidebar-delete-title", &[("name", name.into())])
}
/// Its body.
pub(crate) const DELETE_BODY: Msg = msg("sidebar-delete-body");
/// Its button.
pub(crate) const DELETE: Msg = msg("sidebar-delete");

/// A Harness's name.
pub(crate) fn harness(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => tr("sidebar-harness-claude-code"),
        HarnessId::Codex => tr("sidebar-harness-codex"),
        HarnessId::Pi => tr("sidebar-harness-pi"),
        HarnessId::Muse => tr("sidebar-harness-muse"),
        HarnessId::Fake => tr("sidebar-harness-fake"),
    }
}

/// Returns what `mark` says to a screen reader and in its tooltip.
pub(crate) fn mark_name(mark: &Mark) -> &'static str {
    match mark {
        Mark::Idle => tr("sidebar-mark-name-idle"),
        Mark::Working => tr("sidebar-mark-name-working"),
        Mark::NeedsYou { why } => match why {
            NeedsYou::Approval => tr("sidebar-mark-name-needs-approval"),
            NeedsYou::Question => tr("sidebar-mark-name-needs-answer"),
            NeedsYou::Password => tr("sidebar-mark-name-needs-password"),
            NeedsYou::Plan => tr("sidebar-mark-name-needs-review"),
            NeedsYou::Notification => tr("sidebar-mark-name-needs-notification"),
        },
        Mark::Failed { failure } => super::chat::problems::mark(*failure),
        Mark::Finished => tr("sidebar-mark-name-finished"),
    }
}

/// A Workspace mark's tooltip for a failed Session: its `session`'s name
/// ahead of what `said` says.
pub(crate) fn session_failed(session: &str, said: &str) -> String {
    tr_with(
        "sidebar-session-failed",
        &[("session", session.into()), ("said", said.into())],
    )
}

/// What a Workspace's mark says in its tooltip and to a screen reader:
/// its agents' state, or where its pull request stands.
pub(crate) fn workspace_mark_name(
    mark: WorkspaceMark,
    number: Option<u64>,
    forge: Option<Forge>,
) -> String {
    match mark {
        WorkspaceMark::Agent(mark) => mark_name(&mark).to_owned(),
        WorkspaceMark::Git(git) => git_name(git, number, forge),
    }
}

/// Where a Workspace's branch and its pull request or merge request stand,
/// in words.
fn git_name(git: Git, number: Option<u64>, forge: Option<Forge>) -> String {
    let pr = number.map_or_else(
        || tr_with("sidebar-git-name-pull-request", &[forge_arg(forge)]),
        |number| {
            tr_with(
                "sidebar-git-name-number",
                &[forge_arg(forge), ("number", number.into())],
            )
        },
    );
    match git {
        Git::Branch => tr_with("sidebar-git-name-branch", &[forge_arg(forge)]),
        Git::Draft => tr_with("sidebar-git-name-draft", &[("pr", pr.into())]),
        Git::Open => tr_with("sidebar-git-name-open", &[("pr", pr.into())]),
        Git::Checking => tr_with("sidebar-git-name-checking", &[("pr", pr.into())]),
        Git::Failing => tr_with("sidebar-git-name-failing", &[("pr", pr.into())]),
        Git::Conflicting => tr_with("sidebar-git-name-conflicting", &[("pr", pr.into())]),
        Git::Ready => tr_with("sidebar-git-name-ready", &[("pr", pr.into())]),
        Git::Merged => tr_with("sidebar-git-name-merged", &[("pr", pr.into())]),
        Git::Closed => tr_with("sidebar-git-name-closed", &[("pr", pr.into())]),
        Git::Done => tr("sidebar-git-name-done").to_owned(),
    }
}

/// The footer's phrase and each popover line's.
pub(crate) fn health(phrase: Phrase) -> String {
    match phrase {
        Phrase::Ready => tr("sidebar-health-ready").to_owned(),
        Phrase::Checking => tr("sidebar-health-checking").to_owned(),
        Phrase::Connecting => tr("sidebar-health-connecting").to_owned(),
        Phrase::Unreachable => tr("sidebar-health-unreachable").to_owned(),
        Phrase::Incompatible => tr("sidebar-health-incompatible").to_owned(),
        Phrase::NoAgent => tr("sidebar-health-no-agent").to_owned(),
        Phrase::Harness(which, problem) => health_harness(which, problem),
        Phrase::Setup(check) => tr_with(
            "sidebar-health-setup",
            &[("setup", crate::strings::setup::name(check).into())],
        ),
    }
}

/// The footer's phrase for `which` with `problem`.
fn health_harness(which: HarnessId, problem: Problem) -> String {
    let args = [("harness", harness(which).into())];
    match problem {
        Problem::NotInstalled => tr_with("sidebar-health-harness-not-installed", &args),
        Problem::NotExecutable => tr_with("sidebar-health-harness-not-executable", &args),
        Problem::VersionUnreadable => tr_with("sidebar-health-harness-version-unreadable", &args),
        Problem::TooOld => tr_with("sidebar-health-harness-too-old", &args),
        Problem::NotSignedIn => tr_with("sidebar-health-harness-not-signed-in", &args),
        Problem::NoModels => tr_with("sidebar-health-harness-no-models", &args),
        Problem::TimedOut => tr_with("sidebar-health-harness-timed-out", &args),
        Problem::ModelsUnreadable => tr_with("sidebar-health-harness-models-unreadable", &args),
    }
}

/// What a popover line is about.
pub(crate) fn line(line: Line) -> &'static str {
    match line {
        Line::Daemon => tr("sidebar-line-daemon"),
        Line::Harness(which) => harness(which),
    }
}

/// A popover line's state, after its subject.
pub(crate) fn line_state(phrase: Phrase) -> String {
    match phrase {
        Phrase::Ready => tr("sidebar-line-state-ready").to_owned(),
        Phrase::Checking => tr("sidebar-line-state-checking").to_owned(),
        Phrase::Connecting => tr("sidebar-line-state-connecting").to_owned(),
        Phrase::Unreachable => tr("sidebar-line-state-unreachable").to_owned(),
        Phrase::Incompatible => tr("sidebar-line-state-incompatible").to_owned(),
        Phrase::NoAgent => tr("sidebar-line-state-no-agent").to_owned(),
        Phrase::Setup(_) => tr("sidebar-line-state-setup").to_owned(),
        Phrase::Harness(_, Problem::NotInstalled) => {
            tr("sidebar-line-state-not-installed").to_owned()
        }
        Phrase::Harness(_, Problem::NotExecutable) => {
            tr("sidebar-line-state-not-executable").to_owned()
        }
        Phrase::Harness(_, Problem::VersionUnreadable) => {
            tr("sidebar-line-state-version-unreadable").to_owned()
        }
        Phrase::Harness(_, Problem::TooOld) => tr("sidebar-line-state-too-old").to_owned(),
        Phrase::Harness(_, Problem::NotSignedIn) => {
            tr("sidebar-line-state-not-signed-in").to_owned()
        }
        Phrase::Harness(_, Problem::NoModels) => tr("sidebar-line-state-no-models").to_owned(),
        Phrase::Harness(_, Problem::TimedOut) => tr("sidebar-line-state-timed-out").to_owned(),
        Phrase::Harness(_, Problem::ModelsUnreadable) => {
            tr("sidebar-line-state-models-unreadable").to_owned()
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
            } => tr_with(
                "sidebar-running-script-port",
                &[("script", script.into()), ("port", (*port).into())],
            ),
            ensemblr_client::Running::RunScript { script, port: None } => {
                tr_with("sidebar-running-script", &[("script", script.into())])
            }
            ensemblr_client::Running::Shell { ordinal, command } => {
                let shell =
                    crate::strings::terminals::tab(&crate::model::dock::Label::Shell(*ordinal));
                tr_with(
                    "sidebar-running-shell",
                    &[("command", command.into()), ("shell", shell.into())],
                )
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod forge_tests {
    use ensemblr_core::forge::Forge;

    use super::git_name;
    use crate::model::workspace_mark::Git;

    #[test]
    fn a_gitlab_workspace_names_its_merge_request() {
        assert_eq!(
            git_name(Git::Open, Some(4), Some(Forge::Gitlab)),
            "Merge request !4 open"
        );
        assert_eq!(
            git_name(Git::Branch, None, Some(Forge::Gitlab)),
            "No merge request yet"
        );
    }

    #[test]
    fn github_and_an_unknown_forge_say_pull_request() {
        assert_eq!(
            git_name(Git::Open, Some(4), Some(Forge::Github)),
            "Pull request #4 open"
        );
        assert_eq!(git_name(Git::Draft, None, None), "Pull request · draft");
        assert_eq!(git_name(Git::Branch, None, None), "No pull request yet");
    }
}
