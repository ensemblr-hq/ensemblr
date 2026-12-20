//! The words of the messages agents leave the user when no Concierge could
//! take them (ADR 0252): the sidebar's bell and its list, from the
//! catalogue's `notifications.ftl`.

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
