//! Where the UI stands with the daemon, `claude`, the tray and the global
//! hotkey, and the notices that tell the user what to do about it.

use concierge_client::{ClaudeCheck, ClaudeStatus, ClientError, HarnessCheck, HarnessStatus};

use super::service::{ServiceStart, start_notice};
use super::setup::setup;
use super::skew::incompatible_notice;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The UI's connection to the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Connection {
    /// Reaching the daemon for the first time.
    Connecting,
    /// Connected.
    Ready,
    /// The connection dropped; the subscriptions are reconnecting by
    /// themselves.
    Reconnecting,
    /// Nothing answers on the socket. The UI keeps trying.
    Unreachable {
        /// Why, in words a person can act on.
        message: String,
    },
    /// Something answers on the socket but the conversation broke off: the
    /// handshake, or a frame, went wrong. The UI keeps trying.
    Unanswered {
        /// What went wrong.
        message: String,
    },
    /// The daemon speaks another protocol version. Waiting won't fix it.
    Incompatible {
        /// The protocol version the daemon speaks.
        daemon: u32,
        /// The daemon's explanation.
        reason: String,
    },
    /// Something else went wrong that waiting won't fix.
    Failed {
        /// What went wrong.
        message: String,
    },
}

impl Connection {
    /// The state a failed attempt to reach the daemon leaves the UI in.
    pub(crate) fn failed(error: &ClientError) -> Self {
        match error {
            ClientError::Incompatible { daemon, reason } => Self::Incompatible {
                daemon: *daemon,
                reason: reason.clone(),
            },
            // The notice's title already says the daemon isn't running.
            ClientError::Unreachable { socket, .. } => Self::Unreachable {
                message: tr_with(
                    "main-window-status-nothing-answers",
                    &[("socket", socket.display().to_string().into())],
                ),
            },
            error if error.is_transient() => Self::Unanswered {
                message: error.to_string(),
            },
            // No socket path, for one: waiting won't give it one.
            error => Self::Failed {
                message: error.to_string(),
            },
        }
    }

    /// Whether trying again by itself, a little later, could work.
    pub(crate) const fn retries(&self) -> bool {
        matches!(self, Self::Unreachable { .. } | Self::Unanswered { .. })
    }
}

/// Whether the tray icon is up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tray {
    /// Still registering.
    Starting,
    /// The desktop shows it.
    Shown,
    /// The desktop has no `StatusNotifierItem` host.
    Unavailable {
        /// Why, from the tray library.
        reason: String,
    },
}

/// A global shortcut the desktop bound, and the keys it put it on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trigger {
    /// The shortcut's id, one of `hotkey::SHORTCUTS`.
    pub(crate) id: String,
    /// The keys, as the desktop describes them, such as "Ctrl+Alt+Space".
    /// Empty when the user took the keys off it.
    pub(crate) keys: String,
}

/// Whether the global hotkey is bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hotkey {
    /// Still asking the portal.
    Starting,
    /// The desktop bound it.
    Bound {
        /// The keys of each shortcut the desktop bound.
        triggers: Vec<Trigger>,
        /// The desktop's settings for them can be opened from Settings.
        configurable: bool,
    },
    /// The desktop has no `GlobalShortcuts` portal, or it refused.
    Unavailable {
        /// Why, from the portal.
        reason: String,
    },
    /// Turned off on purpose, with `CONCIERGE_NO_GLOBAL_SHORTCUTS`.
    Off,
}

/// Whether the user can get back to Concierge once its last window is
/// closed: a tray icon, a keyboard shortcut or a second launch reaches it. A
/// way that is still being set up counts, so a window closed in the first
/// moments doesn't end the app; the way failing is reported when it does.
pub(crate) const fn can_return(tray: &Tray, hotkey: &Hotkey, single_instance: bool) -> bool {
    single_instance
        || !matches!(tray, Tray::Unavailable { .. })
        || matches!(hotkey, Hotkey::Starting | Hotkey::Bound { .. })
}

/// Whether macOS shows Concierge's Dock icon: while the Main window is open,
/// and with no window while the menu-bar icon is missing, since the Dock
/// icon is then the way back. Otherwise Concierge lives in the menu bar
/// (ADR 0063). The pop-up panels don't count: they never activate the app.
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(dead_code, reason = "only macOS has a Dock")
)]
pub(crate) const fn dock_icon(main_window: bool, tray: &Tray) -> bool {
    main_window || matches!(tray, Tray::Unavailable { .. })
}

