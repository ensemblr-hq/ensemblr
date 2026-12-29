//! The rows of Repository → Automations: what the Base branch declares,
//! joined with what a Workspace's file holds, for pickups and commands alike.

use std::collections::BTreeMap;

use ensemblr_client::{AutomationList, AutomationView};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::pickup::PickupLimit;

/// The keys of a block that differ between the Base branch and the file, each
/// with the file's value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) issues: Option<String>,
    pub(crate) prompt: Option<String>,
    pub(crate) every: Option<Span>,
    pub(crate) max_active: Option<PickupLimit>,
    pub(crate) batch: Option<bool>,
    pub(crate) command: Option<String>,
    pub(crate) timeout: Option<Span>,
}

/// How a row's block in the file stands against the Base branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    /// The two say the same, or there is no file to compare.
    Same,
    /// The file changes some keys.
    Changed(Changes),
    /// Only the file declares it.
    New,
    /// The file no longer declares it.
    Removed,
}

/// One automation the page lists.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row<'a> {
    pub(crate) name: AutomationName,
    /// What the row's text shows: the Base branch's block, or the file's for
    /// one that isn't merged.
    pub(crate) shown: Automation,
    /// The file's block; `None` when it was removed there.
    pub(crate) edited: Option<&'a Automation>,
    pub(crate) edit: Edit,
    /// The daemon's view; `None` for a block that isn't merged.
    pub(crate) view: Option<&'a AutomationView>,
}

impl Row<'_> {
    /// Whether the row is an Issue pickup, else a scheduled command.
    pub(crate) const fn pickup(&self) -> bool {
        matches!(self.shown.action, Action::Pickup { .. })
    }
}

/// The block `view` shows, as the file would declare it.
pub(crate) fn block(view: &AutomationView) -> Automation {
    Automation {
        every: view.every,
        action: view.action.clone(),
    }
}

/// The page's rows, by name: the views of `list`, the Base branch's, joined
/// with `file`, a Workspace's. With no file to compare, the rows are the
/// merged ones.
///
/// # Arguments
///
/// * `list` - The daemon's list.
/// * `file` - The automations of the Workspace's `settings.toml`.
pub(crate) fn rows<'a>(
    list: &'a AutomationList,
    file: Option<&'a BTreeMap<AutomationName, Automation>>,
) -> Vec<Row<'a>> {
    let merged: BTreeMap<AutomationName, &AutomationView> = list
        .automations
        .iter()
        .map(|view| (view.name, view))
        .collect();
    let mut names: Vec<AutomationName> = merged
        .keys()
        .chain(file.into_iter().flat_map(BTreeMap::keys))
        .copied()
        .collect();
    names.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    names.dedup();
    names
        .into_iter()
        .filter_map(|name| {
            let view = merged.get(&name).copied();
            let base = view.map(block);
            let edited = file.and_then(|file| file.get(&name));
            let edit = edit(base.as_ref(), edited, file.is_some());
            Some(Row {
                name,
                shown: base.or_else(|| edited.cloned())?,
                edited,
                edit,
                view,
            })
        })
        .collect()
}

/// How the file's block stands against the Base branch's; `compared` when
/// there is a file.
fn edit(base: Option<&Automation>, file: Option<&Automation>, compared: bool) -> Edit {
    match (base, file) {
        _ if !compared => Edit::Same,
        (Some(base), Some(file)) if base == file => Edit::Same,
        (Some(base), Some(file)) => Edit::Changed(changes(base, file)),
        (Some(_), None) => Edit::Removed,
        (None, _) => Edit::New,
    }
}

/// The keys `file` changes of `base`.
fn changes(base: &Automation, file: &Automation) -> Changes {
    let every = (base.every != file.every).then_some(file.every);
    match (&base.action, &file.action) {
        (
            Action::Pickup {
                issues,
                prompt,
                max_active,
                batch,
            },
            Action::Pickup {
                issues: new_issues,
                prompt: new_prompt,
                max_active: new_max,
                batch: new_batch,
            },
        ) => Changes {
            issues: (issues != new_issues).then(|| new_issues.clone()),
            prompt: (prompt != new_prompt).then(|| new_prompt.clone()),
            every,
            max_active: (max_active != new_max).then_some(*new_max),
            batch: (batch != new_batch).then_some(*new_batch),
            ..Changes::default()
        },
        (
            Action::Command { command, timeout },
            Action::Command {
                command: new_command,
                timeout: new_timeout,
            },
        ) => Changes {
            every,
            command: (command != new_command).then(|| new_command.clone()),
            timeout: (timeout != new_timeout).then_some(*new_timeout),
            ..Changes::default()
        },
        _ => Changes {
            every,
            ..Changes::default()
        },
    }
}

#[cfg(test)]
mod tests;
