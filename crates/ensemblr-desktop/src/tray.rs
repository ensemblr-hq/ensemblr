//! The icon that keeps an app in reach with no window open: the tray icon
//! on Linux, over `StatusNotifierItem` (ksni), whose glyph follows the
//! panel's light or dark, and the menu-bar icon on macOS, an `NSStatusItem`
//! with a template image (Concierge ADR 0063). Both show the app's
//! [`TrayState`]: its menu, whether something needs the user, and a
//! tooltip.
//!
//! Phase 7, Builder C moves Concierge's `tray/linux.rs` and `tray/macos.rs`
//! here behind [`start`].

use gpui::App;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::watch;

/// What an app's icon is.
#[derive(Debug, Clone)]
pub struct TraySpec {
    /// The icon's id, the app id: `dev.soldunov.concierge`,
    /// `dev.soldunov.ensemblr-next`.
    pub id: &'static str,
    /// The icon's title, which the tooltip starts with.
    pub title: String,
    /// The glyph's coverage at `size` × `size`, one alpha byte per pixel,
    /// row by row; the tray colours it.
    pub glyph: fn(size: u32) -> Vec<u8>,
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
    /// The icon couldn't be put up, and why: an app whose window closes
    /// then quits instead of hiding.
    Unavailable(String),
    /// The user clicked the icon itself.
    Activated,
    /// The user picked the menu item with this id.
    Picked(u32),
}

/// Puts up `spec`'s icon showing what `state` holds, and hands back what it
/// reports. On Linux it runs on `runtime`, trying again while the panel
/// that hosts icons isn't up yet; on macOS it lives on the main thread, in
/// a GPUI global. Call it once, from the main thread.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder C implements")]
pub fn start(
    spec: TraySpec,
    state: watch::Receiver<TrayState>,
    runtime: &Handle,
    cx: &mut App,
) -> UnboundedReceiver<TrayEvent> {
    let _ = (spec, state, runtime, cx);
    unimplemented!("phase 7, Builder C")
}
