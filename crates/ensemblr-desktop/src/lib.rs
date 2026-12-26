//! What keeps an app in reach with no window open, for Concierge and
//! Ensemblr alike (ADR 0105: the tray and the open-at-login choice live in
//! a shared crate both apps use; Concierge ADR 0063, 0081):
//!
//! - [`tray`]: the tray icon on Linux, over `StatusNotifierItem`, and the
//!   menu-bar icon on macOS, with a menu and an attention state the app
//!   keeps current.
//! - [`login`]: whether the app opens at login, read from and written to
//!   the system's own list: an XDG autostart entry on Linux, the main app's
//!   `SMAppService` on macOS.
//! - [`launchd`]: a bundled macOS daemon agent registered and started with
//!   the app's channel-specific identity.
//! - [`single_instance`]: one app per user. The owner holds a lock and
//!   listens on a private socket; a second launch hands it one line and
//!   exits.
//!
//! - [`files`]: replacing a file whole, for what an app writes there and
//!   in its own caches.
//! - [`a11y`]: what the desktop asks of the app's look, less motion and
//!   more contrast, read from the settings portal on Linux and from
//!   Accessibility on macOS (phase 15).
//!
//! Mechanisms only (ADR 0104): which items a menu has, what a line asks
//! for and who decides open-at-login are each app's.

pub mod a11y;
pub mod files;
pub mod launchd;
pub mod login;
pub mod service;
pub mod single_instance;
pub mod tray;
