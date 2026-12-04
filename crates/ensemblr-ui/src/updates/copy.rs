//! Wording shared by Settings, notices, and the restart confirmation.

use ensemblr_base::build::{PackageManager, UpdatePolicy};
use ensemblr_base::update::{UpdateBlocked, UpdateProgress, UpdateSnapshot, UpdateState};

use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;
use ensemblr_update_client::{Checked, Feedback, Model};

/// Describes the daemon's latest snapshot, including any retryable install failure.
pub(super) fn status(model: &Model) -> String {
    match model.policy() {
        UpdatePolicy::Developer => return tr("ui-updates-developer").into(),
        UpdatePolicy::ManagedExternally(PackageManager::Nix) => return tr("ui-updates-nix").into(),
        UpdatePolicy::ManagedExternally(PackageManager::Homebrew) => {
            return tr("ui-updates-homebrew").into();
        }
        UpdatePolicy::SelfUpdating => {}
    }
    let Some(snapshot) = model.snapshot() else {
        return if model.disconnected() {
            tr("ui-updates-offline")
        } else {
            tr("ui-updates-wait")
        }
        .into();
    };
    if !snapshot.automatic_updates && snapshot.state != UpdateState::Unsupported {
        return tr("ui-updates-off").into();
    }
    snapshot_status(model, snapshot)
}

/// Describes the latest self-updating snapshot after checking the preference.
fn snapshot_status(model: &Model, snapshot: &UpdateSnapshot) -> String {
    match &snapshot.state {
        UpdateState::Idle => tr("ui-updates-current").into(),
        UpdateState::Checking => tr("ui-updates-checking").into(),
        UpdateState::Downloading { progress } => downloading(*progress),
        UpdateState::Ready { version }
            if snapshot.last_install_error.is_some()
                && !matches!(model.restart_feedback(), Some(Feedback::InstallFailed { version: failed }) if failed == version) =>
        {
            tr_with(
                "ui-updates-can-retry",
                &[("version", version.as_str().into())],
            )
        }
        UpdateState::Ready { version } => {
            tr_with("ui-updates-ready", &[("version", version.as_str().into())])
        }
        UpdateState::Installing => tr("ui-updates-installing").into(),
        UpdateState::Failed { .. } => tr("ui-updates-failed").into(),
        UpdateState::Blocked { reason, .. } => blocked(*reason, model.download().is_some()).into(),
        UpdateState::RolledBack { version } => tr_with(
            "ui-updates-rolled-back",
            &[("version", version.as_str().into())],
        ),
        UpdateState::Unsupported => tr("ui-updates-unsupported").into(),
    }
}

/// Shows a refused request alongside, and without replacing, the current snapshot.
pub(super) fn feedback(model: &Model) -> Option<String> {
    match model.restart_feedback()? {
        Feedback::Changed => Some(tr("ui-updates-changed").into()),
        Feedback::Unavailable => Some(tr("ui-updates-install-unavailable").into()),
        Feedback::RestartUnconfirmed => Some(tr("ui-updates-restart-unconfirmed").into()),
        Feedback::InstallFailed { version } => Some(install_feedback(model, version)),
        Feedback::RequestFailed(message) => Some(tr_with(
            "ui-updates-request-failed",
            &[("message", message.as_str().into())],
        )),
    }
}

/// Describes the failed restart for `version` alongside the latest status.
fn install_feedback(model: &Model, version: &str) -> String {
    let args = [("version", version.into())];
    if model.ready() == Some(version) {
        tr_with("ui-updates-can-retry", &args)
    } else if model.automatic() == Some(true)
        && model.snapshot().is_some_and(|snapshot| {
            matches!(
                snapshot.state,
                UpdateState::Failed { .. } | UpdateState::Blocked { .. }
            )
        })
    {
        tr_with("ui-updates-cannot-retry", &args)
    } else {
        tr_with("ui-updates-install-failed", &args)
    }
}

/// Keeps a failed switch save beside the switch even when a restart result is also visible.
pub(super) fn preference_feedback(model: &Model) -> Option<String> {
    let reason = model.preference_feedback()?;
    Some(tr_with(
        "ui-updates-preference-failed",
        &[("reason", reason.into())],
    ))
}

