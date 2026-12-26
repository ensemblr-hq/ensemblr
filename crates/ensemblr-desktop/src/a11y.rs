//! What the desktop asks of an app's look (phase 15 §1.9): less motion and
//! more contrast. Mechanism only (ADR 0104): the app decides what each
//! answer does, and what its own setting overrides.
//!
//! On Linux both come from the settings portal and are followed through
//! its change signals, never polled. On macOS they are Accessibility's
//! Display settings, which [`read`] answers at once: the app reads them at
//! start and whenever it comes back to the front (live notifications are
//! phase 18's).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// [`follow`] on Linux, handing the failure back to a caller that logs it
/// in its own words.
#[cfg(target_os = "linux")]
pub use linux::watch;

use tokio::sync::mpsc::UnboundedSender;

/// What the desktop asks for; `None` where it says nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Desktop {
    /// Animations should stop.
    pub reduce_motion: Option<bool>,
    /// Edges and text should stand out more.
    pub increase_contrast: Option<bool>,
}

/// The desktop's answer now. On Linux the portal answers only
/// asynchronously, so this says nothing there: use [`follow`].
#[must_use]
pub fn read() -> Desktop {
    platform::read()
}

/// Sends the desktop's answer into `changes`, then each change, until
/// `changes` closes. On Linux that is the settings portal's, read once
/// and then followed through its `SettingChanged` signals; a portal that
/// can't be reached sends nothing. On macOS it sends [`read`] once.
/// Run it on a tokio runtime.
pub async fn follow(changes: UnboundedSender<Desktop>) {
    platform::follow(changes).await;
}
