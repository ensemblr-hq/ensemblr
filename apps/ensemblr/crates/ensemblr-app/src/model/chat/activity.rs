//! Plain data for the Session feed and its activity popover.

use std::collections::{BTreeMap, HashSet};

use ensemblr_client::{BackgroundKind, BackgroundOutput, Failure, GoalStatus};

/// A chat's current goal, background work and supported controls.
pub(crate) type Activity = ensemblr_client::SessionActivity;

/// The activity popover displayed by the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActivityPopover {
    Background,
    Goal,
    GoalEditor,
    /// The live status's popover: Retrying, Compacting, Not responding.
    Status,
}

/// The icon of a kind of work, a path in the shared assets: the one table
/// the popover's rows and detail and the timeline's notices all read, so a
/// task looks the same wherever it appears.
pub(crate) const fn kind_icon(kind: &BackgroundKind) -> &'static str {
    match kind {
        BackgroundKind::Subagent => "icons/bot.svg",
        BackgroundKind::Shell => "icons/terminal.svg",
        BackgroundKind::Monitor => "icons/monitor.svg",
        BackgroundKind::Workflow => "icons/list-tree.svg",
        BackgroundKind::McpTask => "icons/plug.svg",
        BackgroundKind::Other(_) => "icons/box.svg",
    }
}

/// A stop requested from this chat and its local outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopRequest {
    Pending,
    Failed(Failure),
}

/// Interaction and request state that belongs to the current chat.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct ActivityUi {
    pub(crate) popover: Option<ActivityPopover>,
    pub(crate) selected: Option<String>,
    pub(crate) output_shown: bool,
    pub(crate) output: Option<BackgroundOutput>,
    pub(crate) output_pending: bool,
    pub(crate) output_failure: Option<Failure>,
    pub(crate) goal_pending: bool,
    pub(crate) goal_failure: Option<Failure>,
    pub(crate) stops: BTreeMap<String, StopRequest>,
    /// The calls the user asked to move to the background, until the daemon
    /// answers.
    pub(crate) moves: HashSet<String>,
}

/// Whether the native Harness can pause a goal in `status`.
pub(crate) fn can_pause(status: Option<&GoalStatus>) -> bool {
    status.is_some_and(|status| !matches!(status, GoalStatus::Paused | GoalStatus::Complete))
}
