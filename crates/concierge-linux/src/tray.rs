//! The tray icon, over the `StatusNotifierItem` D-Bus protocol.
//!
//! KDE Plasma, most wlroots bars and Hyprland's Waybar host it out of the
//! box. GNOME needs the `AppIndicator` extension; without a host the tray
//! can't register, and the Main window says so.

use std::pin::pin;
use std::time::Duration;

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt as _;
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Handle, Icon, OfflineReason, ToolTip, TrayMethods};
use tokio::sync::mpsc::UnboundedSender;

use crate::command::UiCommand;
use crate::mark;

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

/// The sizes the tray draws its icon at, in pixels; the panel picks one.
const ICON_SIZES: [u16; 6] = [16, 22, 24, 32, 48, 64];

/// How much of the icon's side the mark leaves clear on every side.
const ICON_MARGIN: f64 = 1. / 16.;

/// The colour the tray draws the mark in, one that reads on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    /// For a dark panel.
    Light,
    /// For a light panel.
    Dark,
}

impl Glyph {
    /// Picks the colour for the panel of `desktop`, the value of
    /// `XDG_CURRENT_DESKTOP`, when it prefers `scheme`. Panels are dark
    /// unless the desktop asks for light, and GNOME's top bar is dark
    /// whatever it asks for.
    fn for_panel(scheme: ColorScheme, desktop: &str) -> Self {
        let gnome = desktop.split(':').any(|name| name == "GNOME");
        match scheme {
            ColorScheme::PreferLight if !gnome => Self::Dark,
            _ => Self::Light,
        }
    }

    const fn rgb(self) -> [u8; 3] {
        match self {
            Self::Light => [0xff, 0xff, 0xff],
            Self::Dark => [0x1d, 0x1d, 0x1f],
        }
    }
}

struct ConciergeTray {
    events: UnboundedSender<TrayEvent>,
    glyph: Glyph,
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
        ICON_SIZES
            .iter()
            .map(|&size| icon(self.glyph, size))
            .collect()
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
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    for attempt in 1..=ATTEMPTS {
        let tray = ConciergeTray {
            events: events.clone(),
            glyph: Glyph::for_panel(ColorScheme::NoPreference, &desktop),
        };
        match tray.spawn().await {
            Ok(handle) => {
                tracing::info!("the tray icon is up");
                let _gone = events.send(TrayEvent::Shown);
                if let Err(error) = follow_appearance(&handle, &desktop).await {
                    tracing::debug!(%error, "the tray icon can't follow light and dark");
                }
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

/// Keeps the icon in a colour that reads on the panel as the desktop
/// switches between light and dark, for as long as the settings portal
/// reports it. Returns when the portal can't be asked.
async fn follow_appearance(
    tray: &Handle<ConciergeTray>,
    desktop: &str,
) -> Result<(), ashpd::Error> {
    // A connection of its own, on tokio, as the global shortcut's.
    let connection = zbus::Connection::session().await?;
    let settings = Settings::with_connection(connection).await?;
    // Subscribed before reading, so a switch in between isn't missed.
    let mut changes = pin!(settings.receive_color_scheme_changed().await?);
    let mut scheme = settings.color_scheme().await?;
    loop {
        let glyph = Glyph::for_panel(scheme, desktop);
        let _gone = tray.update(|item| item.glyph = glyph).await;
        let Some(next) = changes.next().await else {
            return Ok(());
        };
        scheme = next;
    }
}

/// The mark in one colour, its lens cut out, drawn in ARGB32 so the tray
/// needs no icon theme.
fn icon(glyph: Glyph, size: u16) -> Icon {
    let [red, green, blue] = glyph.rgb();
    let data = mark::cut_out(u32::from(size), ICON_MARGIN)
        .into_iter()
        .flat_map(|alpha| [alpha, red, green, blue])
        .collect();
    Icon {
        width: i32::from(size),
        height: i32::from(size),
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_light_unless_the_desktop_prefers_light() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferDark, "KDE"),
            Glyph::Light
        );
        assert_eq!(
            Glyph::for_panel(ColorScheme::NoPreference, "KDE"),
            Glyph::Light
        );
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "KDE"),
            Glyph::Dark
        );
    }

    #[test]
    fn the_mark_stays_light_on_gnomes_top_bar() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "ubuntu:GNOME"),
            Glyph::Light
        );
    }

    #[test]
    fn each_icon_is_a_square_of_argb_pixels_in_the_glyphs_colour() {
        let icon = icon(Glyph::Dark, 22);
        assert_eq!((icon.width, icon.height), (22, 22));
        assert_eq!(icon.data.len(), 22 * 22 * 4);
        let opaque = icon.data.chunks(4).find(|pixel| pixel[0] == u8::MAX);
        assert_eq!(opaque, Some(&[u8::MAX, 0x1d, 0x1d, 0x1f][..]));
    }
}
