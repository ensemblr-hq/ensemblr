//! The tray icon, over the `StatusNotifierItem` D-Bus protocol.
//!
//! KDE Plasma, most wlroots bars and Hyprland's Waybar host it out of the
//! box. GNOME needs the `AppIndicator` extension; without a host the tray
//! can't register, and the Main window says so.

use std::time::Duration;

use ksni::menu::{MenuItem, StandardItem};
use ksni::{Icon, OfflineReason, ToolTip, TrayMethods};
use tokio::sync::mpsc::UnboundedSender;

use crate::command::UiCommand;

/// What the tray tells the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayEvent {
    /// The desktop shows the icon.
    Shown,
    /// The icon couldn't be registered.
    Unavailable(String),
    /// The user clicked the icon or chose an item that opens something.
    Command(UiCommand),
    /// The user chose "Quit".
    Quit,
}

/// The size of the icon the tray draws, in pixels.
const ICON_SIZE: i32 = 32;

struct ConciergeTray {
    events: UnboundedSender<TrayEvent>,
}

impl ConciergeTray {
    fn send(&self, event: TrayEvent) {
        // The app quitting closes the channel; the tray goes with it.
        let _gone = self.events.send(event);
    }

    fn item(label: &str, event: TrayEvent) -> MenuItem<Self> {
        StandardItem {
            label: label.to_owned(),
            activate: Box::new(move |tray: &mut Self| tray.send(event.clone())),
            ..StandardItem::default()
        }
        .into()
    }
}

impl ksni::Tray for ConciergeTray {
    fn id(&self) -> String {
        "concierge".to_owned()
    }

    fn title(&self) -> String {
        "Concierge".to_owned()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Concierge".to_owned(),
            ..ToolTip::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![icon()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayEvent::Command(UiCommand::OpenMain));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            Self::item("Open Concierge", TrayEvent::Command(UiCommand::OpenMain)),
            Self::item("Quick panel", TrayEvent::Command(UiCommand::OpenQuickPanel)),
            Self::item("New Chat", TrayEvent::Command(UiCommand::NewChat)),
            MenuItem::Separator,
            Self::item("Quit", TrayEvent::Quit),
        ]
    }

    // The panel restarting takes the icon away until it comes back; the
    // app must not leave itself unreachable meanwhile.
    fn watcher_offline(&self, reason: OfflineReason) -> bool {
        tracing::warn!(?reason, "the tray's host went away");
        self.send(TrayEvent::Unavailable(
            "the panel that shows tray icons went away".to_owned(),
        ));
        true
    }

    fn watcher_online(&self) {
        tracing::info!("the tray's host is back");
        self.send(TrayEvent::Shown);
    }
}

/// How many times the tray tries to register before it gives up. At login
/// the app can start before the panel that hosts tray icons.
const ATTEMPTS: u32 = 6;

/// How long it waits between two attempts.
const PAUSE: Duration = Duration::from_secs(2);

/// Registers the tray icon, then reports whether it is shown. The icon
/// stays up until the runtime stops. Call it on the tokio runtime.
pub(crate) async fn run(events: UnboundedSender<TrayEvent>) {
    for attempt in 1..=ATTEMPTS {
        let tray = ConciergeTray {
            events: events.clone(),
        };
        match tray.spawn().await {
            Ok(_handle) => {
                tracing::info!("the tray icon is up");
                let _gone = events.send(TrayEvent::Shown);
                // Holding the handle keeps the icon up until the runtime
                // stops.
                std::future::pending::<()>().await;
            }
            Err(error) if attempt < ATTEMPTS => {
                tracing::debug!(%error, attempt, "the tray icon isn't up yet");
                tokio::time::sleep(PAUSE).await;
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't register the tray icon");
                let _gone = events.send(TrayEvent::Unavailable(error.to_string()));
            }
        }
    }
}

/// A filled circle with a ring around it, drawn in ARGB32 so the tray needs
/// no icon theme. Phase 11 ships a real icon with the package.
fn icon() -> Icon {
    let size = ICON_SIZE;
    let centre = f64::from(size - 1) / 2.0;
    let mut data = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let distance = (f64::from(x) - centre).hypot(f64::from(y) - centre);
            let alpha: u8 = if distance <= 6.5 || (10.5..=14.5).contains(&distance) {
                0xff
            } else {
                0
            };
            data.extend_from_slice(&[alpha, 0xe8, 0x8a, 0x3c]);
        }
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}
