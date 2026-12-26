//! The shell's words: the title band, History, the empty and error states
//! (phase 7, Builder A).

use std::path::PathBuf;

use ensemblr_client::StartRefusal;
use ensemblr_core::product::Product;
use gpui::SharedString;

use crate::model::View;
use crate::model::daemon_down::DaemonDown;
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The product's name, beside its mark when nothing else is named.
pub(crate) const PRODUCT: Msg = msg("shell-product");

/// What the breadcrumb calls a view that isn't one Workspace.
pub(crate) fn view(view: View) -> &'static str {
    match view {
        View::Workspace => tr("shell-view-workspace"),
        View::Board => tr("shell-view-board"),
        View::History => tr("shell-view-history"),
        View::Issues => tr("shell-view-issues"),
        View::Cutover => tr("shell-view-cutover"),
        View::Settings(_) => tr("shell-view-settings"),
        View::Onboarding => tr("shell-view-onboarding"),
    }
}

/// A disabled command's tooltip: what it is, and why it can't run now.
pub(crate) fn disabled(label: &str, reason: &str) -> SharedString {
    tr_with(
        "shell-disabled",
        &[("label", label.into()), ("reason", reason.into())],
    )
    .into()
}

/// The Linux title band's menu button.
pub(crate) const MAIN_MENU: Msg = msg("shell-main-menu");

/// The right panel's tabs, in the strip's order, and the dock's.
pub(crate) const RIGHT_PANEL_TABS: [Msg; 4] = [
    msg("shell-right-panel-tab-agents"),
    msg("shell-right-panel-tab-all-files"),
    msg("shell-right-panel-tab-changes"),
    msg("shell-right-panel-tab-checks"),
];
pub(crate) const DOCK_TABS: [Msg; 3] = [
    msg("shell-dock-tab-setup"),
    msg("shell-dock-tab-run"),
    msg("shell-dock-tab-terminal"),
];

/// The welcome screen's line under the wordmark, with no Project yet.
pub(crate) const WELCOME_FIRST: Msg = msg("shell-welcome-first");
/// The line with Projects but no Workspace shown.
pub(crate) const WELCOME_AGAIN: Msg = msg("shell-welcome-again");

/// The failure's action: connect again now.
pub(crate) const RETRY: Msg = msg("shell-retry");

/// The centre when the daemon can't be reached; the app keeps trying.
pub(crate) const UNREACHABLE: Msg = msg("shell-unreachable");
pub(crate) const UNREACHABLE_NEXT: Msg = msg("shell-unreachable-next");

/// The button that copies the path a refusal shows, and what it says once
/// it has.
pub(crate) const COPY_PATH: Msg = msg("shell-copy-path");
pub(crate) const PATH_COPIED: Msg = msg("shell-path-copied");

/// Said once a command is copied.
pub(crate) const COPIED: Msg = msg("shell-copied");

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
pub(crate) const HISTORY_UNREADABLE: Msg = msg("shell-history-unreadable");
pub(crate) const HISTORY_UNREADABLE_NEXT: Msg = msg("shell-history-unreadable-next");
/// Shows the database file in the file manager.
pub(crate) const RECOVERY_HELP: Msg = msg("shell-recovery-help");
/// The disclosure over the log's last lines.
pub(crate) const DETAILS: Msg = msg("shell-details");
pub(crate) const HIDE_DETAILS: Msg = msg("shell-hide-details");

/// The database file a stop reason names: "couldn't open the store at
/// /x/store.sqlite3: …".
pub(crate) fn store_path(why: &str) -> Option<PathBuf> {
    let (_, rest) = why.split_once("open the store at ")?;
    let (path, _) = rest.split_once(": ")?;
    Some(PathBuf::from(path))
}

/// The buttons beside Retry when the daemon left a log: open it, and copy
/// what the screen says with the log's end, to paste in a report.
pub(crate) const OPEN_LOG: Msg = msg("shell-open-log");
pub(crate) const COPY_DIAGNOSTICS: Msg = msg("shell-copy-diagnostics");
pub(crate) const DIAGNOSTICS_COPIED: Msg = msg("shell-diagnostics-copied");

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

