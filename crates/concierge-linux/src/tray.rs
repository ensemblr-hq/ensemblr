//! The tray icon, over the `StatusNotifierItem` D-Bus protocol.
//!
//! KDE Plasma, most wlroots bars and Hyprland's Waybar host it out of the
//! box. GNOME needs the `AppIndicator` extension; without a host the tray
//! can't register, and the Main window says so.
//!
//! While a Task waits for the user, to allow something or to answer
//! Claude's Questions, the icon asks for attention: the mark turns the
//! brand's orange and the tooltip says how many Tasks wait.

use std::pin::pin;
use std::time::Duration;

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt as _;
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Handle, Icon, OfflineReason, Status, ToolTip, TrayMethods};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;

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

/// The settings portal's namespace and key for Plasma's global theme.
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const LOOK_AND_FEEL: &str = "LookAndFeelPackage";

/// Plasma's Breeze Twilight: light apps, so the portal says light, on a
/// dark panel.
const TWILIGHT: &str = "org.kde.breezetwilight.desktop";

/// The mark's colour while a Task waits for the user: the brand's orange,
/// which reads on light and dark panels alike.
const ATTENTION_RGB: [u8; 3] = [0xe8, 0x8c, 0x3b];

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
    /// `XDG_CURRENT_DESKTOP`, when it prefers `scheme` and Plasma's global
    /// theme is `look_and_feel` (empty elsewhere). Panels are dark unless
    /// the desktop asks for light. GNOME's top bar is dark whatever it asks
    /// for, and so is Breeze Twilight's panel.
    fn for_panel(scheme: ColorScheme, desktop: &str, look_and_feel: &str) -> Self {
        let gnome = desktop.split(':').any(|name| name == "GNOME");
        let twilight = look_and_feel == TWILIGHT;
        match scheme {
            ColorScheme::PreferLight if !gnome && !twilight => Self::Dark,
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
    /// How many Tasks wait for the user.
    waiting: usize,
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

    fn status(&self) -> Status {
        if self.waiting > 0 {
            Status::NeedsAttention
        } else {
            Status::Active
        }
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Concierge".to_owned(),
            description: waiting_note(self.waiting).unwrap_or_default(),
            ..ToolTip::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        ICON_SIZES
            .iter()
            .map(|&size| icon(self.glyph.rgb(), size))
            .collect()
    }

    fn attention_icon_pixmap(&self) -> Vec<Icon> {
        ICON_SIZES
            .iter()
            .map(|&size| icon(ATTENTION_RGB, size))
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

/// What the tooltip says while `waiting` Tasks wait for the user, if any
/// do.
fn waiting_note(waiting: usize) -> Option<String> {
    match waiting {
        0 => None,
        1 => Some("A Task needs you".to_owned()),
        waiting => Some(format!("{waiting} Tasks need you")),
    }
}

/// Registers the tray icon, then reports whether it is shown, and asks for
/// attention while `waiting`, how many Tasks wait for the user, isn't 0.
/// The icon stays up until the runtime stops. Call it on the tokio runtime.
pub(crate) async fn run(events: UnboundedSender<TrayEvent>, waiting: watch::Receiver<usize>) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    for attempt in 1..=ATTEMPTS {
        let tray = ConciergeTray {
            events: events.clone(),
            glyph: Glyph::for_panel(ColorScheme::NoPreference, &desktop, ""),
            waiting: *waiting.borrow(),
        };
        match tray.spawn().await {
            Ok(handle) => {
                tracing::info!("the tray icon is up");
                let _gone = events.send(TrayEvent::Shown);
                let appearance = async {
                    if let Err(error) = follow_appearance(&handle, &desktop).await {
                        tracing::debug!(%error, "the tray icon can't follow light and dark");
                    }
                };
                tokio::join!(appearance, follow_waiting(&handle, waiting.clone()));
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

/// A setting the icon's colour follows.
enum Change {
    Scheme(ColorScheme),
    LookAndFeel(String),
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
    let schemes = settings
        .receive_color_scheme_changed()
        .await?
        .map(Change::Scheme);
    let looks = settings
        .receive_setting_changed_with_args::<String>(KDE_GLOBALS, LOOK_AND_FEEL)
        .await?
        .filter_map(|look| std::future::ready(look.ok()))
        .map(Change::LookAndFeel);
    let mut changes = pin!(futures_util::stream::select(schemes, looks));
    let mut scheme = settings.color_scheme().await?;
    // Only Plasma has a global theme; elsewhere the portal has no such key.
    let mut look_and_feel = settings
        .read::<String>(KDE_GLOBALS, LOOK_AND_FEEL)
        .await
        .unwrap_or_default();
    loop {
        let glyph = Glyph::for_panel(scheme, desktop, &look_and_feel);
        let _gone = tray.update(|item| item.glyph = glyph).await;
        match changes.next().await {
            Some(Change::Scheme(next)) => scheme = next,
            Some(Change::LookAndFeel(next)) => look_and_feel = next,
            None => return Ok(()),
        }
    }
}

/// Keeps the icon asking for attention while Tasks wait for the user, for
/// as long as the app reports how many do.
async fn follow_waiting(tray: &Handle<ConciergeTray>, mut waiting: watch::Receiver<usize>) {
    loop {
        let count = *waiting.borrow_and_update();
        let _gone = tray.update(|item| item.waiting = count).await;
        if waiting.changed().await.is_err() {
            return;
        }
    }
}

/// The mark in `[red, green, blue]`, its lens cut out, drawn in ARGB32 so
/// the tray needs no icon theme.
fn icon([red, green, blue]: [u8; 3], size: u16) -> Icon {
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
        let breeze = "org.kde.breeze.desktop";
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferDark, "KDE", breeze),
            Glyph::Light
        );
        assert_eq!(
            Glyph::for_panel(ColorScheme::NoPreference, "KDE", breeze),
            Glyph::Light
        );
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "KDE", breeze),
            Glyph::Dark
        );
    }

    #[test]
    fn the_mark_stays_light_on_gnomes_top_bar() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "ubuntu:GNOME", ""),
            Glyph::Light
        );
    }

    #[test]
    fn the_mark_stays_light_on_breeze_twilights_dark_panel() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "KDE", TWILIGHT),
            Glyph::Light
        );
    }

    #[test]
    fn the_tooltip_says_how_many_tasks_wait() {
        assert_eq!(waiting_note(0), None);
        assert_eq!(waiting_note(1).as_deref(), Some("A Task needs you"));
        assert_eq!(waiting_note(3).as_deref(), Some("3 Tasks need you"));
    }

    #[test]
    fn each_icon_is_a_square_of_argb_pixels_in_the_glyphs_colour() {
        let icon = icon(Glyph::Dark.rgb(), 22);
        assert_eq!((icon.width, icon.height), (22, 22));
        assert_eq!(icon.data.len(), 22 * 22 * 4);
        let opaque = icon.data.chunks(4).find(|pixel| pixel[0] == u8::MAX);
        assert_eq!(opaque, Some(&[u8::MAX, 0x1d, 0x1d, 0x1f][..]));
    }
}