/// Gives the specific recovery step for `reason`, offering a download only with `has_link`.
fn blocked(reason: UpdateBlocked, has_link: bool) -> &'static str {
    match reason {
        UpdateBlocked::Translocated => tr("ui-updates-translocated"),
        _ if !has_link => tr("ui-updates-blocked-no-link"),
        UpdateBlocked::NotWritable => tr("ui-updates-not-writable"),
        UpdateBlocked::OtherVolume => tr("ui-updates-other-volume"),
        UpdateBlocked::SwapUnsupported => tr("ui-updates-swap-unsupported"),
        UpdateBlocked::ExtractedAppImage => tr("ui-updates-extracted"),
    }
}

/// Formats `progress` by percentage when the total is known or by bytes received.
fn downloading(progress: UpdateProgress) -> String {
    if let Some(total) = progress.total.filter(|total| *total > 0) {
        let percent = u128::from(progress.downloaded.min(total)) * 100 / u128::from(total);
        return tr_with(
            "ui-updates-progress",
            &[("percent", u32::try_from(percent).unwrap_or(100).into())],
        );
    }
    let kib = u32::try_from(progress.downloaded / 1024).unwrap_or(u32::MAX);
    tr_with("ui-updates-downloaded", &[("size", kib.into())])
}

/// Names a newer version available as a download over the notice's recovery instructions.
pub(super) fn blocked_version(state: &UpdateState) -> Option<String> {
    let UpdateState::Blocked {
        version: Some(version),
        ..
    } = state
    else {
        return None;
    };
    Some(tr_with(
        "ui-updates-available",
        &[("version", version.as_str().into())],
    ))
}

/// States the counted work a restart will interrupt for this app.
pub(super) fn busy(count: usize, work: ensemblr_update_client::RunningWork) -> String {
    let count = [("count", u32::try_from(count).unwrap_or(u32::MAX).into())];
    match work {
        ensemblr_update_client::RunningWork::TurnsScriptsAndJobs => {
            tr_with("ui-updates-busy-work", &count)
        }
        ensemblr_update_client::RunningWork::TurnsAndWaitingMessages => {
            tr_with("ui-updates-busy", &count)
        }
    }
}

/// The Ensemblr menu and palette label, in title case for English.
#[must_use]
pub fn restart_label() -> &'static str {
    tr("ui-updates-restart-command")
}

/// The menus' label that checks for updates now, in title case for
/// English, for a menu laid out ahead of the language it shows in.
pub const CHECK_COMMAND: Msg = msg("ui-updates-check-command");

/// Ensemblr's menu and palette label that checks for updates now, in the
/// language on screen.
#[must_use]
pub fn check_label() -> &'static str {
    CHECK_COMMAND.get()
}

/// Explains why checking is disabled while automatic updates are off.
#[must_use]
pub fn check_off_label() -> &'static str {
    tr("ui-updates-check-off")
}

/// Explains why checking is disabled while the app can't check now: it
/// is checking, downloading or installing, waits for its daemon, or is a
/// copy that doesn't update itself.
#[must_use]
pub fn check_unavailable_label() -> &'static str {
    tr("ui-updates-check-unavailable")
}

/// Says what the user's check found when no offer says more.
pub(super) fn checked(found: Checked) -> &'static str {
    match found {
        Checked::Current => tr("ui-updates-up-to-date"),
        Checked::Failed => tr("ui-updates-check-failed"),
    }
}

/// Explains why a restart command is currently disabled.
#[must_use]
pub fn unavailable_label() -> &'static str {
    tr("ui-updates-unavailable")
}

/// Explains why a ready update can't be installed at this moment.
#[must_use]
pub fn busy_label() -> &'static str {
    tr("ui-updates-install-unavailable")
}

/// Tells the user how to start the new app when its daemon is already running.
#[must_use]
pub fn reopen_label() -> &'static str {
    tr("ui-updates-reopen")
}

/// Explains why the composer has paused Send during a restart request.
#[must_use]
pub fn send_paused_label() -> &'static str {
    tr("ui-updates-send-paused")
}

/// Explains why the Automation editor is read-only during a restart request or its question.
#[must_use]
pub fn edit_paused_label() -> &'static str {
    tr("ui-updates-edit-paused")
}
