//! The Setup screen: whether the Main window shows it in place of the
//! sidebar and the open Task, and its cards, Claude Code, Codex and Muse
//! Code, each with the fix it offers (ADR 0050, ADR 0199, ADR 0200). Pi is a
//! line that points to its documentation.

use std::time::Duration;

use concierge_client::claude::{signed_in_as, version_text};
use concierge_client::harness;
use concierge_client::{ClaudeCheck, ClaudeStatus, HarnessCheck, HarnessStatus};
use concierge_core::Harness;

use super::fix::{Fix, Stage, fix};
use super::status::Connection;
use crate::words::{tr, tr_with};

/// How often the Setup screen asks the daemon again while it shows.
pub(crate) const POLL: Duration = Duration::from_secs(5);

/// How often it asks while an Install or a Sign-in runs, so its output
/// and its end show soon.
pub(crate) const POLL_WHILE_RUNNING: Duration = Duration::from_secs(2);

/// How a card's status stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// It's done.
    Done,
    /// It's done, but something about it needs attention, such as an old
    /// version.
    Attention,
    /// It's what needs fixing.
    Problem,
    /// It waits on something: the browser, the installer, the restart.
    Waiting,
}

/// One Harness's card: where it stands, and what fixes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    pub(crate) harness: Harness,
    pub(crate) mark: Mark,
    /// Where it stands, such as "Not installed" or "Not signed in".
    pub(crate) status: String,
    /// What else is known: the version, the account.
    pub(crate) detail: Option<String>,
    /// What it offers, or `None` when it needs nothing.
    pub(crate) fix: Option<Fix>,
}

/// What the Setup screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Setup {
    /// Claude Code, Codex, then Muse Code, side by side.
    pub(crate) cards: [Card; 3],
    /// The Harness the daemon found and restarts to use, once no Task is
    /// busy.
    pub(crate) restarting: Option<Harness>,
}

/// What the Setup screen shows, or `None` when the Main window shows the
/// sidebar and the open Task as usual. It shows while no Harness can run a
/// Task: each one is missing, signed out or too old to run one, or the daemon
/// restarts to use one it found (ADR 0200, ADR 0325). Not before the first
/// check answers, so a launch with everything set up never shows it, and not
/// while the daemon is unreachable, whose notice says what to do. A dropped
/// connection keeps it, since the daemon drops it when it restarts.
pub(crate) fn setup(
    connection: &Connection,
    claude: Option<&ClaudeCheck>,
    harnesses: &[HarnessCheck],
) -> Option<Setup> {
    let check = claude?;
    let connected = matches!(connection, Connection::Ready | Connection::Reconnecting);
    if !connected || !gates(check, harnesses) {
        return None;
    }
    let restarting = if check.restarting {
        Some(Harness::ClaudeCode)
    } else {
        harnesses
            .iter()
            .find(|found| found.restarting)
            .map(|found| found.harness)
    };
    Some(Setup {
        cards: [
            claude_card(check),
            harness_card(Harness::Codex, harnesses),
            harness_card(Harness::Muse, harnesses),
        ],
        restarting,
    })
}

/// What `harness` offers to fix, from the latest checks: the fix its card
/// offers, for Settings' Diagnostics to show too. `None` for Pi, for a
/// Harness that needs nothing and before the first check answers.
pub(crate) fn fix_of(
    harness: Harness,
    claude: Option<&ClaudeCheck>,
    harnesses: &[HarnessCheck],
) -> Option<Fix> {
    match harness {
        Harness::ClaudeCode => claude.and_then(|check| claude_card(check).fix),
        Harness::Codex | Harness::Muse => harnesses
            .iter()
            .find(|check| check.harness == harness)
            .and_then(|check| checked_card(check).fix),
        Harness::Pi => None,
    }
}

/// Whether the checks keep the user out of the Main window: no Harness can
/// run a Task, and the user can fix that from the Setup screen. One that
/// failed to run says `Unknown`, which only a notice reports.
fn gates(claude: &ClaudeCheck, harnesses: &[HarnessCheck]) -> bool {
    let runnable = (claude.status == ClaudeStatus::Ready && !claude.restarting)
        || harnesses
            .iter()
            .any(|check| can_run(check) && !check.restarting);
    if runnable {
        return false;
    }
    claude.restarting
        || harnesses.iter().any(|check| check.restarting)
        || (matches!(
            claude.status,
            ClaudeStatus::Missing | ClaudeStatus::LoggedOut
        ) && harnesses.iter().all(|check| {
            too_old(check)
                || matches!(
                    check.status,
                    HarnessStatus::Missing | HarnessStatus::LoggedOut
                )
        }))
}

/// Whether the Harness `check` is about is too old to start a Task, so it
/// needs an update before anything else. Only Codex and Muse Code: the daemon
/// refuses one older than its hooks work on, whatever its sign-in says.
pub(crate) const fn too_old(check: &HarnessCheck) -> bool {
    check.outdated && matches!(check.harness, Harness::Codex | Harness::Muse)
}

