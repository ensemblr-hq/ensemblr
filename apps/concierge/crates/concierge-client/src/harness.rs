//! The words for what the daemon checks about the user's `codex` and `pi`,
//! so Settings' Diagnostics and the diagnostics report say it the same way
//! they say it of `claude` (ADR 0040, ADR 0087, ADR 0089).

use concierge_core::Harness;
use concierge_protocol::{HarnessCheck, InstallWay};

use crate::claude::versioned;

/// The version of `codex` or `pi`, and whether Concierge supports it:
/// "0.163.0", or "0.160.0, older than 0.163.0". `None` when it said none.
#[must_use]
pub fn version_text(check: &HarnessCheck) -> Option<String> {
    Some(versioned(
        check.version.as_deref()?,
        check.outdated,
        &check.oldest_supported,
    ))
}

/// The command that signs `harness` in, to run in a terminal; Pi has none.
#[must_use]
pub const fn sign_in_terminal(harness: Harness) -> Option<&'static str> {
    match harness {
        Harness::ClaudeCode => Some("claude auth login"),
        Harness::Codex => Some("codex login"),
        Harness::Muse => Some("muse login"),
        Harness::Pi => None,
    }
}

/// What a person does to sign `harness` in, as a step that follows "run"
/// or stands alone: Pi has no one sign-in, so it gets a provider instead.
#[must_use]
pub const fn sign_in_step(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "run claude auth login in a terminal",
        Harness::Codex => "run codex login in a terminal",
        Harness::Pi => "add a provider in Pi, for example with /login in pi",
        Harness::Muse => "run muse login in a terminal",
    }
}

/// What an Install runs and where it comes from, as the line under its
/// buttons (ADR 0199): "Runs Anthropic's installer from claude.ai". For
/// Homebrew, the tooltip of its button instead. Prose only: no command, flag
/// or path.
/// Pi has no Install, so it says nothing.
#[must_use]
pub const fn install_runs(harness: Harness, way: InstallWay) -> &'static str {
    match (harness, way) {
        (Harness::ClaudeCode, InstallWay::Vendor) => "Runs Anthropic's installer from claude.ai",
        (Harness::Codex, InstallWay::Vendor) => "Runs OpenAI's installer from chatgpt.com",
        (Harness::ClaudeCode, InstallWay::Homebrew) => {
            "Installs the claude-code cask with Homebrew"
        }
        (Harness::Codex, InstallWay::Homebrew) => "Installs the codex cask with Homebrew",
        (Harness::Muse, InstallWay::Vendor) => "Runs Meta's installer from dev.meta.ai",
        (Harness::Muse, InstallWay::Homebrew) => "Installs the muse-code cask with Homebrew",
        (Harness::Pi, _) => "",
    }
}

/// What a Sign-in does, as the line under its buttons: "Opens Codex's
/// sign-in in your browser". The command itself shows only where the user is
/// to run it, in a command box.
#[must_use]
pub const fn sign_in_runs(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "Opens Claude Code's sign-in in your browser",
        Harness::Codex => "Opens Codex's sign-in in your browser",
        Harness::Muse => "Shows a code to type on Meta's sign-in page",
        Harness::Pi => "",
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use concierge_protocol::{HarnessCheck, HarnessStatus};

    use super::version_text;

    #[test]
    fn an_old_codex_says_which_version_concierge_needs() {
        let mut check = HarnessCheck {
            harness: Harness::Codex,
            status: HarnessStatus::Ready,
            program: Some("/usr/bin/codex".into()),
            version: Some("0.163.2".to_owned()),
            oldest_supported: "0.163.0".to_owned(),
            outdated: false,
            sign_in: None,
            fixes: concierge_protocol::Fixes::default(),
            restarting: false,
        };
        assert_eq!(version_text(&check).as_deref(), Some("0.163.2"));

        check.version = Some("0.150.0".to_owned());
        check.outdated = true;
        assert_eq!(
            version_text(&check).as_deref(),
            Some("0.150.0, older than 0.163.0")
        );

        check.version = None;
        assert_eq!(version_text(&check), None);
    }
}
