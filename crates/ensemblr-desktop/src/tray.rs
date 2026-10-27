//! The icon that keeps an app in reach with no window open: the tray icon
//! on Linux, over `StatusNotifierItem` (ksni), whose glyph follows the
//! panel's light or dark, and the menu-bar icon on macOS, an `NSStatusItem`
//! with a template image (Concierge ADR 0063). Both show the app's
//! [`TrayState`]: its menu, whether something needs the user, and a
//! tooltip.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use gpui::App;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::watch;

/// What an app's icon is.
#[derive(Debug, Clone)]
pub struct TraySpec {
    /// The icon's id, which the panel remembers its settings by: Concierge's
    /// is `concierge`, Ensemblr's its app id.
    pub id: &'static str,
    /// The icon's title, which the tooltip starts with.
    pub title: String,
    /// The glyph's coverage in a square `size` pixels wide, leaving `margin`
    /// of the side clear on every side: one alpha byte per pixel, row by
    /// row. The tray picks the margin for its platform and colours the
    /// glyph.
    pub glyph: fn(size: u32, margin: f64) -> Vec<u8>,
    /// The glyph's colour while [`TrayState::attention`] is on.
    pub attention_rgb: [u8; 3],
}

/// One item of the icon's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayItem {
    /// An item the user picks; [`TrayEvent::Picked`] carries its id.
    Action {
        /// The app's id for it.
        id: u32,
        /// What it says.
        label: String,
        /// Whether it can be picked now.
        enabled: bool,
    },
    /// A line between groups.
    Separator,
}

/// What the icon shows now. The app sends a new one through the `watch`
/// [`start`] takes whenever it changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayState {
    /// The menu, top to bottom.
    pub menu: Vec<TrayItem>,
    /// Something needs the user: the glyph takes the attention colour.
    pub attention: bool,
    /// What the tooltip adds after the title, if anything.
    pub tooltip: Option<String>,
}

/// What the icon tells the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    /// The desktop shows the icon.
    Shown,
    /// The icon couldn't be put up, or its host went away, and why: an app
    /// whose window closes then quits instead of hiding.
    Unavailable(String),
    /// The user clicked the icon itself (Linux; on macOS a click opens the
    /// menu).
    Activated,
    /// The user picked the menu item with this id.
    Picked(u32),
}

/// Puts up `spec`'s icon showing what `state` holds, and hands back what it
/// reports, and the future that keeps it up: run that on a tokio runtime
/// for as long as the app runs. On Linux it registers the icon, trying
/// again while the panel that hosts icons isn't up yet, and never ends; on
/// macOS the icon lives on the main thread, in a GPUI global, and the
/// future ends at once. Call it once, from the main thread. The icon keeps
/// what it shows once `state`'s sender is gone.
pub fn start(
    spec: TraySpec,
    state: watch::Receiver<TrayState>,
    cx: &mut App,
) -> (
    UnboundedReceiver<TrayEvent>,
    impl Future<Output = ()> + Send + 'static,
) {
    #[cfg(target_os = "linux")]
    {
        let _ = cx;
        linux::start(spec, state)
    }
    #[cfg(target_os = "macos")]
    {
        (macos::start(spec, state, cx), std::future::ready(()))
    }
}
