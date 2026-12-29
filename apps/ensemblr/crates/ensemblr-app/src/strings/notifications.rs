//! The words of the messages agents leave the user when no Concierge could
//! take them (ADR 0252): the sidebar's bell and its list, from the
//! catalogue's `notifications.ftl`. The automation notices' words are there
//! too.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr};

/// The list's heading.
pub(crate) const TITLE: Msg = msg("notifications-title");
/// What a Workspace that was removed shows as its name.
pub(crate) const WORKSPACE_GONE: Msg = msg("notifications-workspace-gone");
/// A row's tooltip.
pub(crate) const OPEN: Msg = msg("notifications-open");
/// What the list says when a message was opened with no daemon to clear it.
pub(crate) const OFFLINE: Msg = msg("notifications-offline");

/// What a failing automation's notice says under its title.
pub(crate) const FAILING_BODY: Msg = msg("notifications-automation-failing-body");
/// The same for several automations.
pub(crate) const FAILING_MANY_BODY: Msg = msg("notifications-automation-failing-many-body");
/// What the notice of a failed fetch says under its title.
pub(crate) const FETCH_FAILED_BODY: Msg = msg("notifications-automation-fetch-failed-body");
/// What a ready automation's notice says under its title.
pub(crate) const READY_BODY: Msg = msg("notifications-automation-ready-body");
/// The same for several automations.
pub(crate) const READY_MANY_BODY: Msg = msg("notifications-automation-ready-many-body");
/// "Can't run" with no name, for a lock screen.
pub(crate) const CANT_RUN_PRIVATE: Msg = msg("notifications-automation-cant-run-private");
/// "Failing" with no name, for a lock screen.
pub(crate) const FAILING_PRIVATE: Msg = msg("notifications-automation-failing-private");
/// "Ready" with no name, for a lock screen.
pub(crate) const READY_PRIVATE: Msg = msg("notifications-automation-ready-private");
/// The button on an automation notice's toast.
pub(crate) const REVIEW: Msg = msg("notifications-automation-review");

/// The title when `automation` can't run in `repository`.
pub(crate) fn cant_run(automation: &str, repository: &str) -> String {
    crate::strings::tr_with(
        "notifications-automation-cant-run",
        &[
            ("automation", automation.into()),
            ("repository", repository.into()),
        ],
    )
}

/// The title when `automation` starts to fail in `repository`.
pub(crate) fn failing(automation: &str, repository: &str) -> String {
    crate::strings::tr_with(
        "notifications-automation-failing",
        &[
            ("automation", automation.into()),
            ("repository", repository.into()),
        ],
    )
}

/// The title when `automation` is ready to turn on in `repository`.
pub(crate) fn ready(automation: &str, repository: &str) -> String {
    crate::strings::tr_with(
        "notifications-automation-ready",
        &[
            ("automation", automation.into()),
            ("repository", repository.into()),
        ],
    )
}

/// The title when `count` automations can't run for one reason.
pub(crate) fn cant_run_many(count: usize) -> String {
    crate::strings::tr_with(
        "notifications-automation-cant-run-many",
        &[("count", count.into())],
    )
}

/// The title when `count` automations start to fail in `repository`.
pub(crate) fn failing_many(count: usize, repository: &str) -> String {
    crate::strings::tr_with(
        "notifications-automation-failing-many",
        &[("count", count.into()), ("repository", repository.into())],
    )
}

/// The title when `count` automations are ready to turn on in `repository`.
pub(crate) fn ready_many(count: usize, repository: &str) -> String {
    crate::strings::tr_with(
        "notifications-automation-ready-many",
        &[("count", count.into()), ("repository", repository.into())],
    )
}

/// The bell's tooltip while `count` messages are unread.
pub(crate) fn unread(count: usize) -> String {
    crate::strings::tr_with("notifications-unread", &[("count", count.into())])
}

/// The line under a message saying why the agent wrote it, from the control
/// wire's `reason`; `None` for one this app doesn't know, which says nothing
/// rather than show a raw token.
pub(crate) fn reason(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "need_decision" => tr("notifications-reason-need-decision"),
        "blocked" => tr("notifications-reason-blocked"),
        "brief_wrong" => tr("notifications-reason-brief-wrong"),
        "progress" => tr("notifications-reason-progress"),
        "done" => tr("notifications-reason-done"),
        _ => return None,
    })
}
