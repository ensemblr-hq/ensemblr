//! The shell's words: the title band, the landing card, History, the empty
//! and error states (phase 7, Builder A).

use ensemblr_client::{SetupState, WorkState};
use ensemblr_core::permission::PermissionMode;
use gpui::SharedString;

use crate::model::View;

/// The product's name, beside its mark when nothing else is named.
pub(crate) const PRODUCT: &str = "Ensemblr";

/// What the breadcrumb calls a view that isn't one Workspace.
pub(crate) const fn view(view: View) -> &'static str {
    match view {
        View::Workspace => "Workspace",
        View::Board => "Board",
        View::History => "History",
        View::Settings(_) => "Settings",
        View::Onboarding => "Setup",
    }
}

/// A disabled command's tooltip: what it is, and why it can't run now.
pub(crate) fn disabled(label: &str, reason: &str) -> SharedString {
    format!("{label}: {reason}").into()
}

/// The Linux title band's menu button.
pub(crate) const MAIN_MENU: &str = "Menu";

/// The right panel's tabs and the dock's, which arrive with phases 10 and
/// 9; until then they show disabled.
pub(crate) const RIGHT_PANEL_TABS: [&str; 3] = ["All files", "Changes", "Checks"];
pub(crate) const DOCK_TABS: [&str; 3] = ["Setup", "Run", "Terminal"];

/// The centre with no Projects.
pub(crate) const NO_PROJECTS: &str = "No projects yet.";
/// Its one action.
pub(crate) const OPEN_PROJECT: &str = "Open project…";

/// The failure's action: connect again now.
pub(crate) const RETRY: &str = "Retry";

/// The landing card's actions.
pub(crate) const COPY_BRANCH: &str = "Copy branch name";
pub(crate) const SHOW_ON_BOARD: &str = "Show on Board";

/// The centre with Projects but nothing selected.
pub(crate) const NOTHING_SELECTED: &str = "Choose a workspace in the sidebar.";

/// The centre when the daemon can't be reached; the app keeps trying.
pub(crate) const UNREACHABLE: &str = "Can't reach the Ensemblr daemon.";
pub(crate) const UNREACHABLE_NEXT: &str = "Ensemblr keeps trying every few seconds.";

/// The centre when the daemon speaks another protocol version.
pub(crate) const INCOMPATIBLE: &str = "The running daemon is from another version of Ensemblr.";
pub(crate) const INCOMPATIBLE_NEXT: &str = "Quit Ensemblr and stop its daemon, then open it again.";

/// The landing card's rows.
pub(crate) const CHANGES: &str = "Changes";
pub(crate) const SETUP: &str = "Setup";
pub(crate) const AGENTS: &str = "Agents";
pub(crate) const PERMISSION: &str = "Permissions";

/// Where the branch came from: cut from `base`, or adopted.
pub(crate) fn branch_source(adopted: bool, base: Option<&str>) -> String {
    match (adopted, base) {
        (true, Some(base)) => format!("adopted, merges into {base}"),
        (true, None) => "adopted".to_owned(),
        (false, Some(base)) => format!("from {base}"),
        (false, None) => "new branch".to_owned(),
    }
}

/// A Workspace's changes against its Base branch: `+412 −38 · 9 files`,
/// leaving out a side that is zero.
pub(crate) fn changes(files: u32, added: u64, removed: u64) -> String {
    if files == 0 {
        return "No changes yet".to_owned();
    }
    let lines = match (added, removed) {
        (0, 0) => String::new(),
        (added, 0) => format!("+{added} · "),
        (0, removed) => format!("−{removed} · "),
        (added, removed) => format!("+{added} −{removed} · "),
    };
    let noun = if files == 1 { "file" } else { "files" };
    format!("{lines}{files} {noun}")
}