impl Hotkey {
    /// The keys the desktop put the shortcut `id` on: `None` until it is
    /// bound, and empty when the user took the keys off it.
    pub(crate) fn trigger(&self, id: &str) -> Option<&str> {
        let Self::Bound { triggers, .. } = self else {
            return None;
        };
        triggers
            .iter()
            .find(|trigger| trigger.id == id)
            .map(|trigger| trigger.keys.as_str())
    }
}

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Severity {
    /// Something is in progress.
    Info,
    /// Concierge works, but not fully.
    Warning,
    /// Concierge can't run Tasks until the user acts.
    Error,
}

/// What a notice's button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Remedy {
    /// Try to reach the daemon again now.
    Reconnect,
    /// Ask the daemon again whether `claude` is ready.
    CheckClaude,
    /// The user read the hotkey notice; stop showing it.
    HideHotkeyNotice,
    /// Ask the daemon to restart once no Task is working.
    RestartWhenIdle,
    /// Ask the daemon to restart now, stopping the Tasks that work.
    RestartNow,
    /// Withdraw a restart that waits for Tasks to finish.
    CancelRestart,
    /// Restart the daemon through its service manager, for a daemon too
    /// old to be asked or one that doesn't answer properly.
    RestartService,
}

/// A banner at the top of the Main window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    /// How much it matters.
    pub(crate) severity: Severity,
    /// What is wrong, in one sentence.
    pub(crate) title: String,
    /// What to do about it.
    pub(crate) detail: Option<String>,
    /// The button that tries again, if one helps.
    pub(crate) remedy: Option<Remedy>,
    /// A second button beside it, for a choice between two ways out.
    pub(crate) also: Option<Remedy>,
}

impl Notice {
    pub(super) fn new(
        severity: Severity,
        title: &str,
        detail: Option<String>,
        remedy: Option<Remedy>,
    ) -> Self {
        Self {
            severity,
            title: title.to_owned(),
            detail,
            remedy,
            also: None,
        }
    }

    /// This with a second button.
    pub(super) fn also(self, remedy: Remedy) -> Self {
        Self {
            also: Some(remedy),
            ..self
        }
    }
}

/// The notices the Main window shows, the most pressing first. `start` is
/// where the app stands in starting a daemon that doesn't answer, or `None`
/// when it doesn't start the daemon, as in tests.
pub(crate) fn notices(
    connection: &Connection,
    start: Option<&ServiceStart>,
    claude: Option<&ClaudeCheck>,
    harnesses: &[HarnessCheck],
    tray: &Tray,
    can_return: bool,
) -> Vec<Notice> {
    let mut notices = Vec::new();
    notices.extend(
        start
            .and_then(|start| start_notice(connection, start))
            .or_else(|| connection_notice(connection)),
    );
    // What `claude` says only matters once the daemon answers, and the Setup
    // screen says it while it shows.
    if *connection == Connection::Ready && setup(connection, claude, harnesses).is_none() {
        notices.extend(claude.into_iter().flat_map(claude_notices));
        notices.extend(harness_notices(claude, harnesses));
    }
    if let Tray::Unavailable { reason } = tray {
        notices.push(Notice::new(
            Severity::Warning,
            TRAY_MISSING.get(),
            Some(format!("{} ({reason})", tray_consequence(can_return))),
            None,
        ));
    }
    notices
}

/// The headline when the tray icon, or on macOS the menu-bar icon, is
/// missing.
const TRAY_MISSING: Msg = if cfg!(target_os = "macos") {
    msg("main-window-status-menu-bar-missing")
} else {
    msg("main-window-status-tray-missing")
};

/// What a missing tray icon means for closing the Main window, and what
/// brings the icon back where the desktop can.
fn tray_consequence(can_return: bool) -> &'static str {
    if cfg!(target_os = "macos") {
        return if can_return {
            tr("main-window-status-tray-mac-returns")
        } else {
            tr("main-window-status-tray-mac-quits")
        };
    }
    if can_return {
        tr("main-window-status-tray-linux-returns")
    } else {
        tr("main-window-status-tray-linux-quits")
    }
}

