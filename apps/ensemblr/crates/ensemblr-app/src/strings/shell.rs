//! The shell's words: the title band, History, the empty and error states
//! (phase 7, Builder A).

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
        View::Linear => "Linear",
        View::Cutover => "Cutover",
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

/// The welcome screen's line under the wordmark, with no Project yet.
pub(crate) const WELCOME_FIRST: &str = "Run coding agents side by side, each in its own worktree.";
/// The line with Projects but no Workspace shown.
pub(crate) const WELCOME_AGAIN: &str = "Pick a workspace in the sidebar, or add another project.";

/// The failure's action: connect again now.
pub(crate) const RETRY: &str = "Retry";

/// The centre when the daemon can't be reached; the app keeps trying.
pub(crate) const UNREACHABLE: &str = "Can't reach the Ensemblr daemon.";
pub(crate) const UNREACHABLE_NEXT: &str = "Ensemblr keeps trying every few seconds.";

/// The centre when the daemon speaks another protocol version.
pub(crate) const INCOMPATIBLE: &str = "The running daemon is from another version of Ensemblr.";
pub(crate) const INCOMPATIBLE_NEXT: &str = "Quit Ensemblr and stop its daemon, then open it again.";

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

/// History's title line narrowed to one Project.
pub(crate) fn archived_in(count: usize, project: &str) -> String {
    format!("{} in {project}", archived(count))
}

/// The button that widens History back to every Project.
pub(crate) const EVERY_PROJECT: &str = "Show every project";

/// History with nothing archived.
pub(crate) const NOTHING_ARCHIVED: &str = "Nothing archived yet. An archived workspace keeps its branch and its work, and comes back from here.";

#[cfg(test)]
mod tests {
    use super::changes;

    #[test]
    fn a_zero_side_of_the_changes_is_left_out() {
        assert_eq!(changes(9, 412, 38), "+412 −38 · 9 files");
        assert_eq!(changes(1, 188, 0), "+188 · 1 file");
        assert_eq!(changes(2, 0, 7), "−7 · 2 files");
        assert_eq!(changes(0, 0, 0), "No changes yet");
    }
}