/// How far the branch is from its Base branch.
pub(crate) fn distance(ahead: u32, behind: u32, base: &str) -> Option<String> {
    let commits = |count: u32| if count == 1 { "commit" } else { "commits" };
    match (ahead, behind) {
        (0, 0) => None,
        (ahead, 0) => Some(format!("{ahead} {} ahead of {base}", commits(ahead))),
        (0, behind) => Some(format!("{behind} {} behind {base}", commits(behind))),
        (ahead, behind) => Some(format!("{ahead} ahead, {behind} behind {base}")),
    }
}

/// Changes the daemon hasn't worked out yet.
pub(crate) const CHANGES_UNKNOWN: &str = "Not worked out yet";

/// Where the setup script stands.
pub(crate) fn setup(setup: SetupState) -> String {
    match setup {
        SetupState::NotConfigured => "No setup script".to_owned(),
        SetupState::NotRun => "Not run yet".to_owned(),
        SetupState::Running => "Running".to_owned(),
        SetupState::Succeeded => "Succeeded".to_owned(),
        SetupState::Skipped => "Up to date".to_owned(),
        SetupState::Failed {
            status: Some(status),
        } => format!("Failed with exit status {status}"),
        SetupState::Failed { status: None } => "Failed".to_owned(),
    }
}

/// What is happening to a Workspace, when it isn't simply ready.
pub(crate) const fn work_state(state: WorkState) -> Option<&'static str> {
    match state {
        WorkState::Ready => None,
        WorkState::Creating => Some("Creating its worktree"),
        WorkState::Archiving => Some("Archiving"),
        WorkState::Restoring => Some("Restoring"),
        WorkState::Deleting => Some("Deleting"),
        WorkState::Missing => Some("Worktree missing"),
    }
}

/// A Workspace's Sessions: how many, and how many run.
pub(crate) fn agents(sessions: usize, running: u32) -> String {
    match (sessions, running) {
        (0, _) => "None yet".to_owned(),
        (1, 0) => "1 session".to_owned(),
        (sessions, 0) => format!("{sessions} sessions"),
        (1, _) => "1 session, running".to_owned(),
        (sessions, running) => format!("{sessions} sessions, {running} running"),
    }
}

/// The last line when no agent has said anything.
pub(crate) const NO_LAST_LINE: &str = "No agent has worked here yet.";

/// The Permission mode the agents run in.
pub(crate) const fn permission(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::WorkspaceTrusted => "Free inside the workspace, ask outside it",
        PermissionMode::ApprovalRequired => "Ask before every write",
        PermissionMode::ReadOnly => "Read only",
    }
}

/// History's title line: how many Workspaces are archived.
pub(crate) fn archived(count: usize) -> String {
    match count {
        1 => "1 archived workspace".to_owned(),
        count => format!("{count} archived workspaces"),
    }
}

/// History with nothing archived.
pub(crate) const NOTHING_ARCHIVED: &str = "Nothing archived yet. An archived workspace keeps its branch and its work, and comes back from here.";

#[cfg(test)]
mod tests {
    use super::{agents, branch_source, changes, distance};

    #[test]
    fn a_zero_side_of_the_changes_is_left_out() {
        assert_eq!(changes(9, 412, 38), "+412 −38 · 9 files");
        assert_eq!(changes(1, 188, 0), "+188 · 1 file");
        assert_eq!(changes(2, 0, 7), "−7 · 2 files");
        assert_eq!(changes(0, 0, 0), "No changes yet");
    }

    #[test]
    fn distance_names_its_base() {
        assert_eq!(distance(0, 0, "main"), None);
        assert_eq!(distance(1, 0, "main").unwrap(), "1 commit ahead of main");
        assert_eq!(distance(3, 2, "main").unwrap(), "3 ahead, 2 behind main");
    }

    #[test]
    fn agents_and_branches_read_as_sentences() {
        assert_eq!(agents(0, 0), "None yet");
        assert_eq!(agents(3, 1), "3 sessions, 1 running");
        assert_eq!(branch_source(false, Some("main")), "from main");
        assert_eq!(branch_source(true, None), "adopted");
    }
}
