//! The Ensemblr Connector as plain data (ADR 0112, ADR 0124): Concierge's
//! own Connector to Ensemblr on this Machine, Off unless a layer names it.
//! What its row says about Ensemblr, and the Bridge Task picker, which
//! chooses the Task that takes Ensemblr's agents' messages.

use concierge_client::{
    ConnectorInfo, ConnectorStatus, ConnectorsReport, EnsemblrBridge, EnsemblrState,
};
use concierge_core::{ENSEMBLR_CONNECTOR, TaskId};

use crate::model::automations::relative;
use crate::model::diagnostics::status::{Status, Tone, sentence};
use crate::model::projects::ProjectList;
use crate::model::share::{PickerRow, project_name, rows};
use crate::model::tasks::{TaskList, title};

pub(crate) mod bridge;
pub(crate) mod links;

/// What its row is called.
pub(crate) const TITLE: &str = "Ensemblr Bridge";

/// What its row says while it is Off.
pub(crate) const OFF_UNLESS: &str = "Off unless you turn it on.";

/// What its row says while it isn't Off, with a Program's weight.
pub(crate) const WARNING: &str = "Starts and steers Ensemblr agents on this computer, which run \
     without a sandbox. A Task at any Access level can use it to change your repositories.";

/// What the Bridge Task picker is labelled.
pub(crate) const BRIDGE_LABEL: &str = "Messages from Ensemblr go to";

/// The name the Bridge Task picker's trigger is probed under, for the
/// snapshot scene that opens it.
pub(crate) const BRIDGE_PICKER_PROBE: &str = "ensemblr-bridge-task";

/// What the picker says under it while a Task takes the messages.
pub(crate) const BRIDGE_HINT: &str =
    "An Ensemblr agent's message waits until this Task is free, then starts its next turn.";

/// What the picker says under it while no Task does.
pub(crate) const NO_BRIDGE_HINT: &str =
    "Concierge takes no messages, and an Ensemblr agent that writes is told nobody is listening.";

/// The choice of no Bridge Task.
pub(crate) const NONE: &str = "None";

/// The line under [`NONE`].
pub(crate) const NONE_DETAIL: &str = "Concierge takes no messages from Ensemblr's agents";

/// What the picker shows for a Bridge Task this Machine doesn't list.
const UNKNOWN_TASK: &str = "A Task not listed here";

/// What a refused pick starts with.
pub(crate) const BRIDGE_REFUSED: &str = "Couldn't change where Ensemblr's messages go";

/// Whether `name` is the Ensemblr Connector's, which only a layer that
/// names it decides.
pub(crate) fn is_ensemblr(name: &str) -> bool {
    name == ENSEMBLR_CONNECTOR
}

/// Whether the app shows no part of the Bridge: Ensemblr was never run on
/// this computer. A report that says nothing of the Bridge hides nothing.
pub(crate) fn is_hidden(bridge: Option<&EnsemblrBridge>) -> bool {
    bridge.is_some_and(|bridge| bridge.state == EnsemblrState::NotInstalled)
}

/// The Ensemblr Connector's row in `report`, for the Bridge's own controls
/// (ADR 0186). Only the defaults' report says how Ensemblr is, so whether
/// the app shows the Bridge at all is [`is_hidden`]'s to say.
pub(crate) fn bridge_info(report: &ConnectorsReport) -> Option<&ConnectorInfo> {
    report
        .connectors
        .iter()
        .find(|info| is_ensemblr(&info.name))
}

/// `report` as the app shows it: without the Ensemblr Connector's row and
/// its Bridge while [`is_hidden`]. What the scope says by name stays, so
/// nothing saved from it loses a choice.
pub(crate) fn without_hidden(report: ConnectorsReport) -> ConnectorsReport {
    if !is_hidden(report.ensemblr.as_ref()) {
        return report;
    }
    ConnectorsReport {
        connectors: report
            .connectors
            .into_iter()
            .filter(|info| !is_ensemblr(&info.name))
            .collect(),
        ensemblr: None,
        ..report
    }
}

/// What Settings says about Ensemblr in `state`: a dot's tone, its words,
/// and why, when Ensemblr can't be used.
pub(crate) fn state_status(state: &EnsemblrState) -> Status {
    let (tone, word, reason) = match state {
        EnsemblrState::Running => (Tone::Good, "Ensemblr is running".to_owned(), None),
        // Settings hides the row then; this is only its fallback.
        EnsemblrState::NotRunning | EnsemblrState::NotInstalled => {
            (Tone::Muted, "Ensemblr isn't running".to_owned(), None)
        }
        EnsemblrState::VersionMismatch {
            ensemblr,
            concierge,
        } => (
            Tone::Warning,
            format!("Ensemblr {ensemblr} and Concierge {concierge} must match. Update both."),
            None,
        ),
        EnsemblrState::NotAnswering { reason } => (
            Tone::Warning,
            "Ensemblr didn't answer".to_owned(),
            Some(reason),
        ),
        EnsemblrState::Untrusted { reason } => (
            Tone::Danger,
            "Ensemblr is blocked to keep it safe".to_owned(),
            Some(reason),
        ),
    };
    Status {
        tone,
        word,
        reason: reason
            .map(String::as_str)
            .filter(|reason| !reason.trim().is_empty())
            .map(sentence),
        command: None,
    }
}

/// What a Project's, an Automation's or a Task's list says about it: the
/// daemon reports it Connected only while Ensemblr runs.
pub(crate) fn info_status(info: &ConnectorInfo) -> Status {
    let (tone, word) = if info.status == ConnectorStatus::Connected {
        (Tone::Good, "Running")
    } else {
        (Tone::Muted, "Isn't running")
    };
    Status {
        tone,
        word: word.to_owned(),
        reason: None,
        command: None,
    }
}

/// One choice of the Bridge Task picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BridgeChoice {
    /// The Task, or `None` for no Bridge Task.
    pub(crate) task: Option<TaskId>,
    pub(crate) label: String,
    /// Its Project and when it was last active, as the Share picker says.
    pub(crate) detail: String,
}

/// What the picker offers: None, then the non-archived Tasks the Share
/// picker lists, most recently active first.
pub(crate) fn bridge_choices(
    tasks: &TaskList,
    projects: &ProjectList,
    now: u64,
) -> Vec<BridgeChoice> {
    let ids = rows(tasks, projects, "")
        .into_iter()
        .filter_map(|row| match row {
            PickerRow::Task(task) => Some(task),
            PickerRow::NewTask => None,
        })
        .collect::<Vec<_>>();
    let none = BridgeChoice {
        task: None,
        label: NONE.to_owned(),
        detail: NONE_DETAIL.to_owned(),
    };
    let listed = ids.into_iter().filter_map(|id| {
        let task = tasks.get(id)?;
        let when = relative(task.last_activity, now);
        Some(BridgeChoice {
            task: Some(id),
            label: title(task).to_owned(),
            detail: project_name(task, projects)
                .map_or_else(|| when.clone(), |project| format!("{project} · {when}")),
        })
    });
    std::iter::once(none).chain(listed).collect()
}

/// What the picker's button shows for `current`.
pub(crate) fn bridge_shown(tasks: &TaskList, current: Option<TaskId>) -> String {
    current.map_or_else(
        || NONE.to_owned(),
        |id| tasks.get(id).map_or(UNKNOWN_TASK, title).to_owned(),
    )
}

#[cfg(test)]
mod tests;
