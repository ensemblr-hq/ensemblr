//! What Settings' Diagnostics shows besides the daemon's own report, and
//! the report "Copy diagnostics" puts on the clipboard (ADR 0040): the
//! app's version facts, the display server, the `GlobalShortcuts` portal and
//! layer shell, then the daemon's sections from `concierge-client`.
//!
//! The report carries no environment value but the `PATH` the daemon hands
//! `claude`.

use std::path::{Path, PathBuf};

use concierge_client::report::{Report, Section, daemon_sections};
use concierge_client::{Diagnostics, LogSink, StorageKind};

use crate::hotkey::OFF_SWITCH;
use crate::model::about::VersionInfo;
use crate::model::skew::Restart;
use crate::model::status::{Connection, Hotkey};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

pub(crate) mod status;

/// The report's title.
pub(crate) const REPORT_TITLE: &str = "Concierge diagnostics";

/// Where the app's own log goes, before the command that reads it.
#[cfg(not(target_os = "macos"))]
pub(crate) const APP_LOG: Msg = msg("diagnostics-app-log-journal");

/// The command that reads the app's log from the journal.
#[cfg(not(target_os = "macos"))]
pub(crate) const APP_LOG_COMMAND: &str = "journalctl --user";

/// Where the app's own log goes, before the command that shows it. macOS
/// keeps no standard error for an app started from Finder or at login.
#[cfg(target_os = "macos")]
pub(crate) const APP_LOG: Msg = msg("diagnostics-app-log-macos");

/// The command that starts the app, installed in Applications, with its
/// log in the terminal.
#[cfg(target_os = "macos")]
pub(crate) const APP_LOG_COMMAND: &str =
    "CONCIERGE_LOG=debug /Applications/Concierge.app/Contents/MacOS/concierge-app";

/// The protocol a layer shell is offered under.
#[cfg(target_os = "linux")]
pub(crate) const LAYER_SHELL_GLOBAL: &str = "zwlr_layer_shell_v1";

/// Whether the compositor offers wlr-layer-shell, which floats the Quick
/// panel over the desktop (ADR 0020).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only Wayland is asked about a layer shell")
)]
pub(crate) enum LayerShell {
    /// Still asking the compositor.
    Checking,
    Available,
    /// A Wayland compositor without it, such as GNOME's.
    Missing,
    /// Not on Wayland: X11 has no layer shell.
    NotWayland,
    /// The compositor couldn't be asked.
    Unknown(String),
}

impl LayerShell {
    /// The finding, in words.
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Checking => "checking…".to_owned(),
            Self::Available => "available".to_owned(),
            Self::Missing => {
                "unavailable (this compositor has none; the Quick panel is a normal window)"
                    .to_owned()
            }
            Self::NotWayland => {
                "unavailable (X11 has none; the Quick panel is a normal window)".to_owned()
            }
            Self::Unknown(why) => format!("unknown ({why})"),
        }
    }
}

/// The `GlobalShortcuts` portal as `hotkey` found it, in words.
pub(crate) fn portal_text(hotkey: &Hotkey) -> String {
    match hotkey {
        Hotkey::Starting => "checking…".to_owned(),
        Hotkey::Bound {
            configurable: true, ..
        } => "available".to_owned(),
        Hotkey::Bound {
            configurable: false,
            ..
        } => "available (its keys change in the desktop's settings)".to_owned(),
        Hotkey::Unavailable { reason } => format!("unavailable ({reason})"),
        Hotkey::Off => format!("off ({OFF_SWITCH})"),
    }
}

/// What a restart the user asked for is doing, under the Restart button.
/// `busy` is how many Tasks the daemon waits for.
pub(crate) fn restart_text(restart: &Restart, busy: usize) -> Option<String> {
    match restart {
        Restart::None => None,
        Restart::Asking => Some(tr("diagnostics-restart-asking").to_owned()),
        Restart::Waiting if busy >= 1 => Some(tr_with(
            "diagnostics-restart-waiting",
            &[("count", busy.into())],
        )),
        Restart::Waiting | Restart::Restarting => {
            Some(tr("diagnostics-restart-restarting").to_owned())
        }
        Restart::Failed { message } => Some(tr_with(
            "diagnostics-restart-failed",
            &[("message", message.as_str().into())],
        )),
    }
}

/// Where the daemon stands, for the report when it can't be asked.
pub(crate) fn connection_text(connection: &Connection) -> String {
    match connection {
        Connection::Connecting => "connecting".to_owned(),
        Connection::Ready => "connected".to_owned(),
        Connection::Reconnecting => "reconnecting".to_owned(),
        Connection::Unreachable { message }
        | Connection::Unanswered { message }
        | Connection::Failed { message } => message.clone(),
        Connection::Incompatible { reason, .. } => reason.clone(),
    }
}

/// What Diagnostics calls the global hotkey's row: the portal that binds it
/// on Linux, and on macOS the hotkey itself, which the app registers with
/// the system (ADR 0063).
pub(crate) const HOTKEY_ROW: &str = if cfg!(target_os = "macos") {
    "Global hotkey"
} else {
    "GlobalShortcuts portal"
};

/// What the pane calls the global hotkey's row, in the language on screen.
/// The copied report keeps [`HOTKEY_ROW`]'s English.
pub(crate) fn hotkey_row() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("diagnostics-row-hotkey-macos")
    } else {
        tr("diagnostics-row-hotkey-linux")
    }
}

/// What the app knows that the daemon doesn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppFacts {
    pub(crate) version: VersionInfo,
    /// Wayland or X11, as GPUI names it. Linux only.
    pub(crate) display: Option<String>,
    /// The global hotkey, as [`portal_text`] says.
    pub(crate) portal: String,
    /// Whether the compositor offers a layer shell. Linux only.
    pub(crate) layer_shell: Option<String>,
}

