//! Wording shared by Settings, notices, and the restart confirmation.

use ensemblr_base::build::{PackageManager, UpdatePolicy};
use ensemblr_base::update::{UpdateBlocked, UpdateProgress, UpdateState};

use super::model::{Feedback, Model};
use crate::words::{tr, tr_with};

/// Describes the daemon's latest snapshot or the most relevant action failure.
pub(super) fn status(model: &Model) -> String {
    match model.policy() {
        UpdatePolicy::Developer => return tr("ui-updates-developer").into(),
        UpdatePolicy::ManagedExternally(PackageManager::Nix) => return tr("ui-updates-nix").into(),
        UpdatePolicy::ManagedExternally(PackageManager::Homebrew) => {
            return tr("ui-updates-homebrew").into();
        }
        UpdatePolicy::SelfUpdating => {}
    }
    let Some(snapshot) = &model.snapshot else {
        return if model.disconnected {
            tr("ui-updates-offline")
        } else {
            tr("ui-updates-wait")
        }
        .into();
    };
    if !snapshot.automatic_updates && snapshot.state != UpdateState::Unsupported {
        return tr("ui-updates-off").into();
    }
    if let Some(reason) = snapshot.last_install_error.as_ref()
        && let Some(version) = model.ready()
    {
        return ready_failure(version, reason);
    }
    match &snapshot.state {
        UpdateState::Idle => tr("ui-updates-current").into(),
        UpdateState::Checking => tr("ui-updates-checking").into(),
        UpdateState::Downloading { progress } => downloading(*progress),
        UpdateState::Ready { version } => {
            tr_with("ui-updates-ready", &[("version", version.as_str().into())])
        }
        UpdateState::Installing => tr("ui-updates-installing").into(),
        UpdateState::Failed { reason } => {
            tr_with("ui-updates-failed", &[("reason", reason.as_str().into())])
        }
        UpdateState::Blocked { reason, .. } => blocked(*reason).into(),
        UpdateState::RolledBack { version } => tr_with(
            "ui-updates-rolled-back",
            &[("version", version.as_str().into())],
        ),
        UpdateState::Unsupported => tr("ui-updates-unsupported").into(),
    }
}

/// Shows a refused request alongside, and without replacing, the current snapshot.
pub(super) fn feedback(model: &Model) -> Option<String> {
    let snapshot = model.snapshot.as_ref()?;
    match model.feedback.as_ref()? {
        Feedback::Changed => Some(tr("ui-updates-changed").into()),
        Feedback::Unavailable => Some(tr("ui-updates-unavailable").into()),
        Feedback::PreferenceFailed(reason) => Some(tr_with(
            "ui-updates-preference-failed",
            &[("reason", reason.as_str().into())],
        )),
        Feedback::Failed(_)
            if snapshot.last_install_error.is_some()
                || matches!(snapshot.state, UpdateState::Failed { .. }) =>
        {
            None
        }
        Feedback::Failed(reason) => Some(tr_with(
            "ui-updates-failed",
            &[("reason", reason.as_str().into())],
        )),
    }
}

/// Describes a failed install with a retry still ready for `version`.
fn ready_failure(version: &str, reason: &str) -> String {
    tr_with(
        "ui-updates-retry",
        &[("version", version.into()), ("reason", reason.into())],
    )
}

/// Gives the specific recovery step for the daemon's block `reason`.
fn blocked(reason: UpdateBlocked) -> &'static str {
    match reason {
        UpdateBlocked::Translocated => tr("ui-updates-translocated"),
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

/// States how many pieces of work `count` the daemon says a restart will interrupt.
pub(super) fn busy(count: usize) -> String {
    tr_with(
        "ui-updates-busy",
        &[("count", u32::try_from(count).unwrap_or(u32::MAX).into())],
    )
}

/// The Ensemblr menu and palette label, in title case for English.
#[must_use]
pub fn restart_label() -> &'static str {
    tr("ui-updates-restart-command")
}

/// Explains why a restart command is currently disabled.
#[must_use]
pub fn unavailable_label() -> &'static str {
    tr("ui-updates-unavailable")
}
