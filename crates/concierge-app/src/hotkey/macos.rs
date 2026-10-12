//! The global hotkey on macOS: [`SHORTCUTS`] registered with the system
//! through `RegisterEventHotKey`, which the `global-hotkey` crate wraps
//! (ADR 0063). It needs no Accessibility permission. The keys are the ones
//! each shortcut suggests, ⌃⌥Space for the Quick panel; macOS has no
//! settings of its own for another app's hotkeys, so Settings can't change
//! them yet.
//!
//! The system hands presses to the main thread's event loop, so the manager
//! is made there, in [`start`], and lives as long as the app. A key another
//! app already holds leaves that one shortcut without keys.

use std::env;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui::{App, AppContext as _, Global};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::symbols::mac_keys;
use super::{HotkeyEvent, HotkeyRequest, OFF_SWITCH, SHORTCUTS, command_for};
use crate::command::{Received, Source};
use crate::model::status::Trigger;
use crate::runtime::Io;

/// What Settings hears when asked to change the keys.
const NOT_CONFIGURABLE: &str = "macOS has no settings for another app's hotkeys";

/// The registered hotkeys, kept for as long as the app runs: dropping the
/// manager stops the presses.
struct Registered {
    _manager: GlobalHotKeyManager,
}

impl Global for Registered {}

/// Registers [`SHORTCUTS`] and hands back what happened to them, then every
/// press. Call it on the main thread, once.
pub(crate) fn start(
    _io: &Io,
    mut requests: UnboundedReceiver<HotkeyRequest>,
    cx: &mut App,
) -> UnboundedReceiver<HotkeyEvent> {
    let (events, receiver) = mpsc::unbounded_channel();
    if env::var_os(OFF_SWITCH).is_some() {
        tracing::info!("{OFF_SWITCH} is set; not registering a global hotkey");
        let _gone = events.send(HotkeyEvent::Off);
        return receiver;
    }
    match register(&events) {
        Ok((manager, triggers)) => {
            cx.set_global(Registered { _manager: manager });
            let _gone = events.send(HotkeyEvent::Bound {
                triggers,
                configurable: false,
                fresh: true,
            });
        }
        Err(reason) => {
            tracing::warn!(%reason, "couldn't register the global hotkey");
            let _gone = events.send(HotkeyEvent::Unavailable(reason));
        }
    }
    // Settings hides its Change button while the keys aren't configurable,
    // so a request is unexpected; it is answered all the same.
    cx.background_spawn(async move {
        while let Some(HotkeyRequest::Configure) = requests.recv().await {
            if events
                .send(HotkeyEvent::ConfigureFailed(NOT_CONFIGURABLE.to_owned()))
                .is_err()
            {
                return;
            }
        }
    })
    .detach();
    receiver
}

/// Registers each of [`SHORTCUTS`] on its suggested keys and sends every
/// press to `events`. Returns the manager that holds them, and the keys of
/// each, empty for one whose keys another app holds; or why none could be
/// registered.
fn register(
    events: &UnboundedSender<HotkeyEvent>,
) -> Result<(GlobalHotKeyManager, Vec<Trigger>), String> {
    let manager = GlobalHotKeyManager::new()
        .map_err(|error| format!("the system refused to watch for hotkeys ({error})"))?;
    let mut triggers = Vec::with_capacity(SHORTCUTS.len());
    // Each registered hotkey's id, and the id of the shortcut it is.
    let mut registered_ids: Vec<(u32, &str)> = Vec::with_capacity(SHORTCUTS.len());
    let mut refused = Vec::new();
    for shortcut in SHORTCUTS {
        let registered = shortcut
            .preferred_trigger
            .parse::<HotKey>()
            .map_err(|error| error.to_string())
            .and_then(|hotkey| {
                manager
                    .register(hotkey)
                    .map(|()| hotkey)
                    .map_err(|error| error.to_string())
            });
        let keys = match registered {
            Ok(hotkey) => {
                registered_ids.push((hotkey.id(), shortcut.id));
                let keys = mac_keys(shortcut.preferred_trigger);
                tracing::info!(id = shortcut.id, %keys, "registered a global hotkey");
                keys
            }
            Err(error) => {
                tracing::warn!(id = shortcut.id, %error, "couldn't register a global hotkey");
                refused.push(error);
                String::new()
            }
        };
        triggers.push(Trigger {
            id: shortcut.id.to_owned(),
            keys,
        });
    }
    if registered_ids.is_empty() {
        return Err(format!(
            "another app holds the keys ({})",
            refused.join("; ")
        ));
    }
    let presses = events.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() != HotKeyState::Pressed {
            return;
        }
        let shortcut = registered_ids
            .iter()
            .find(|(id, _)| *id == event.id())
            .and_then(|(_, shortcut)| command_for(shortcut));
        let Some(command) = shortcut else {
            return;
        };
        // Stamped before anything else, for the latency log.
        let received = Received::now(command, Source::Hotkey);
        let _gone = presses.send(HotkeyEvent::Pressed(received));
    }));
    Ok((manager, triggers))
}
