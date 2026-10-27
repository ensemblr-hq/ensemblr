//! The tray icon on Linux, over the `StatusNotifierItem` D-Bus protocol.
//!
//! KDE Plasma, most wlroots bars and Hyprland's Waybar host it out of the
//! box. GNOME needs the `AppIndicator` extension; without a host the tray
//! can't register, and the app hears [`TrayEvent::Unavailable`].

use std::pin::pin;
use std::time::Duration;

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt as _;
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Handle, Icon, OfflineReason, Status, ToolTip, TrayMethods};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::watch;

use super::{TrayEvent, TrayItem, TraySpec, TrayState};

/// The sizes the tray draws its icon at, in pixels; the panel picks one.
const ICON_SIZES: [u16; 6] = [16, 22, 24, 32, 48, 64];

/// How much of the icon's side the glyph leaves clear on every side.
const ICON_MARGIN: f64 = 1. / 16.;

/// The settings portal's namespace and key for Plasma's global theme.
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const LOOK_AND_FEEL: &str = "LookAndFeelPackage";

/// Plasma's Breeze Twilight: light apps, so the portal says light, on a
/// dark panel.
const TWILIGHT: &str = "org.kde.breezetwilight.desktop";

/// How many times the tray tries to register before it gives up. At login
/// the app can start before the panel that hosts tray icons.
const ATTEMPTS: u32 = 6;

/// How long it waits between two attempts.
const PAUSE: Duration = Duration::from_secs(2);

/// The colour the tray draws the glyph in, one that reads on the panel.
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

struct TrayIcon {
    spec: TraySpec,
    events: UnboundedSender<TrayEvent>,
    glyph: Glyph,
    state: TrayState,
}

impl TrayIcon {
    fn send(&self, event: TrayEvent) {
        // The app quitting closes the channel; the tray goes with it.
        let _gone = self.events.send(event);
    }
}

impl ksni::Tray for TrayIcon {
    fn id(&self) -> String {
        self.spec.id.to_owned()
    }

    fn title(&self) -> String {
        self.spec.title.clone()
    }

    fn status(&self) -> Status {
        if self.state.attention {
            Status::NeedsAttention
        } else {
            Status::Active
        }
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.spec.title.clone(),
            description: self.state.tooltip.clone().unwrap_or_default(),
            ..ToolTip::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        ICON_SIZES
            .iter()
            .map(|&size| icon(self.spec.glyph, self.glyph.rgb(), size))
            .collect()
    }

    fn attention_icon_pixmap(&self) -> Vec<Icon> {
        ICON_SIZES
            .iter()
            .map(|&size| icon(self.spec.glyph, self.spec.attention_rgb, size))
            .collect()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayEvent::Activated);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.state
            .menu
            .iter()
            .map(|item| match item {
                TrayItem::Action { id, label, enabled } => {
                    let id = *id;
                    StandardItem {
                        label: plain(label),
                        enabled: *enabled,
                        activate: Box::new(move |tray: &mut Self| tray.send(TrayEvent::Picked(id))),
                        ..StandardItem::default()
                    }
                    .into()
                }
                TrayItem::Separator => MenuItem::Separator,
            })
            .collect()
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

/// `label` as the menu shows it: `StatusNotifierItem` menus take an
/// underscore for an access key, so a name's own underscores are doubled.
fn plain(label: &str) -> String {
    label.replace('_', "__")
}

/// What the tray icon reports, and the future that registers it and keeps
/// it up.
pub(super) fn start(
    spec: TraySpec,
    state: watch::Receiver<TrayState>,
) -> (
    UnboundedReceiver<TrayEvent>,
    impl Future<Output = ()> + Send + 'static,
) {
    let (events, received) = mpsc::unbounded_channel();
    (received, run(spec, events, state))
}

/// Registers the tray icon, then reports whether it is shown, and keeps it
/// showing what `state` holds. It never ends: the icon stays up until the
/// runtime it runs on stops.
async fn run(
    spec: TraySpec,
    events: UnboundedSender<TrayEvent>,
    state: watch::Receiver<TrayState>,
) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    for attempt in 1..=ATTEMPTS {
        let tray = TrayIcon {
            spec: spec.clone(),
            events: events.clone(),
            glyph: Glyph::for_panel(ColorScheme::NoPreference, &desktop, ""),
            state: state.borrow().clone(),
        };
        match tray.spawn().await {
            Ok(handle) => {
                tracing::info!(id = spec.id, "the tray icon is up");
                let _gone = events.send(TrayEvent::Shown);
                let appearance = async {
                    if let Err(error) = follow_appearance(&handle, &desktop).await {
                        tracing::debug!(%error, "the tray icon can't follow light and dark");
                    }
                };
                tokio::join!(appearance, follow_state(&handle, state.clone()));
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
async fn follow_appearance(tray: &Handle<TrayIcon>, desktop: &str) -> Result<(), ashpd::Error> {
    // A connection of its own, on tokio.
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

/// Keeps the icon showing what `state` holds, for as long as the app sends
/// it.
async fn follow_state(tray: &Handle<TrayIcon>, mut state: watch::Receiver<TrayState>) {
    loop {
        let now = state.borrow_and_update().clone();
        let _gone = tray.update(|item| item.state = now).await;
        if state.changed().await.is_err() {
            return;
        }
    }
}

/// The glyph in `[red, green, blue]`, drawn in ARGB32 so the tray needs no
/// icon theme.
fn icon(glyph: fn(u32, f64) -> Vec<u8>, [red, green, blue]: [u8; 3], size: u16) -> Icon {
    let data = glyph(u32::from(size), ICON_MARGIN)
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
    fn the_glyph_is_light_unless_the_desktop_prefers_light() {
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
    fn the_glyph_stays_light_on_gnomes_top_bar() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "ubuntu:GNOME", ""),
            Glyph::Light
        );
    }

    #[test]
    fn the_glyph_stays_light_on_breeze_twilights_dark_panel() {
        assert_eq!(
            Glyph::for_panel(ColorScheme::PreferLight, "KDE", TWILIGHT),
            Glyph::Light
        );
    }

    /// A square half covered: its left half opaque.
    fn half(size: u32, _margin: f64) -> Vec<u8> {
        (0..size * size)
            .map(|pixel| if pixel % size < size / 2 { u8::MAX } else { 0 })
            .collect()
    }

    #[test]
    fn each_icon_is_a_square_of_argb_pixels_in_the_glyphs_colour() {
        let icon = icon(half, Glyph::Dark.rgb(), 22);
        assert_eq!((icon.width, icon.height), (22, 22));
        assert_eq!(icon.data.len(), 22 * 22 * 4);
        let opaque = icon.data.chunks(4).find(|pixel| pixel[0] == u8::MAX);
        assert_eq!(opaque, Some(&[u8::MAX, 0x1d, 0x1d, 0x1f][..]));
    }

    #[test]
    fn a_names_underscores_stay_in_the_menu() {
        assert_eq!(plain("fix_the_build"), "fix__the__build");
        assert_eq!(plain("Open Ensemblr"), "Open Ensemblr");
    }
}
