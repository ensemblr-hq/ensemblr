//! Where the UI stands with the daemon, `claude`, the tray and the global
//! hotkey, and the notices that tell the user what to do about it.

use concierge_client::{ClaudeCheck, ClaudeStatus, ClientError};

use super::service::{ServiceStart, start_notice};
use super::setup::setup;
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
    if *connection == Connection::Ready && setup(connection, claude).is_none() {
        notices.extend(claude.into_iter().flat_map(claude_notices));
    }
    if let Tray::Unavailable { reason } = tray {
        notices.push(Notice::new(
            Severity::Warning,
            TRAY_MISSING,
            Some(format!("{} ({reason})", tray_consequence(can_return))),
            None,
        ));
    }
    notices
}

/// The headline when the tray icon, or on macOS the menu-bar icon, is
/// missing.
const TRAY_MISSING: &str = if cfg!(target_os = "macos") {
    "Concierge couldn't add its menu-bar icon."
} else {
    "Concierge couldn't add its tray icon."
};

/// What a missing tray icon means for closing the Main window, and what
/// brings the icon back where the desktop can.
const fn tray_consequence(can_return: bool) -> &'static str {
    if cfg!(target_os = "macos") {
        return if can_return {
            "Closing this window leaves Concierge running. Click its Dock icon to open this \
             window, and quit it from the Dock icon's menu."
        } else {
            "Closing this window quits Concierge."
        };
    }
    if can_return {
        "Closing this window leaves Concierge running. Start Concierge again to open \
         this window, and quit it with Ctrl+Q. On GNOME, install and turn on the \
         AppIndicator extension to get a tray icon."
    } else {
        "Closing this window quits Concierge. On GNOME, install and turn on the \
         AppIndicator extension, then start Concierge again."
    }
}

/// What the Main window says when the global hotkey couldn't be bound: how
/// to bind the fallback in the compositor instead.
pub(crate) fn hotkey_notice(hotkey: &Hotkey) -> Option<Notice> {
    let Hotkey::Unavailable { reason } = hotkey else {
        return None;
    };
    let instead = if cfg!(target_os = "macos") {
        "The Quick panel still opens from the menu-bar icon."
    } else {
        "To open the Quick panel from the keyboard, bind \"concierge-app --quick-panel\" \
         to a key in your desktop's keyboard settings or your compositor's config."
    };
    Some(Notice::new(
        Severity::Info,
        "Concierge couldn't set up its keyboard shortcut.",
        Some(format!("{instead} ({reason})")),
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
            Some(format!("{}. Concierge keeps trying.", capitalised(message))),
            Some(Remedy::Reconnect),
        ),
        Connection::Unanswered { message } => Notice::new(
            Severity::Error,
            "The Concierge daemon didn't answer properly.",
            Some(format!(
                "{}. Concierge keeps trying. Restarting the daemon stops working Tasks; they \
                 continue with your next message.",
                capitalised(message).trim_end_matches('.')
            )),
            Some(Remedy::Reconnect),
        )
        .also(Remedy::RestartService),
        Connection::Incompatible { daemon, reason } => incompatible_notice(*daemon, reason),
        Connection::Failed { message } => Notice::new(
            Severity::Error,
            "Concierge can't talk to its daemon.",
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
            "Concierge couldn't tell whether Claude Code is signed in.",
            Some(capitalised(message)),
            Some(Remedy::CheckClaude),
        ));
    }
    if check.outdated {
        let oldest = &check.oldest_supported;
        let title = check.version.as_ref().map_or_else(
            || format!("This Claude Code is older than {oldest}, the oldest version Concierge supports."),
            |version| format!("Claude Code {version} is older than {oldest}, the oldest version Concierge supports."),
        );
        notices.push(Notice::new(
            Severity::Warning,
            &title,
            Some(
                "Update it with \"claude update\", or the way you installed it, then check again."
                    .to_owned(),
            ),
            Some(Remedy::CheckClaude),
        ));
    }
    notices
}

