use std::io;
use std::path::PathBuf;

use concierge_client::{ClaudeCheck, ClaudeStatus, ClientError, PROTOCOL_VERSION, SocketPathError};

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
    let shown = notices(&connection, None, None, &[], &Tray::Shown, true);
    assert_eq!(shown[0].title, "Concierge isn't responding.");
    // Starting a daemon that runs does nothing; restarting it may help.
    let started = notices(
        &connection,
        Some(&ServiceStart::Idle),
        None,
        &[],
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
    let shown = notices(&connection, None, None, &[], &Tray::Shown, true);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].severity, Severity::Error);
    assert_eq!(shown[0].remedy, Some(Remedy::Reconnect));
    assert_eq!(
        shown[0].detail.as_deref(),
        Some(
            "Choose Try again, or wait: Concierge keeps trying. (Nothing answers at \
             /run/user/1000/concierge/daemon.sock)"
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
        &[],
        &Tray::Shown,
        true,
    );

    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].title, "Starting Concierge…");
}

#[test]
fn a_version_mismatch_isnt_retried_and_says_which_side_is_older() {
    let connection = Connection::failed(&ClientError::Incompatible {
        daemon: PROTOCOL_VERSION + 4,
        reason: "Update whichever is older.".to_owned(),
    });

    assert!(!connection.retries());
    let shown = notices(&connection, None, None, &[], &Tray::Shown, true);
    assert_eq!(
        shown[0].title,
        "Quit and reopen the app to use the new version."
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
        fixes: concierge_client::Fixes::default(),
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
            &[],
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

    let ready = notices(
        &Connection::Ready,
        None,
        Some(&unknown),
        &[],
        &Tray::Shown,
        true,
    );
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
        &[],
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
        &[],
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
            &[],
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
        &[],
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
        &[],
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
        &[],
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
