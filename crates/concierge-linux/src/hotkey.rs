//! The global hotkey, over the XDG `GlobalShortcuts` portal (ADR 0020).
//!
//! KDE Plasma, GNOME 48 and later and Hyprland have the portal. The app binds
//! every shortcut in [`SHORTCUTS`] in one portal session; the desktop asks
//! the user to confirm the keys once, then reports each press. Where the
//! portal is missing, as on Sway and COSMIC, the Main window says to bind
//! `concierge-linux --quick-panel` in the compositor instead, and
//! `concierge-linux --share-selection` stands in for the second shortcut.
//! Run it on the tokio runtime.

use std::env;

use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use ashpd::{AppID, register_host_app_with_connection};
use futures_util::StreamExt as _;
use tokio::sync::mpsc::UnboundedSender;
use zbus::fdo::{DBusProxy, NameOwnerChangedStream};

use crate::app::APP_ID;
use crate::command::{Received, Source, UiCommand};

/// Set to anything, the app leaves the portal alone: no shortcut, and no
/// dialog asking to confirm one. A developer knob, for running a build on a
/// desktop whose shortcut settings shouldn't change, such as while measuring.
pub(crate) const OFF_SWITCH: &str = "CONCIERGE_NO_GLOBAL_SHORTCUTS";

/// A shortcut the app asks the desktop for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shortcut {
    /// The id the portal reports presses by. Keep it stable: the desktop
    /// remembers the keys the user chose under it.
    pub(crate) id: &'static str,
    /// What the desktop's shortcut settings call it.
    pub(crate) description: &'static str,
    /// The keys suggested, in the XDG shortcuts notation. The desktop may
    /// pick others, and the user can change them.
    pub(crate) preferred_trigger: &'static str,
    /// What a press does.
    pub(crate) command: UiCommand,
}

/// Every global shortcut, bound together.
pub(crate) const SHORTCUTS: &[Shortcut] = &[
    Shortcut {
        id: "quick-panel",
        description: "Open or close the Concierge Quick panel",
        preferred_trigger: "CTRL+ALT+space",
        command: UiCommand::ToggleQuickPanel,
    },
    // The Share picker opens first and reads the selection once it has the
    // keyboard: on Wayland only the focused client gets it (ADR 0038).
    Shortcut {
        id: "share-selection",
        description: "Send selection to Concierge",
        preferred_trigger: "CTRL+ALT+S",
        command: UiCommand::ShareSelection,
    },
];

/// What the shortcut with `id` does, if it is one of [`SHORTCUTS`].
pub(crate) fn command_for(id: &str) -> Option<UiCommand> {
    SHORTCUTS
        .iter()
        .find(|shortcut| shortcut.id == id)
        .map(|shortcut| shortcut.command.clone())
}

/// What binding the shortcuts reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HotkeyEvent {
    /// The desktop bound the shortcuts.
    Bound,
    /// The portal is missing or refused; the reason is for the notice.
    Unavailable(String),
    /// [`OFF_SWITCH`] is set.
    Off,
    /// The user pressed a shortcut.
    Pressed(Received),
}

/// The portal's well-known name on the session bus. When it changes hands the
/// desktop's portal started, or restarted, and lost every session.
const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";

/// Binds [`SHORTCUTS`] and forwards every press until nobody listens. When
/// the portal is missing or goes away it says so and binds again once a
/// portal takes its name, so one that starts late at login, or restarts,
/// still gets the shortcut.
pub(crate) async fn run(events: UnboundedSender<HotkeyEvent>) {
    if env::var_os(OFF_SWITCH).is_some() {
        tracing::info!("{OFF_SWITCH} is set; not binding a global shortcut");
        let _gone = events.send(HotkeyEvent::Off);
        return;
    }
    // Waiting on the portal is cancel safe, so stop the moment nobody
    // listens.
    tokio::select! {
        () = events.closed() => {}
        () = keep_bound(&events) => {}
    }
}

/// What ended a try at holding the shortcuts.
enum Ended {
    /// Nobody listens to the app's events any more.
    Closed,
    /// The portal couldn't bind, or stopped sending presses.
    Failed(String),
    /// A portal took the name: the session this one bound is gone.
    PortalRestarted,
}

async fn keep_bound(events: &UnboundedSender<HotkeyEvent>) {
    // A connection of its own, on tokio. ashpd's shared one is GPUI's too,
    // and is set up by whichever asks first, on whichever runtime it runs.
    let connection = match zbus::Connection::session().await {
        Ok(connection) => connection,
        Err(error) => {
            let reason = format!("the session bus can't be reached ({error})");
            tracing::warn!(%reason, "couldn't bind the global shortcut");
            let _gone = events.send(HotkeyEvent::Unavailable(reason));
            return;
        }
    };
    // Watched from the start, so a portal arriving while binding isn't missed.
    let Some(mut owners) = watch_portal(&connection).await else {
        hold_once(&connection, events).await;
        return;
    };
    loop {
        let ended = tokio::select! {
            ended = bind_and_listen(&connection, events) => ended,
            () = portal_took_over(&mut owners) => Ended::PortalRestarted,
        };
        match ended {
            Ended::Closed => return,
            Ended::PortalRestarted => {
                tracing::info!("the portal restarted; binding the global shortcut again");
            }
            Ended::Failed(reason) => {
                tracing::warn!(%reason, "couldn't bind the global shortcut");
                if events.send(HotkeyEvent::Unavailable(reason)).is_err() {
                    return;
                }
                // Nothing to try again until there is a portal to try with.
                portal_took_over(&mut owners).await;
                tracing::info!("a portal appeared; binding the global shortcut");
            }
        }
    }
}