/// The no-daemon screen as text: `words`, what it says, then `log`, the
/// log's path, on a line of its own over `tail`, its last lines.
pub(crate) fn diagnostics(
    words: &DownWords,
    log: Option<&std::path::Path>,
    tail: &[String],
) -> String {
    let log = log.map(|log| {
        let path = [("display", log.display().to_string().into())];
        format!("{}\n", tr_with("shell-diagnostics", &path))
    });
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
        what: HISTORY_UNREADABLE.to_string(),
        next: HISTORY_UNREADABLE_NEXT.to_string(),
        path: None,
        store,
    };
    let log_says = tr("shell-down-log-says").to_owned();
    match down {
        DaemonDown::NotAnswering => words(UNREACHABLE.get(), UNREACHABLE_NEXT.to_string(), None),
        DaemonDown::Stopped { log: Some(_) }
            if stop_reason(tail).is_some_and(|why| why.contains("open the store")) =>
        {
            history(stop_reason(tail).as_deref().and_then(store_path))
        }
        DaemonDown::Stopped { log } => words(
            tr("shell-down-stopped"),
            if log.is_some() {
                stop_reason(tail).map_or(log_says, |why| {
                    tr_with("shell-down-reason", &[("why", why.into())])
                })
            } else {
                tr("shell-down-not-run").to_owned()
            },
            log.as_ref(),
        ),
        DaemonDown::Service { reason } => words(
            UNREACHABLE.get(),
            tr_with("shell-down-reason", &[("why", reason.as_str().into())]),
            None,
        ),
        DaemonDown::Refused {
            refusal,
            place,
            log,
        } => match refusal {
            StartRefusal::ForbiddenPlace => words(
                tr("shell-down-forbidden-place"),
                tr_with(
                    "shell-down-forbidden-place-next",
                    &[(
                        "dirs",
                        Product::built().channel.spec().environment.dirs.into(),
                    )],
                ),
                place.as_ref().or(Some(log)),
            ),
            StartRefusal::SocketOccupied => words(
                tr("shell-down-socket-occupied"),
                tr("shell-down-socket-occupied-next").to_owned(),
                place.as_ref(),
            ),
            StartRefusal::Listen => words(tr("shell-down-listen"), log_says, Some(log)),
            StartRefusal::Directory => words(
                tr("shell-down-directory"),
                tr("shell-down-directory-next").to_owned(),
                Some(log),
            ),
            StartRefusal::Store => history(place.clone()),
            StartRefusal::Watch => words(tr("shell-down-watch"), log_says, Some(log)),
            StartRefusal::Environment => words(
                tr("shell-down-environment"),
                tr("shell-down-environment-next").to_owned(),
                Some(log),
            ),
            StartRefusal::Places => words(
                tr("shell-down-places"),
                tr_with(
                    "shell-down-places-next",
                    &[(
                        "dirs",
                        Product::built().channel.spec().environment.dirs.into(),
                    )],
                ),
                None,
            ),
        },
    }
}

/// The centre when the daemon speaks another protocol version.
pub(crate) const INCOMPATIBLE: Msg = msg("shell-incompatible");
pub(crate) const INCOMPATIBLE_NEXT: Msg = msg("shell-incompatible-next");

/// The command that stops it. The app can't ask it to stop: it refuses
/// this version's handshake.
pub(crate) const STOP_OLD_DAEMON: Msg = msg("shell-stop-old-daemon");

/// An archived Workspace's changes when it changed nothing.
pub(crate) const NO_CHANGES: Msg = msg("shell-no-changes");

