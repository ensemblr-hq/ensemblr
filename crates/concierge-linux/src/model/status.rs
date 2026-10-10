//! Where the UI stands with the daemon, `claude`, the tray and the global
//! hotkey, and the notices that tell the user what to do about it.

use concierge_client::{ClaudeStatus, ClientError};

use super::skew::incompatible_notice;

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
                message: format!("Nothing answers at {}", socket.display()),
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
    /// Restart the daemon's systemd user unit, for a daemon too old to be
    /// asked.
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

/// The notices the Main window shows, the most pressing first.
pub(crate) fn notices(
    connection: &Connection,
    claude: Option<&ClaudeStatus>,
    tray: &Tray,
    can_return: bool,
) -> Vec<Notice> {
    let mut notices = Vec::new();
    notices.extend(connection_notice(connection));
    // What `claude` says only matters once the daemon answers.
    if *connection == Connection::Ready {
        notices.extend(claude.and_then(claude_notice));
    }
    if let Tray::Unavailable { reason } = tray {
        let consequence = if can_return {
            "Closing this window leaves Concierge running. Start Concierge again to open \
             this window, and quit it with Ctrl+Q. On GNOME, install and turn on the \
             AppIndicator extension to get a tray icon."
        } else {
            "Closing this window quits Concierge. On GNOME, install and turn on the \
             AppIndicator extension, then start Concierge again."
        };
        notices.push(Notice::new(
            Severity::Warning,
            "Concierge couldn't add its tray icon.",
            Some(format!("{consequence} ({reason})")),
            None,
        ));
    }
    notices
}

/// What the Main window says when the global hotkey couldn't be bound: how
/// to bind the fallback in the compositor instead.
pub(crate) fn hotkey_notice(hotkey: &Hotkey) -> Option<Notice> {
    let Hotkey::Unavailable { reason } = hotkey else {
        return None;
    };
    Some(Notice::new(
        Severity::Info,
        "Concierge couldn't set up its keyboard shortcut.",
        Some(format!(
            "To open the Quick panel from the keyboard, bind \"concierge-linux --quick-panel\" \
             to a key in your desktop's keyboard settings or your compositor's config. \
             ({reason})"
        )),
        Some(Remedy::HideHotkeyNotice),
    ))
}

fn connection_notice(connection: &Connection) -> Option<Notice> {
    Some(match connection {
        Connection::Ready => return None,
        Connection::Connecting => Notice::new(
            Severity::Info,
            "Connecting to the Concierge daemon…",
            None,
            None,
        ),
        Connection::Reconnecting => Notice::new(
            Severity::Warning,
            "Lost the connection to the Concierge daemon. Reconnecting…",
            None,
            None,
        ),
        Connection::Unreachable { message } => Notice::new(
            Severity::Error,
            "The Concierge daemon isn't running.",
            Some(format!(
                "{}. Start it with \"systemctl --user start concierge-daemon\". Concierge keeps \
                 trying meanwhile.",
                capitalised(message)
            )),
            Some(Remedy::Reconnect),
        ),
        Connection::Unanswered { message } => Notice::new(
            Severity::Error,
            "The Concierge daemon didn't answer properly.",
            Some(format!(
                "{}. Concierge keeps trying.",
                capitalised(message).trim_end_matches('.')
            )),
            Some(Remedy::Reconnect),
        ),
        Connection::Incompatible { daemon, reason } => incompatible_notice(*daemon, reason),
        Connection::Failed { message } => Notice::new(
            Severity::Error,
            "Concierge can't talk to its daemon.",
            Some(capitalised(message)),
            Some(Remedy::Reconnect),
        ),
    })
}

fn claude_notice(claude: &ClaudeStatus) -> Option<Notice> {
    Some(match claude {
        ClaudeStatus::Ready => return None,
        ClaudeStatus::LoggedOut => Notice::new(
            Severity::Error,
            "Claude Code isn't logged in.",
            Some("Run \"claude\" in a terminal and log in, then check again.".to_owned()),
            Some(Remedy::CheckClaude),
        ),
        ClaudeStatus::Missing => Notice::new(
            Severity::Error,
            "Concierge can't find Claude Code.",
            Some(
                "Install Claude Code so \"claude\" is on your login shell's PATH, restart the \
                 daemon, then check again."
                    .to_owned(),
            ),
            Some(Remedy::CheckClaude),
        ),
        ClaudeStatus::Unknown { message } => Notice::new(
            Severity::Warning,
            "Concierge couldn't tell whether Claude Code is logged in.",
            Some(capitalised(message)),
            Some(Remedy::CheckClaude),
        ),
    })
}

