//! The two permissions Computer use needs from macOS, which the user gives
//! the daemon in System Settings › Privacy & Security (ADR 0069):
//!
//! - Accessibility, to post input and to run the kill switch's event tap,
//!   which can swallow the keys it watches for.
//! - Screen & System Audio Recording, to take screenshots.
//!
//! macOS shows its own prompt for each the first time a program asks, with
//! a button that opens the right pane, and adds the program to that pane's
//! list. After that it never asks again, so the message a session fails
//! with says where to go.

use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_core_foundation::{CFBoolean, CFDictionary};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};

/// The name System Settings lists the daemon under.
const PROGRAM: &str = "concierge-daemon";

/// A permission Computer use needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Permission {
    /// Accessibility: the pointer and the keyboard, and the kill switch.
    Accessibility,
    /// Screen & System Audio Recording: screenshots.
    ScreenRecording,
}

impl Permission {
    /// What the permission's pane in Privacy & Security is called.
    const fn pane(self) -> &'static str {
        match self {
            Self::Accessibility => "Accessibility",
            Self::ScreenRecording => "Screen & System Audio Recording",
        }
    }

    /// What Computer use needs it for.
    const fn purpose(self) -> &'static str {
        match self {
            Self::Accessibility => "to use the pointer and the keyboard",
            Self::ScreenRecording => "to see the screen",
        }
    }

    /// Whether the daemon holds it. Asks nothing and shows nothing.
    #[expect(
        unsafe_code,
        reason = "AXIsProcessTrusted is unsafe in objc2, though it takes nothing"
    )]
    fn granted(self) -> bool {
        match self {
            // SAFETY: takes no arguments and reads only the process's own
            // trust.
            Self::Accessibility => unsafe { AXIsProcessTrusted() },
            Self::ScreenRecording => CGPreflightScreenCaptureAccess(),
        }
    }

    /// Has macOS ask the user for it, which it does only the first time.
    fn ask(self) {
        match self {
            Self::Accessibility => ask_for_accessibility(),
            Self::ScreenRecording => {
                // False until the user turns it on; whether they do is
                // checked again at the next session.
                let _granted = CGRequestScreenCaptureAccess();
            }
        }
    }
}

/// Accessibility's prompt, which `AXIsProcessTrustedWithOptions` shows when
/// asked to and the daemon isn't trusted yet.
#[expect(
    unsafe_code,
    reason = "AXIsProcessTrustedWithOptions takes an untyped dictionary"
)]
fn ask_for_accessibility() {
    // SAFETY: the key is a constant ApplicationServices exports.
    let key = unsafe { objc2_application_services::kAXTrustedCheckOptionPrompt };
    let options = CFDictionary::from_slices(&[key], &[CFBoolean::new(true)]);
    // SAFETY: the dictionary maps a `CFString` to a `CFBoolean`, the types
    // `kAXTrustedCheckOptionPrompt` takes.
    let _trusted = unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
}

/// The permissions Computer use needs that the daemon lacks.
fn missing(screen: bool) -> Vec<Permission> {
    let mut needed = vec![Permission::Accessibility];
    if screen {
        needed.push(Permission::ScreenRecording);
    }
    needed.retain(|permission| !permission.granted());
    needed
}

/// Checks that the daemon holds Accessibility, and Screen & System Audio
/// Recording too when `screen`. For each it lacks, macOS is asked to ask
/// the user; then it fails, saying where to turn them on.
///
/// The kill switch asks for both, though it needs only Accessibility: it
/// is armed before the session starts, and one round of prompts is easier
/// than a second one a turn later.
///
/// # Errors
///
/// What to turn on, and where, for the user and for Claude.
pub(crate) fn require(screen: bool) -> Result<(), String> {
    let missing = missing(screen);
    if missing.is_empty() {
        return Ok(());
    }
    for permission in &missing {
        permission.ask();
    }
    Err(guidance(&missing))
}

/// What a session that lacks `missing` tells the user. Empty `missing`
/// says nothing.
pub(crate) fn guidance(missing: &[Permission]) -> String {
    let (lead, panes) = match missing {
        [] => return String::new(),
        [only] => (
            format!(
                "Computer use needs the {} permission from macOS {}.",
                only.pane(),
                only.purpose()
            ),
            format!("System Settings › Privacy & Security › {}", only.pane()),
        ),
        [first, .., last] => (
            format!(
                "Computer use needs two permissions from macOS: {} {}, and {} {}.",
                first.pane(),
                first.purpose(),
                last.pane(),
                last.purpose()
            ),
            format!(
                "System Settings › Privacy & Security, under both {} and {}",
                first.pane(),
                last.pane()
            ),
        ),
    };
    let mut message = format!("{lead} Turn on {PROGRAM} in {panes}, then try again.");
    if missing.contains(&Permission::ScreenRecording) {
        message.push_str(
            " If Screen & System Audio Recording is on already, restart the daemon with \
             Restart daemon in Concierge's Settings › Diagnostics: macOS may let a program \
             record the screen only from its next start.",
        );
    }
    message
}

#[cfg(test)]
mod tests {
    use super::{Permission, guidance};

    #[test]
    fn one_missing_permission_names_its_pane() {
        let message = guidance(&[Permission::Accessibility]);
        assert_eq!(
            message,
            "Computer use needs the Accessibility permission from macOS to use the pointer and \
             the keyboard. Turn on concierge-daemon in System Settings › Privacy & Security › \
             Accessibility, then try again."
        );
    }

    #[test]
    fn both_missing_permissions_are_named_at_once() {
        let message = guidance(&[Permission::Accessibility, Permission::ScreenRecording]);
        assert!(message.starts_with(
            "Computer use needs two permissions from macOS: Accessibility to use the pointer \
             and the keyboard, and Screen & System Audio Recording to see the screen. Turn on \
             concierge-daemon in System Settings › Privacy & Security, under both \
             Accessibility and Screen & System Audio Recording, then try again."
        ));
    }

    #[test]
    fn screen_recording_says_a_restart_may_be_needed() {
        let message = guidance(&[Permission::ScreenRecording]);
        assert!(message.contains("› Screen & System Audio Recording, then try again."));
        assert!(message.contains("Restart daemon"));
        assert!(!guidance(&[Permission::Accessibility]).contains("Restart daemon"));
    }

    #[test]
    fn nothing_missing_says_nothing() {
        assert_eq!(guidance(&[]), "");
    }
}