/// A Workspace's changes against its Base branch: `+412 −38 · 9 files`,
/// leaving out a side that is zero.
pub(crate) fn changes(files: u32, added: u64, removed: u64) -> String {
    if files == 0 {
        return tr("shell-changes-none").to_owned();
    }
    match (added, removed) {
        (0, 0) => tr_with("shell-changes-files", &[("files", files.into())]),
        (added, 0) => tr_with(
            "shell-changes-added",
            &[("added", added.into()), ("files", files.into())],
        ),
        (0, removed) => tr_with(
            "shell-changes-removed",
            &[("removed", removed.into()), ("files", files.into())],
        ),
        (added, removed) => tr_with(
            "shell-changes-added-removed",
            &[
                ("added", added.into()),
                ("removed", removed.into()),
                ("files", files.into()),
            ],
        ),
    }
}

/// History's title line: how many Workspaces are archived.
pub(crate) fn archived(count: usize) -> String {
    tr_with("shell-archived", &[("count", count.into())])
}

/// History's title line narrowed to one Project.
pub(crate) fn archived_in(count: usize, project: &str) -> String {
    tr_with(
        "shell-archived-in",
        &[("count", count.into()), ("project", project.into())],
    )
}

/// The button that widens History back to every Project.
pub(crate) const EVERY_PROJECT: Msg = msg("shell-every-project");

/// History with nothing archived.
pub(crate) const NOTHING_ARCHIVED: Msg = msg("shell-nothing-archived");
pub(crate) const NOTHING_ARCHIVED_LINE: Msg = msg("shell-nothing-archived-line");

/// What a History row's open lock does, as its tooltip says it.
pub(crate) const LOCK: Msg = msg("shell-lock");
/// What a History row's closed lock does.
pub(crate) const UNLOCK: Msg = msg("shell-unlock");
/// Why a locked row's box can't be ticked.
pub(crate) const LOCKED_NO_TICK: Msg = msg("shell-locked-no-tick");

/// The box over History's rows, with none ticked.
pub(crate) const SELECT_ALL: Msg = msg("shell-select-all");

/// The same box once some are ticked.
pub(crate) fn selected(count: usize) -> String {
    tr_with("shell-selected", &[("count", count.into())])
}

/// The button that deletes the ticked Workspaces, after asking.
pub(crate) fn delete_selected(count: usize) -> String {
    tr_with("shell-delete-selected", &[("count", count.into())])
}

/// Its dialog's title, for more than one; one alone asks as its row's
/// Delete does.
pub(crate) fn delete_many_title(count: usize) -> String {
    tr_with("shell-delete-many-title", &[("count", count.into())])
}
/// Its body.
pub(crate) const DELETE_MANY_BODY: Msg = msg("shell-delete-many-body");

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

    /// A service manager's own reason is shown, not a guess about the install.
    #[test]
    fn a_service_that_didnt_start_the_daemon_says_why() {
        let reason = "ensemblr-daemon.service: Unit is masked; its log is `journalctl --user --unit ensemblr-daemon.service`";
        let error = ensemblr_client::ClientError::Service {
            reason: reason.to_owned(),
        };
        let words = super::down(&crate::model::daemon_down::DaemonDown::of(&error), &[]);
        assert_eq!(words.what, super::UNREACHABLE.get());
        assert!(words.next.contains(reason), "{}", words.next);
        assert!(!words.next.contains("installed"), "{}", words.next);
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
    fn the_copied_report_starts_the_logs_lines_under_its_path() {
        let tail = ["2026-11-07T09:14:02.118Z  INFO ensemblr_daemon: starting".to_owned()];
        let log = std::path::Path::new("/tmp/daemon.log");
        let words = super::down(
            &crate::model::daemon_down::DaemonDown::Stopped {
                log: Some(log.into()),
            },
            &tail,
        );
        let report = super::diagnostics(&words, Some(log), &tail);
        assert!(report.lines().any(|line| line == tail[0]), "{report}");
    }

    #[test]
    fn a_zero_side_of_the_changes_is_left_out() {
        assert_eq!(changes(9, 412, 38), "+412 −38 · 9 files");
        assert_eq!(changes(1, 188, 0), "+188 · 1 file");
        assert_eq!(changes(2, 0, 7), "−7 · 2 files");
        assert_eq!(changes(0, 0, 0), "No changes yet");
    }
}