impl AppFacts {
    /// The report's App section.
    pub(crate) fn section(&self) -> Section {
        let mut section = self.version.section("App");
        if let Some(display) = &self.display {
            section = section.row("Display server", display.as_str());
        }
        section = section.row(HOTKEY_ROW, self.portal.as_str());
        if let Some(layer_shell) = &self.layer_shell {
            section = section.row("Layer shell", layer_shell.as_str());
        }
        section
    }
}

/// The whole report: the app's section, then the daemon's, or why the
/// daemon couldn't be asked.
pub(crate) fn report(app: &AppFacts, daemon: Result<&Diagnostics, &str>, now_ms: u64) -> Report {
    let mut report = Report::new(REPORT_TITLE);
    report.push(app.section());
    match daemon {
        Ok(diagnostics) => report.extend(daemon_sections(diagnostics, now_ms)),
        Err(state) => report.push(Section::new("Daemon").row("Reachable", format!("no ({state})"))),
    }
    report
}

/// The entries of a `PATH`, one per line in the pane.
pub(crate) fn path_entries(path: &str) -> Vec<&str> {
    path.split(':').filter(|entry| !entry.is_empty()).collect()
}

/// The command that shows the daemon's log, when it goes to the journal.
pub(crate) fn journal_command(log: &LogSink) -> Option<String> {
    match log {
        LogSink::Journal { identifier } => Some(format!("journalctl --user -t {identifier}")),
        LogSink::File { .. } | LogSink::Stderr => None,
    }
}

/// The folder the daemon keeps its data in: the database's.
pub(crate) fn data_directory(diagnostics: &Diagnostics) -> Option<PathBuf> {
    diagnostics
        .storage
        .iter()
        .find(|usage| usage.kind == StorageKind::Database)
        .and_then(|usage| usage.path.parent())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_client::{
        AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Diagnostics, LogSink, StorageKind,
        StorageUsage, Support,
    };

    use super::{AppFacts, data_directory, path_entries, report};
    use concierge_core::Install;

    use crate::model::about::{Build, VersionInfo};

    fn diagnostics() -> Diagnostics {
        Diagnostics {
            version: "0.1.0".to_owned(),
            pid: 4242,
            started: 1_000,
            socket: PathBuf::from("/run/user/4321/concierge/daemon.sock"),
            log: LogSink::Journal {
                identifier: "concierge-daemon".to_owned(),
            },
            claude: ClaudeCheck {
                status: ClaudeStatus::Ready,
                program: Some(PathBuf::from("/home/u/.local/bin/claude")),
                version: Some("2.1.0 (Claude Code)".to_owned()),
                oldest_supported: "2.1.290".to_owned(),
                outdated: false,
                account: Some(ClaudeAccount {
                    method: AuthMethod::ClaudeAi,
                    email: None,
                    organization: None,
                    subscription: Some("max".to_owned()),
                }),
                sign_in: None,
                fixes: concierge_client::Fixes::default(),
                restarting: false,
            },
            harnesses: Vec::new(),
            path: Some("/home/u/.local/bin:/usr/bin:/bin".to_owned()),
            sandbox: Support::Available { detail: None },
            grants: Vec::new(),
            storage: vec![StorageUsage {
                kind: StorageKind::Database,
                path: PathBuf::from("/home/u/.local/share/concierge/concierge.db"),
                bytes: Some(2048),
            }],
        }
    }

    fn app() -> AppFacts {
        AppFacts {
            version: VersionInfo {
                build: Build::of(
                    Some("3f8ee62a1b2c3d4e5f60718293a4b5c6d7e8f901"),
                    Some("2026-10-09"),
                ),
                install: Install::Nix,
                app_id: "dev.ensemblr.concierge",
                daemon: None,
            },
            display: Some("Wayland".to_owned()),
            portal: "available".to_owned(),
            layer_shell: Some("available".to_owned()),
        }
    }

    #[test]
    fn the_report_shows_the_build_and_the_daemon_without_masking_the_commit() {
        let text = report(&app(), Ok(&diagnostics()), 61_000).to_text();

        assert!(text.starts_with("Concierge diagnostics\n\nApp\n"));
        assert!(text.contains("Build: 3f8ee62a1b2c 2026-10-09\n"));
        assert!(!text.contains("[redacted]"), "{text}");
        assert!(text.contains("Display server: Wayland\n"));
        assert!(text.contains("\nDaemon\nVersion: 0.1.0\n"));
        assert!(text.contains("Login shell PATH: /home/u/.local/bin:/usr/bin:/bin\n"));
    }

    #[test]
    fn the_report_carries_no_environment_value_but_path() {
        let text = report(&app(), Ok(&diagnostics()), 61_000).to_text();

        for (name, value) in std::env::vars() {
            // Cargo's own variables describe the build, which the report
            // does too.
            if name == "PATH" || name.starts_with("CARGO") || value.len() < 6 {
                continue;
            }
            assert!(!text.contains(&value), "{name} is in the report");
        }
    }

    #[test]
    fn without_a_daemon_the_report_says_where_it_stands() {
        let text = report(&app(), Err("the daemon isn't running"), 0).to_text();

        assert!(text.ends_with("\nDaemon\nReachable: no (the daemon isn't running)\n"));
    }

    #[test]
    fn the_data_folder_is_the_databases() {
        assert_eq!(
            data_directory(&diagnostics()).as_deref(),
            Some(Path::new("/home/u/.local/share/concierge"))
        );
        assert_eq!(path_entries("/a::/b:"), ["/a", "/b"]);
    }
}