/// `text` with its first letter in upper case, for an error message that
/// starts a sentence.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

    use concierge_client::{ClaudeStatus, ClientError, PROTOCOL_VERSION, SocketPathError};

    use super::{
        Connection, Hotkey, Remedy, Severity, Tray, Trigger, can_return, hotkey_notice, notices,
    };

    fn bound() -> Hotkey {
        Hotkey::Bound {
            triggers: vec![Trigger {
                id: "quick-panel".to_owned(),
                keys: "Ctrl+Alt+Space".to_owned(),
            }],
            configurable: true,
        }
    }

    fn unreachable() -> ClientError {
        ClientError::Unreachable {
            socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
            source: io::Error::from(io::ErrorKind::NotFound),
        }
    }

    #[test]
    fn a_missing_socket_path_isnt_retried() {
        let connection =
            Connection::failed(&ClientError::NoSocket(SocketPathError::NoRuntimeDirectory));

        assert!(!connection.retries());
        assert!(matches!(connection, Connection::Failed { .. }));
    }

    #[test]
    fn something_that_isnt_the_daemon_is_retried_without_claiming_nothing_runs() {
        let connection = Connection::failed(&ClientError::Handshake("timed out".to_owned()));

        assert!(connection.retries());
        let shown = notices(&connection, None, &Tray::Shown, true);
        assert_eq!(
            shown[0].title,
            "The Concierge daemon didn't answer properly."
        );
    }

    #[test]
    fn a_daemon_that_isnt_running_is_retried_and_says_how_to_start_it() {
        let connection = Connection::failed(&unreachable());

        assert!(connection.retries());
        let shown = notices(&connection, None, &Tray::Shown, true);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].severity, Severity::Error);
        assert_eq!(shown[0].remedy, Some(Remedy::Reconnect));
        let detail = shown[0].detail.as_deref().unwrap();
        assert!(detail.starts_with("Nothing answers at /run/user/1000/concierge/daemon.sock."));
        assert!(detail.contains("systemctl --user start concierge-daemon"));
    }

    #[test]
    fn a_version_mismatch_isnt_retried_and_says_which_side_is_older() {
        let connection = Connection::failed(&ClientError::Incompatible {
            daemon: PROTOCOL_VERSION + 4,
            reason: "Update whichever is older.".to_owned(),
        });

        assert!(!connection.retries());
        let shown = notices(&connection, None, &Tray::Shown, true);
        assert_eq!(
            shown[0].title,
            "This app is older than the Concierge daemon."
        );
    }

    #[test]
    fn a_claude_that_isnt_logged_in_says_so_once_the_daemon_answers() {
        let logged_out = ClaudeStatus::LoggedOut;

        let ready = notices(&Connection::Ready, Some(&logged_out), &Tray::Shown, true);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].title, "Claude Code isn't logged in.");
        assert_eq!(ready[0].remedy, Some(Remedy::CheckClaude));

        let connecting = notices(
            &Connection::Connecting,
            Some(&logged_out),
            &Tray::Shown,
            true,
        );
        assert!(
            connecting
                .iter()
                .all(|notice| notice.remedy != Some(Remedy::CheckClaude))
        );
    }

    #[test]
    fn a_ready_claude_and_a_shown_tray_leave_nothing_to_say() {
        assert_eq!(
            notices(
                &Connection::Ready,
                Some(&ClaudeStatus::Ready),
                &Tray::Shown,
                true
            ),
            []
        );
    }

    #[test]
    fn a_missing_tray_points_gnome_users_at_the_appindicator_extension() {
        let tray = Tray::Unavailable {
            reason: "no StatusNotifierHost exists".to_owned(),
        };

        let shown = notices(&Connection::Ready, Some(&ClaudeStatus::Ready), &tray, false);

        assert_eq!(shown.len(), 1);
        let detail = shown[0].detail.as_deref().unwrap();
        assert!(detail.contains("AppIndicator"));
        assert!(detail.contains("quits Concierge"));
    }

    #[test]
    fn a_missing_tray_says_the_app_keeps_running_when_something_else_reaches_it() {
        let tray = Tray::Unavailable {
            reason: "no StatusNotifierHost exists".to_owned(),
        };

        let shown = notices(&Connection::Ready, Some(&ClaudeStatus::Ready), &tray, true);

        let detail = shown[0].detail.as_deref().unwrap();
        assert!(detail.contains("leaves Concierge running"), "{detail}");
        assert!(detail.contains("Ctrl+Q"), "{detail}");
    }

    #[test]
    fn the_last_window_closing_ends_the_app_only_when_nothing_brings_it_back() {
        let missing = Tray::Unavailable {
            reason: String::new(),
        };
        let unavailable = Hotkey::Unavailable {
            reason: String::new(),
        };

        assert!(!can_return(&missing, &unavailable, false));
        assert!(!can_return(&missing, &Hotkey::Off, false));
        // A second launch reaches it over D-Bus whatever else is missing.
        assert!(can_return(&missing, &unavailable, true));
        assert!(can_return(&missing, &bound(), false));
        assert!(can_return(&Tray::Shown, &unavailable, false));
        // Still setting up counts as a way back.
        assert!(can_return(&Tray::Starting, &unavailable, false));
        assert!(can_return(&missing, &Hotkey::Starting, false));
    }

    #[test]
    fn a_missing_shortcut_portal_says_to_bind_the_fallback_command() {
        let notice = hotkey_notice(&Hotkey::Unavailable {
            reason: "the desktop has no GlobalShortcuts portal".to_owned(),
        })
        .unwrap();

        assert!(
            notice
                .detail
                .as_deref()
                .unwrap()
                .contains("concierge-linux --quick-panel")
        );
        assert_eq!(notice.remedy, Some(Remedy::HideHotkeyNotice));
    }

    #[test]
    fn a_bound_or_switched_off_hotkey_says_nothing() {
        for hotkey in [Hotkey::Starting, bound(), Hotkey::Off] {
            assert_eq!(hotkey_notice(&hotkey), None);
        }
    }

    #[test]
    fn a_bound_hotkey_tells_each_shortcuts_keys() {
        assert_eq!(bound().trigger("quick-panel"), Some("Ctrl+Alt+Space"));
        assert_eq!(bound().trigger("send-selection"), None);
        assert_eq!(Hotkey::Starting.trigger("quick-panel"), None);
    }
}
