//! The shell's words: the title band, History, the empty and error states
//! (phase 7, Builder A).

use std::path::PathBuf;

use ensemblr_client::StartRefusal;
use ensemblr_core::product::Product;
use gpui::SharedString;

use crate::model::View;
use crate::model::daemon_down::DaemonDown;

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

/// The right panel's tabs, in the strip's order, and the dock's.
pub(crate) const RIGHT_PANEL_TABS: [&str; 4] = ["Agents", "All files", "Changes", "Checks"];
pub(crate) const DOCK_TABS: [&str; 3] = ["Setup", "Run", "Terminal"];

/// The welcome screen's line under the wordmark, with no Project yet.
pub(crate) const WELCOME_FIRST: &str = "Run coding agents side by side, each in its own worktree.";
/// The line with Projects but no Workspace shown.
pub(crate) const WELCOME_AGAIN: &str = "Pick a Workspace in the sidebar, or add another Project.";

/// The failure's action: connect again now.
pub(crate) const RETRY: &str = "Retry";

/// The centre when the daemon can't be reached; the app keeps trying.
pub(crate) const UNREACHABLE: &str = "Can't reach the Ensemblr daemon.";
pub(crate) const UNREACHABLE_NEXT: &str =
    "Ensemblr keeps trying, and waits longer between tries while nothing changes.";

/// The button that copies the path a refusal shows, and what it says once
/// it has.
pub(crate) const COPY_PATH: &str = "Copy path";
pub(crate) const PATH_COPIED: &str = "Copied.";

/// Said once a command is copied.
pub(crate) const COPIED: &str = "Copied";

/// What the no-daemon screen says: what went wrong, what to do, and the
/// path it is about.
pub(crate) struct DownWords {
    pub(crate) what: String,
    pub(crate) next: String,
    pub(crate) path: Option<PathBuf>,
    /// The database the daemon couldn't open, which Recovery help shows.
    pub(crate) store: Option<PathBuf>,
}

/// The local history couldn't be opened: what the screen says.
pub(crate) const HISTORY_UNREADABLE: &str = "Ensemblr can't open its local history.";
pub(crate) const HISTORY_UNREADABLE_NEXT: &str = "Its database file is damaged or can't be \
     read. Recovery help shows the file: move it aside, then retry, and Ensemblr starts a new, \
     empty history. Your repositories and their worktrees stay as they are.";
/// Shows the database file in the file manager.
pub(crate) const RECOVERY_HELP: &str = "Recovery help";
/// The disclosure over the log's last lines.
pub(crate) const DETAILS: &str = "Details";
pub(crate) const HIDE_DETAILS: &str = "Hide details";

/// The database file a stop reason names: "couldn't open the store at
/// /x/store.sqlite3: …".
pub(crate) fn store_path(why: &str) -> Option<PathBuf> {
    let (_, rest) = why.split_once("open the store at ")?;
    let (path, _) = rest.split_once(": ")?;
    Some(PathBuf::from(path))
}

/// The buttons beside Retry when the daemon left a log: open it, and copy
/// what the screen says with the log's end, to paste in a report.
pub(crate) const OPEN_LOG: &str = "Open log";
pub(crate) const COPY_DIAGNOSTICS: &str = "Copy diagnostics";
pub(crate) const DIAGNOSTICS_COPIED: &str = "Copied.";

/// What the daemon said as it stopped, from its log's last error line:
/// "couldn't open the store at …: database disk image is malformed".
pub(crate) fn stop_reason(tail: &[String]) -> Option<String> {
    tail.iter()
        .rev()
        .filter(|line| line.contains("ERROR"))
        .find_map(|line| line.split_once("error=").map(|(_, why)| why.trim()))
        .map(|why| why.trim_matches('"').trim_end_matches('.').to_owned())
        .filter(|why| !why.is_empty())
}

/// The no-daemon screen as text: what it says, the log's path and end.
pub(crate) fn diagnostics(
    words: &DownWords,
    log: Option<&std::path::Path>,
    tail: &[String],
) -> String {
    let log = log.map(|log| format!("Log: {}\n", log.display()));
    let tail = tail.join("\n");
    format!(
        "{}\n{}\n{}{tail}\n",
        words.what,
        words.next,
        log.unwrap_or_default()
    )
}