/// Binds once, for a bus that won't say when the portal changes.
async fn hold_once(connection: &zbus::Connection, events: &UnboundedSender<HotkeyEvent>) {
    if let Ended::Failed(reason) = bind_and_listen(connection, events).await {
        tracing::warn!(%reason, "couldn't bind the global shortcut");
        let _gone = events.send(HotkeyEvent::Unavailable(reason));
    }
}

/// The stream of the portal's name changing hands.
async fn watch_portal(connection: &zbus::Connection) -> Option<NameOwnerChangedStream> {
    let bus = DBusProxy::new(connection).await.ok()?;
    bus.receive_name_owner_changed_with_args(&[(0, PORTAL_NAME)])
        .await
        .ok()
}

/// Waits for a portal to take the name, which is also what a portal that
/// restarted does. Never returns if the bus stops reporting.
async fn portal_took_over(owners: &mut NameOwnerChangedStream) {
    while let Some(change) = owners.next().await {
        let owned = change
            .args()
            .is_ok_and(|args| args.new_owner().as_ref().is_some());
        if owned {
            return;
        }
    }
    std::future::pending::<()>().await;
}

async fn bind_and_listen(
    connection: &zbus::Connection,
    events: &UnboundedSender<HotkeyEvent>,
) -> Ended {
    match bind(connection, events).await {
        Ok(ended) => ended,
        Err(reason) => Ended::Failed(reason),
    }
}

async fn bind(
    connection: &zbus::Connection,
    events: &UnboundedSender<HotkeyEvent>,
) -> Result<Ended, String> {
    // An app outside Flatpak tells the portal who it is first, on the
    // connection it then uses. Portals older than the Registry interface
    // don't need it, so a failure here isn't one.
    match APP_ID.parse::<AppID>() {
        Ok(app_id) => {
            if let Err(error) = register_host_app_with_connection(connection.clone(), app_id).await
            {
                tracing::debug!(%error, "the portal didn't take the app id");
            }
        }
        Err(error) => tracing::debug!(%error, "the app id isn't one the portal takes"),
    }
    let portal = GlobalShortcuts::with_connection(connection.clone())
        .await
        .map_err(|error| format!("the desktop has no GlobalShortcuts portal ({error})"))?;
    let session = portal
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|error| error.to_string())?;
    // Listen before binding, so no press is lost in between.
    let mut presses = portal
        .receive_activated()
        .await
        .map_err(|error| error.to_string())?;
    let wanted: Vec<NewShortcut> = SHORTCUTS
        .iter()
        .map(|shortcut| {
            NewShortcut::new(shortcut.id, shortcut.description)
                .preferred_trigger(shortcut.preferred_trigger)
        })
        .collect();
    let bound = portal
        .bind_shortcuts(&session, &wanted, None, BindShortcutsOptions::default())
        .await
        .and_then(|request| request.response())
        .map_err(|error| error.to_string())?;
    if bound.shortcuts().is_empty() {
        return Err("the desktop bound no shortcut".to_owned());
    }
    for shortcut in bound.shortcuts() {
        tracing::info!(
            id = shortcut.id(),
            trigger = shortcut.trigger_description(),
            "bound a global shortcut"
        );
    }
    if events.send(HotkeyEvent::Bound).is_err() {
        return Ok(Ended::Closed);
    }
    while let Some(pressed) = presses.next().await {
        // Stamped before anything else, for the latency log.
        let Some(command) = command_for(pressed.shortcut_id()) else {
            continue;
        };
        let received = Received::now(command, Source::Hotkey);
        if events.send(HotkeyEvent::Pressed(received)).is_err() {
            return Ok(Ended::Closed);
        }
    }
    // The session lives as long as the shortcuts should. A stream that ends
    // means the portal stopped serving it, so the shortcut is gone.
    drop(session);
    Err(STREAM_ENDED.to_owned())
}

/// Why the hotkey notice says the shortcut stopped working.
const STREAM_ENDED: &str = "the desktop stopped reporting shortcut presses";

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use std::time::Duration;

    use tokio::time::timeout;

    use super::{PORTAL_NAME, SHORTCUTS, command_for, portal_took_over, watch_portal};
    use crate::command::UiCommand;
    use crate::test_bus::PrivateBus;

    #[test]
    fn the_quick_panel_shortcut_toggles_the_quick_panel() {
        assert_eq!(
            command_for("quick-panel"),
            Some(UiCommand::ToggleQuickPanel)
        );
    }

    #[test]
    fn the_selection_shortcut_opens_the_share_picker_for_the_selection() {
        assert_eq!(
            command_for("share-selection"),
            Some(UiCommand::ShareSelection)
        );
    }

    #[test]
    fn a_shortcut_the_app_never_bound_does_nothing() {
        assert_eq!(command_for("computer-use"), None);
        assert_eq!(command_for(""), None);
    }

    #[test]
    fn every_shortcut_has_its_own_id() {
        let ids: HashSet<_> = SHORTCUTS.iter().map(|shortcut| shortcut.id).collect();
        assert_eq!(ids.len(), SHORTCUTS.len());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_portal_taking_its_name_is_what_ends_the_wait_not_one_leaving_it() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let watcher = bus.connect().await;
        let mut owners = watch_portal(&watcher).await.unwrap();
        let portal = bus.connect().await;
        portal.request_name(PORTAL_NAME).await.unwrap();

        timeout(Duration::from_secs(5), portal_took_over(&mut owners))
            .await
            .expect("a portal appearing ends the wait");

        // Going away is not coming back.
        drop(portal);
        let waited = timeout(Duration::from_millis(300), portal_took_over(&mut owners)).await;
        assert!(waited.is_err(), "a portal leaving ended the wait");
    }
}
