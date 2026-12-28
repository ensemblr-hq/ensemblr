//! The macOS Share extension (ADR 0292): the bundle in Concierge.app's
//! `Contents/PlugIns` that puts Concierge in every app's Share menu.
//!
//! macOS runs it in the App Sandbox, where it can't reach the running app's
//! socket. So it turns what was shared into files and one
//! `concierge://share` link ([`handover`]) and has macOS open them in the
//! Concierge.app around it. A picture that has no file of its own becomes one
//! first ([`keep`]). It shows no window and sends nothing: the app opens the
//! Share picker, as it does for a Share on Linux (ADR 0039).

#[cfg(target_os = "macos")]
pub mod extension;
pub mod handover;
pub mod keep;