/// The words for why the daemon can't be reached; `tail`, the log's last
/// lines, names the reason when the daemon stopped without one.
pub(crate) fn down(down: &DaemonDown, tail: &[String]) -> DownWords {
    let words = |what: &str, next: String, path: Option<&PathBuf>| DownWords {
        what: what.to_owned(),
        next,
        path: path.cloned(),
        store: None,
    };
    let history = |store: Option<PathBuf>| DownWords {
        what: HISTORY_UNREADABLE.to_owned(),
        next: HISTORY_UNREADABLE_NEXT.to_owned(),
        path: None,
        store,
    };
    let log_says = "Its log says why. Fix that, then retry.".to_owned();
    match down {
        DaemonDown::NotAnswering => words(UNREACHABLE, UNREACHABLE_NEXT.to_owned(), None),
        DaemonDown::Stopped { log: Some(_) }
            if stop_reason(tail).is_some_and(|why| why.contains("open the store")) =>
        {
            history(stop_reason(tail).as_deref().and_then(store_path))
        }
        DaemonDown::Stopped { log } => words(
            "The Ensemblr daemon stopped as it started.",
            if log.is_some() {
                stop_reason(tail).map_or(log_says, |why| {
                    format!("It said: {why}. Fix that, then retry.")
                })
            } else {
                "Ensemblr couldn't run it. Check that it is installed, then retry.".to_owned()
            },
            log.as_ref(),
        ),
        DaemonDown::Refused {
            refusal,
            place,
            log,
        } => match refusal {
            StartRefusal::ForbiddenPlace => words(
                "The daemon won't use this folder. It belongs to another Ensemblr channel, \
                 to Ensemblr 0.2 or to Concierge.",
                format!(
                    "Quit Ensemblr, set {} to a folder of its own or unset it, then open \
                     Ensemblr again.",
                    Product::built().channel.spec().environment.dirs
                ),
                place.as_ref().or(Some(log)),
            ),
            StartRefusal::SocketOccupied => words(
                "Something that isn't the daemon's socket is where its socket goes.",
                "Move or delete it, then retry.".to_owned(),
                place.as_ref(),
            ),
            StartRefusal::Listen => words(
                "The daemon couldn't listen on its socket.",
                log_says,
                Some(log),
            ),
            StartRefusal::Directory => words(
                "The daemon couldn't prepare one of its folders.",
                "Its log names the folder and the error. Fix that, then retry.".to_owned(),
                Some(log),
            ),
            StartRefusal::Store => history(place.clone()),
            StartRefusal::Watch => words(
                "The daemon couldn't start watching files.",
                log_says,
                Some(log),
            ),
            StartRefusal::Environment => words(
                "The daemon couldn't read one of its environment variables.",
                "Its log names the variable. Fix or unset it, quit Ensemblr and open it \
                 again."
                    .to_owned(),
                Some(log),
            ),
            StartRefusal::Places => words(
                "The daemon couldn't work out where to keep its files.",
                format!(
                    "Check that HOME is set and that {} holds an absolute path, quit \
                     Ensemblr and open it again.",
                    Product::built().channel.spec().environment.dirs
                ),
                None,
            ),
        },
    }
}

/// The centre when the daemon speaks another protocol version.
pub(crate) const INCOMPATIBLE: &str = "The running daemon is from another version of Ensemblr.";
pub(crate) const INCOMPATIBLE_NEXT: &str = "Stop it by running this in a terminal, then retry. Ensemblr starts the daemon that matches it.";

/// The command that stops it. The app can't ask it to stop: it refuses
/// this version's handshake.
pub(crate) const STOP_OLD_DAEMON: &str = "pkill -x ensemblr-daemon";

/// The button that copies that command, and what it says once it has.
pub(crate) const COPY_COMMAND: &str = "Copy command";
pub(crate) const COMMAND_COPIED: &str = "Copied. Run it in a terminal, then retry.";