/// What the Main window says when the global hotkey couldn't be bound: how
/// to bind the fallback in the compositor instead.
pub(crate) fn hotkey_notice(hotkey: &Hotkey) -> Option<Notice> {
    let Hotkey::Unavailable { reason } = hotkey else {
        return None;
    };
    let instead = if cfg!(target_os = "macos") {
        tr("main-window-status-hotkey-mac")
    } else {
        tr("main-window-status-hotkey-linux")
    };
    Some(Notice::new(
        Severity::Info,
        tr("main-window-status-hotkey-failed"),
        Some(format!("{instead} ({reason})")),
        Some(Remedy::HideHotkeyNotice),
    ))
}

fn connection_notice(connection: &Connection) -> Option<Notice> {
    Some(match connection {
        Connection::Ready => return None,
        Connection::Connecting => Notice::new(
            Severity::Info,
            tr("main-window-status-connecting"),
            None,
            None,
        ),
        Connection::Reconnecting => Notice::new(
            Severity::Warning,
            tr("main-window-status-reconnecting"),
            None,
            None,
        ),
        Connection::Unreachable { message } => Notice::new(
            Severity::Error,
            tr("main-window-status-not-running"),
            Some(tr_with(
                "main-window-status-not-running-detail",
                &[("reason", message.trim_end_matches('.').into())],
            )),
            Some(Remedy::Reconnect),
        ),
        Connection::Unanswered { message } => Notice::new(
            Severity::Error,
            tr("main-window-status-not-responding"),
            Some(tr_with(
                "main-window-status-not-responding-detail",
                &[("reason", message.trim_end_matches('.').into())],
            )),
            Some(Remedy::Reconnect),
        )
        .also(Remedy::RestartService),
        Connection::Incompatible { daemon, reason } => incompatible_notice(*daemon, reason),
        Connection::Failed { message } => Notice::new(
            Severity::Error,
            tr("main-window-status-cant-reach"),
            Some(capitalised(message)),
            Some(Remedy::Reconnect),
        ),
    })
}

/// What the Main window says about `claude` while the Setup screen doesn't
/// show: that the check couldn't tell, or that the version is too old.
/// Missing and signed out are the Setup screen's.
fn claude_notices(check: &ClaudeCheck) -> Vec<Notice> {
    let mut notices = Vec::new();
    if let ClaudeStatus::Unknown { message } = &check.status {
        notices.push(Notice::new(
            Severity::Warning,
            tr("main-window-status-claude-unknown"),
            Some(capitalised(message)),
            Some(Remedy::CheckClaude),
        ));
    }
    if check.outdated {
        let oldest = &check.oldest_supported;
        let title = check.version.as_ref().map_or_else(
            || {
                tr_with(
                    "main-window-status-claude-old",
                    &[("oldest", oldest.as_str().into())],
                )
            },
            |version| {
                tr_with(
                    "main-window-status-claude-old-version",
                    &[
                        ("version", version.as_str().into()),
                        ("oldest", oldest.as_str().into()),
                    ],
                )
            },
        );
        notices.push(Notice::new(
            Severity::Warning,
            &title,
            Some(tr("main-window-status-claude-update").to_owned()),
            Some(Remedy::CheckClaude),
        ));
    }
    notices
}

/// What the Main window says about Codex or Pi when its check couldn't tell
/// and nothing else can run a Task, so that is why none starts. With a
/// Harness ready, or one known missing, it says nothing.
fn harness_notices(claude: Option<&ClaudeCheck>, harnesses: &[HarnessCheck]) -> Vec<Notice> {
    let ready = claude.is_some_and(|check| check.status == ClaudeStatus::Ready)
        || harnesses
            .iter()
            .any(|check| check.status == HarnessStatus::Ready);
    if ready {
        return Vec::new();
    }
    harnesses
        .iter()
        .filter_map(|check| match &check.status {
            HarnessStatus::Unknown { message } => Some(Notice::new(
                Severity::Warning,
                &tr_with(
                    "main-window-status-harness-unknown",
                    &[("harness", check.harness.to_string().into())],
                ),
                Some(capitalised(message)),
                Some(Remedy::CheckClaude),
            )),
            _ => None,
        })
        .collect()
}

/// What the Main window says when the daemon couldn't be asked about
/// `claude` at all, such as a request that timed out.
pub(crate) fn claude_failure_notice(message: &str) -> Notice {
    Notice::new(
        Severity::Warning,
        tr("main-window-status-claude-check-failed"),
        Some(capitalised(message)),
        Some(Remedy::CheckClaude),
    )
}

/// `text` with its first letter in upper case, for an error message that
/// starts a sentence.
pub(super) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
#[cfg(test)]
mod tests;