/// Whether the Harness `check` is about can run a Task: signed in, and not
/// [`too_old`].
pub(crate) fn can_run(check: &HarnessCheck) -> bool {
    check.status == HarnessStatus::Ready && !too_old(check)
}

/// Claude Code's card.
fn claude_card(check: &ClaudeCheck) -> Card {
    let (mark, status, detail, stage) = match &check.status {
        ClaudeStatus::Missing if check.restarting => (
            Mark::Waiting,
            tr("setup-status-found"),
            Some(tr("setup-detail-checks-after-restart").to_owned()),
            Stage::Other,
        ),
        ClaudeStatus::Missing => (
            Mark::Problem,
            tr("setup-status-not-installed"),
            None,
            Stage::Missing,
        ),
        ClaudeStatus::LoggedOut => (
            Mark::Problem,
            tr("setup-status-not-signed-in"),
            installed_detail(version_text(check)),
            Stage::LoggedOut,
        ),
        ClaudeStatus::Ready => (
            Mark::Done,
            tr("setup-status-signed-in"),
            check.account.as_ref().map(signed_in_as),
            Stage::Other,
        ),
        ClaudeStatus::Unknown { message } => (
            Mark::Problem,
            tr("setup-status-unknown"),
            Some(message.clone()),
            Stage::Other,
        ),
    };
    let fix = fix(
        Harness::ClaudeCode,
        stage,
        &check.fixes,
        check.sign_in.as_ref(),
    );
    Card {
        harness: Harness::ClaudeCode,
        mark: aged(waiting_mark(mark, fix.as_ref()), check.outdated),
        status: status.to_owned(),
        detail,
        fix,
    }
}

/// `harness`'s card, from its check among `harnesses`: not installed, with
/// the setup guide to follow, when the daemon said nothing about it.
fn harness_card(harness: Harness, harnesses: &[HarnessCheck]) -> Card {
    harnesses
        .iter()
        .find(|check| check.harness == harness)
        .map_or_else(|| unchecked_card(harness), checked_card)
}

/// The card of the Harness `check` is about, Codex or Muse Code.
fn checked_card(check: &HarnessCheck) -> Card {
    let (mark, status, detail, stage) = match &check.status {
        _ if too_old(check) => (
            Mark::Problem,
            tr("setup-status-too-old"),
            check.version.as_ref().map(|version| {
                tr_with(
                    "setup-detail-too-old",
                    &[
                        ("version", version.as_str().into()),
                        ("oldest", check.oldest_supported.as_str().into()),
                    ],
                )
            }),
            Stage::TooOld,
        ),
        HarnessStatus::Missing if check.restarting => (
            Mark::Waiting,
            tr("setup-status-found"),
            Some(tr("setup-detail-checks-after-restart").to_owned()),
            Stage::Other,
        ),
        HarnessStatus::Missing => (
            Mark::Problem,
            tr("setup-status-not-installed"),
            None,
            Stage::Missing,
        ),
        HarnessStatus::LoggedOut => (
            Mark::Problem,
            tr("setup-status-not-signed-in"),
            installed_detail(harness::version_text(check)),
            Stage::LoggedOut,
        ),
        HarnessStatus::Ready => (
            Mark::Done,
            tr("setup-status-signed-in"),
            installed_detail(harness::version_text(check)),
            Stage::Other,
        ),
        HarnessStatus::Unknown { message } => (
            Mark::Problem,
            tr("setup-status-unknown"),
            Some(message.clone()),
            Stage::Other,
        ),
    };
    let fix = fix(check.harness, stage, &check.fixes, check.sign_in.as_ref());
    Card {
        harness: check.harness,
        mark: waiting_mark(mark, fix.as_ref()),
        status: status.to_owned(),
        detail,
        fix,
    }
}

/// `harness`'s card when the daemon said nothing about it: not installed, and
/// the setup guide to follow.
fn unchecked_card(harness: Harness) -> Card {
    Card {
        harness,
        mark: Mark::Problem,
        status: tr("setup-status-not-installed").to_owned(),
        detail: None,
        fix: fix(
            harness,
            Stage::Missing,
            &concierge_client::Fixes::default(),
            None,
        ),
    }
}

/// "Version 2.1.296", or "Version 2.1.250, older than 2.1.290".
fn installed_detail(version: Option<String>) -> Option<String> {
    version.map(|version| tr_with("setup-detail-version", &[("version", version.into())]))
}

/// `mark`, as attention when `outdated` says the version is old.
const fn aged(mark: Mark, outdated: bool) -> Mark {
    if outdated && matches!(mark, Mark::Done) {
        Mark::Attention
    } else {
        mark
    }
}

/// A card whose fix runs shows as waiting.
const fn waiting_mark(mark: Mark, fix: Option<&Fix>) -> Mark {
    match fix {
        Some(Fix::Installing { .. } | Fix::SigningIn { .. }) => Mark::Waiting,
        _ => mark,
    }
}

#[cfg(test)]
pub(crate) mod tests;
