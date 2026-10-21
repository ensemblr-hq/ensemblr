//! An Automation's spec with what `concierge automation edit` names
//! replaced.

use concierge_client::AutomationSpec;
use concierge_core::{AccessLevel, Grant, ProjectId};

use super::{Fields, Removals, TriggerArguments};

/// `current` with what the flags name replaced. `project` is the one
/// `--project` named, already looked up.
pub(super) fn edited_spec(
    current: AutomationSpec,
    fields: Fields,
    named_project: Option<ProjectId>,
    trigger: TriggerArguments,
    removals: &Removals,
) -> AutomationSpec {
    let requested_mode = fields.requested_mode();
    let project = match (named_project, removals.no_project) {
        (Some(project), _) => Some(project),
        (None, true) => None,
        (None, false) => current.project,
    };
    let folders = if removals.no_folders {
        Vec::new()
    } else if fields.folders.is_empty() {
        current.folders.clone()
    } else {
        fields.folders
    };
    let read_only = if fields.read_only.is_empty() {
        // A mark goes with its Folder: an own Folder the edit drops, or
        // every Project Folder when the Project changes.
        let project_changed = project != current.project;
        current
            .read_only
            .into_iter()
            .filter(|path| {
                folders.contains(path) || !(project_changed || current.folders.contains(path))
            })
            .collect()
    } else {
        fields.read_only
    };
    let grants = if removals.no_grants {
        Vec::new()
    } else if fields.grants.is_empty() {
        current.grants
    } else {
        fields.grants.into_iter().map(Grant::from).collect()
    };
    let approval_mode = requested_mode.unwrap_or(current.approval_mode);
    AutomationSpec {
        name: fields.name.unwrap_or(current.name),
        prompt: fields.prompt.unwrap_or(current.prompt),
        project,
        folders,
        read_only,
        access: fields.access.map_or(current.access, AccessLevel::from),
        grants,
        approval_mode,
        trigger: trigger.named().unwrap_or(current.trigger),
        machines: current.machines,
    }
}