/// What the Main window says when the daemon couldn't be asked about
/// `claude` at all, such as a request that timed out.
pub(crate) fn claude_failure_notice(message: &str) -> Notice {
    Notice::new(
        Severity::Warning,
        "Concierge couldn't ask its daemon about Claude Code.",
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
mod tests {
    use std::io;
    use std::path::PathBuf;

    use concierge_client::{
        ClaudeCheck, ClaudeStatus, ClientError, PROTOCOL_VERSION, SocketPathError,
    };

    use super::{
        Connection, Hotkey, Remedy, Severity, Tray, Trigger, can_return, dock_icon, hotkey_notice,
        notices,
    };
    use crate::model::service::ServiceStart;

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
        let shown = notices(&connection, None, None, &Tray::Shown, true);
        assert_eq!(
            shown[0].title,
            "The Concierge daemon didn't answer properly."
        );
        // Starting a daemon that runs does nothing; restarting it may help.
        let started = notices(
            &connection,
            Some(&ServiceStart::Idle),
            None,
            &Tray::Shown,
            true,
        );
        assert_eq!(started, shown);
        assert_eq!(shown[0].remedy, Some(Remedy::Reconnect));
        assert_eq!(shown[0].also, Some(Remedy::RestartService));
    }

    #[test]
    fn a_daemon_that_isnt_running_is_retried_and_says_where_nothing_answers() {
        let connection = Connection::failed(&unreachable());

        assert!(connection.retries());
        let shown = notices(&connection, None, None, &Tray::Shown, true);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].severity, Severity::Error);
        assert_eq!(shown[0].remedy, Some(Remedy::Reconnect));
        assert_eq!(
            shown[0].detail.as_deref(),
            Some(
                "Nothing answers at /run/user/1000/concierge/daemon.sock. Concierge keeps trying."
            )
        );
    }

    #[test]
    fn a_daemon_the_app_starts_says_so_instead() {
        let connection = Connection::failed(&unreachable());

        let shown = notices(
            &connection,
            Some(&ServiceStart::Idle.asking()),
            None,
            &Tray::Shown,
            true,
        );

        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].title, "Starting the Concierge daemon…");
    }

    #[test]
    fn a_version_mismatch_isnt_retried_and_says_which_side_is_older() {
        let connection = Connection::failed(&ClientError::Incompatible {
            daemon: PROTOCOL_VERSION + 4,
            reason: "Update whichever is older.".to_owned(),
        });

        assert!(!connection.retries());
        let shown = notices(&connection, None, None, &Tray::Shown, true);
        assert_eq!(
            shown[0].title,
            "This app is older than the Concierge daemon."
        );
    }

    fn check(status: ClaudeStatus) -> ClaudeCheck {
        ClaudeCheck {
            status,
            program: Some(PathBuf::from("/home/ada/.local/bin/claude")),
            version: Some("2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: None,
            sign_in: None,
            restarting: false,
        }
    }

    #[test]
    fn a_missing_or_signed_out_claude_is_left_to_the_setup_screen() {
        for status in [ClaudeStatus::LoggedOut, ClaudeStatus::Missing] {
            let shown = notices(
                &Connection::Ready,
                None,
                Some(&check(status)),
                &Tray::Shown,
                true,
            );
            assert_eq!(shown, []);
        }
    }

    #[test]
    fn a_claude_that_couldnt_be_checked_says_so_once_the_daemon_answers() {
        let unknown = check(ClaudeStatus::Unknown {
            message: "claude auth status timed out".to_owned(),
        });

        let ready = notices(&Connection::Ready, None, Some(&unknown), &Tray::Shown, true);
        assert_eq!(ready.len(), 1);
        assert_eq!(
            ready[0].title,
            "Concierge couldn't tell whether Claude Code is signed in."
        );
        assert_eq!(
            ready[0].detail.as_deref(),
            Some("Claude auth status timed out")
        );
        assert_eq!(ready[0].remedy, Some(Remedy::CheckClaude));

        let connecting = notices(
            &Connection::Connecting,
            None,
            Some(&unknown),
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
    fn an_old_claude_says_which_version_concierge_needs_and_how_to_update() {
        let mut outdated = check(ClaudeStatus::Ready);
        outdated.version = Some("2.1.250".to_owned());
        outdated.outdated = true;

        let shown = notices(
            &Connection::Ready,
            None,
            Some(&outdated),
            &Tray::Shown,
            true,
        );

        assert_eq!(shown.len(), 1);
        assert_eq!(
            shown[0].title,
            "Claude Code 2.1.250 is older than 2.1.290, the oldest version Concierge supports."
        );
        assert!(
            shown[0]
                .detail
                .as_deref()
                .unwrap()
                .contains("claude update")
        );
        assert_eq!(shown[0].remedy, Some(Remedy::CheckClaude));
    }

    #[test]
    fn a_ready_claude_and_a_shown_tray_leave_nothing_to_say() {
        assert_eq!(
            notices(
                &Connection::Ready,
                None,
                Some(&check(ClaudeStatus::Ready)),
                &Tray::Shown,
                true
            ),
            []
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_missing_tray_points_gnome_users_at_the_appindicator_extension() {
        let tray = Tray::Unavailable {
            reason: "no StatusNotifierHost exists".to_owned(),
        };

        let shown = notices(
            &Connection::Ready,
            None,
            Some(&check(ClaudeStatus::Ready)),
            &tray,
            false,
        );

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

        let shown = notices(
            &Connection::Ready,
            None,
            Some(&check(ClaudeStatus::Ready)),
            &tray,
            true,
        );

        let detail = shown[0].detail.as_deref().unwrap();
        assert!(detail.contains("leaves Concierge running"), "{detail}");
        // ⌘Q only closes the windows on macOS; the Dock icon quits.
        let quit = if cfg!(target_os = "macos") {
            "the Dock icon's menu"
        } else {
            "Ctrl+Q"
        };
        assert!(detail.contains(quit), "{detail}");
    }

    #[test]
    fn the_dock_icon_shows_while_the_main_window_is_open() {
        let missing = Tray::Unavailable {
            reason: String::new(),
        };

        assert!(dock_icon(true, &Tray::Shown));
        assert!(dock_icon(true, &Tray::Starting));
        assert!(dock_icon(true, &missing));
    }

    #[test]
    fn with_no_main_window_concierge_lives_in_the_menu_bar_while_its_icon_is_there() {
        assert!(!dock_icon(false, &Tray::Shown));
        // A hidden start doesn't flash a Dock icon while the menu-bar icon
        // goes up.
        assert!(!dock_icon(false, &Tray::Starting));
        // Without the menu-bar icon, the Dock icon is the way back.
        assert!(dock_icon(
            false,
            &Tray::Unavailable {
                reason: String::new(),
            }
        ));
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

    #[cfg(target_os = "linux")]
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
                .contains("concierge-app --quick-panel")
        );
        assert_eq!(notice.remedy, Some(Remedy::HideHotkeyNotice));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_hotkey_another_app_holds_points_at_the_menu_bar_icon() {
        let notice = hotkey_notice(&Hotkey::Unavailable {
            reason: "another app already uses ⌃⌥Space".to_owned(),
        })
        .unwrap();

        let detail = notice.detail.as_deref().unwrap();
        assert!(detail.contains("menu-bar icon"), "{detail}");
        assert!(!detail.contains("--quick-panel"), "{detail}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_missing_menu_bar_icon_names_the_dock_instead_of_gnome() {
        let tray = Tray::Unavailable {
            reason: "the status bar refused".to_owned(),
        };

        let shown = notices(
            &Connection::Ready,
            None,
            Some(&check(ClaudeStatus::Ready)),
            &tray,
            true,
        );

        assert_eq!(shown[0].title, super::TRAY_MISSING);
        let detail = shown[0].detail.as_deref().unwrap();
        assert!(detail.contains("Dock"), "{detail}");
        assert!(!detail.contains("GNOME"), "{detail}");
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
