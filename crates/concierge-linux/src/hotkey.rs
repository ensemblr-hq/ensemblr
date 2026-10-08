//! The global hotkey, over the XDG `GlobalShortcuts` portal (ADR 0020).
//!
//! KDE Plasma, GNOME 48 and later and Hyprland have the portal. The app binds
//! every shortcut in [`SHORTCUTS`] in one portal session; the desktop asks
//! the user to confirm the keys once, then reports each press. Where the
//! portal is missing, as on Sway and COSMIC, the Main window says to bind
//! `concierge-linux --quick-panel` in the compositor instead. Run it on the
//! tokio runtime.

use std::env;

use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use ashpd::{AppID, register_host_app_with_connection};
use futures_util::StreamExt as _;
use tokio::sync::mpsc::UnboundedSender;

use crate::app::APP_ID;
use crate::command::{Received, Source, UiCommand};

/// Set to anything, the app leaves the portal alone: no shortcut, and no
/// dialog asking to confirm one. A developer knob, for running a build on a
/// desktop whose shortcut settings shouldn't change, such as while measuring.
pub(crate) const OFF_SWITCH: &str = "CONCIERGE_NO_GLOBAL_SHORTCUTS";

/// A shortcut the app asks the desktop for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
pub(crate) const SHORTCUTS: &[Shortcut] = &[Shortcut {
    id: "quick-panel",
    description: "Open or close the Concierge Quick panel",
    preferred_trigger: "CTRL+ALT+space",
    command: UiCommand::ToggleQuickPanel,
}];

/// What the shortcut with `id` does, if it is one of [`SHORTCUTS`].
pub(crate) fn command_for(id: &str) -> Option<UiCommand> {
    SHORTCUTS
        .iter()
        .find(|shortcut| shortcut.id == id)
        .map(|shortcut| shortcut.command)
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

/// Binds [`SHORTCUTS`] and forwards every press until nobody listens.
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
        result = bind_and_listen(&events) => {
            if let Err(reason) = result {
                tracing::warn!(%reason, "couldn't bind the global shortcut");
                let _gone = events.send(HotkeyEvent::Unavailable(reason));
            }
        }
    }
}

async fn bind_and_listen(events: &UnboundedSender<HotkeyEvent>) -> Result<(), String> {
    // A connection of its own, on tokio. ashpd's shared one is GPUI's too,
    // and is set up by whichever asks first, on whichever runtime it runs.
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| format!("the session bus can't be reached ({error})"))?;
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
    let portal = GlobalShortcuts::with_connection(connection)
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
        return Ok(());
    }
    while let Some(pressed) = presses.next().await {
        // Stamped before anything else, for the latency log.
        let Some(command) = command_for(pressed.shortcut_id()) else {
            continue;
        };
        let received = Received::now(command, Source::Hotkey);
        if events.send(HotkeyEvent::Pressed(received)).is_err() {
            break;
        }
    }
    // The session lives as long as the shortcuts should.
    drop(session);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{SHORTCUTS, command_for};
    use crate::command::UiCommand;

    #[test]
    fn the_quick_panel_shortcut_toggles_the_quick_panel() {
        assert_eq!(
            command_for("quick-panel"),
            Some(UiCommand::ToggleQuickPanel)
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
}