/// An archived Workspace's changes when it changed nothing.
pub(crate) const NO_CHANGES: &str = "No changes";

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

/// History's title line: how many Workspaces are archived.
pub(crate) fn archived(count: usize) -> String {
    match count {
        1 => "1 archived Workspace".to_owned(),
        count => format!("{count} archived Workspaces"),
    }
}

/// History's title line narrowed to one Project.
pub(crate) fn archived_in(count: usize, project: &str) -> String {
    format!("{} in {project}", archived(count))
}

/// The button that widens History back to every Project.
pub(crate) const EVERY_PROJECT: &str = "Show every Project";

/// History with nothing archived.
pub(crate) const NOTHING_ARCHIVED: &str = "Nothing archived yet";
pub(crate) const NOTHING_ARCHIVED_LINE: &str =
    "An archived Workspace keeps its branch and its work, and comes back from here.";

/// The box over History's rows, with none ticked.
pub(crate) const SELECT_ALL: &str = "Select all";

/// The same box once some are ticked.
pub(crate) fn selected(count: usize) -> String {
    format!("{count} selected")
}

/// The button that deletes the ticked Workspaces, after asking.
pub(crate) fn delete_selected(count: usize) -> String {
    format!("Delete {count}")
}

/// Its dialog's title, for more than one; one alone asks as its row's
/// Delete does.
pub(crate) fn delete_many_title(count: usize) -> String {
    format!("Delete {count} Workspaces?")
}
/// Its body.
pub(crate) const DELETE_MANY_BODY: &str =
    "Their archived work, their worktrees and the branches they made go for good.";

#[cfg(test)]
mod tests {
    use super::{STOP_OLD_DAEMON, changes};

    #[test]
    fn the_stop_command_names_the_daemon_program_the_app_starts() {
        let program = ensemblr_client::daemon_program();
        let name = program.file_name().and_then(|name| name.to_str()).unwrap();
        assert_eq!(STOP_OLD_DAEMON, format!("pkill -x {name}"));
    }

    #[test]
    fn a_stopped_daemon_states_its_last_error_in_plain_words() {
        let tail = [
            "2026-11-07T09:14:02.118Z  INFO ensemblr_daemon: starting version=0.9.5".to_owned(),
            "2026-11-07T09:14:02.140Z ERROR ensemblr_daemon: the daemon stopped \
             error=couldn't bind the control socket: address in use"
                .to_owned(),
        ];
        assert_eq!(
            super::stop_reason(&tail).as_deref(),
            Some("couldn't bind the control socket: address in use")
        );
        assert_eq!(super::stop_reason(&tail[..1]), None);
        let words = super::down(
            &crate::model::daemon_down::DaemonDown::Stopped {
                log: Some("/tmp/daemon.log".into()),
            },
            &tail,
        );
        assert_eq!(
            words.next,
            "It said: couldn't bind the control socket: address in use. Fix that, then retry."
        );
    }

    #[test]
    fn a_store_that_wont_open_reads_as_local_history_with_its_file() {
        let tail = [
            "2026-11-07T09:14:02.140Z ERROR ensemblr_daemon: the daemon stopped \
             error=couldn't open the store at /home/me/store.sqlite3: database disk image is \
             malformed"
                .to_owned(),
        ];
        let words = super::down(
            &crate::model::daemon_down::DaemonDown::Stopped {
                log: Some("/tmp/daemon.log".into()),
            },
            &tail,
        );
        assert_eq!(words.what, super::HISTORY_UNREADABLE);
        assert_eq!(
            words.store.as_deref(),
            Some(std::path::Path::new("/home/me/store.sqlite3"))
        );
    }

    #[test]
    fn a_zero_side_of_the_changes_is_left_out() {
        assert_eq!(changes(9, 412, 38), "+412 −38 · 9 files");
        assert_eq!(changes(1, 188, 0), "+188 · 1 file");
        assert_eq!(changes(2, 0, 7), "−7 · 2 files");
        assert_eq!(changes(0, 0, 0), "No changes yet");
    }
}
