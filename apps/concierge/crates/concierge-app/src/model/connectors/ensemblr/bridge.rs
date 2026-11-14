//! The composer's Ensemblr Bridge button and its menu as plain data
//! (ADR 0186): whether the button's e is lit, the Linked Ensemblr Projects
//! it names beside the e, its tooltip, and what the menu says about the
//! Task's reach.

use concierge_client::{EnsemblrProjectInfo, EnsemblrState};
use concierge_core::ConnectorSetting;

use super::links::{LinkRow, NO_LINKS};
use super::state_status;

/// What the menu says under its title.
pub(crate) const ABOUT: &str = "Claude in this Task can start and steer Ensemblr's agents in \
     the Ensemblr Projects you link here, and in no others.";

/// What the menu's setting is labelled.
pub(crate) const SETTING_LABEL: &str = "For this Task";

/// What the menu says while the Task links Projects and the Bridge is Off.
pub(crate) const OFF_WITH_LINKS: &str =
    "The Ensemblr Bridge is Off for this Task, so Claude can't reach these yet.";

/// The most Projects a tooltip names before it counts the rest.
const NAMED: usize = 3;

/// The most characters of a Project's name the button shows, so a long
/// one leaves the composer's other buttons their room.
const LABEL_MOST: usize = 24;

/// How the button looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Look {
    /// The Task reaches Ensemblr now: its e takes Ensemblr's blue.
    pub(crate) lit: bool,
    /// What it says beside the e: the first link, and how many more.
    pub(crate) label: Option<String>,
    pub(crate) tip: String,
}

/// The Projects a Task reaches: the checked rows, its Project's first.
pub(crate) fn linked(rows: &[LinkRow]) -> Vec<EnsemblrProjectInfo> {
    rows.iter()
        .filter(|row| row.checked)
        .map(|row| row.project.clone())
        .collect()
}

/// The button for a Task that links `linked`, whose Ensemblr Connector
/// comes to `effective` once the daemon has said, while Ensemblr is in
/// `state`.
pub(crate) fn look(
    linked: &[EnsemblrProjectInfo],
    effective: Option<ConnectorSetting>,
    state: &EnsemblrState,
) -> Look {
    let names = named(linked);
    let on = effective.filter(|setting| *setting != ConnectorSetting::Off);
    let off = effective == Some(ConnectorSetting::Off);
    let label = linked.first().map(|first| {
        let first = shortened(&first.name);
        let counted = match linked.len() {
            1 => first,
            count => format!("{first} +{}", count - 1),
        };
        // In words too, so Off doesn't rest on the e's colour alone.
        if off {
            format!("{counted} · Off")
        } else {
            counted
        }
    });
    let running = *state == EnsemblrState::Running;
    let tip = match (names, on) {
        (None, _) => format!("Ensemblr Bridge. {NO_LINKS}"),
        (Some(names), None) => {
            format!("The Ensemblr Bridge is Off for this Task. Turn it on to reach {names}.")
        }
        (Some(names), Some(_)) if !running => {
            let word = state_status(state).word;
            format!(
                "{}. This Task reaches {names} once it runs.",
                word.trim_end_matches('.')
            )
        }
        (Some(names), Some(ConnectorSetting::AskFirst)) => {
            format!("Claude in this Task can work in {names} through Ensemblr, asking you first.")
        }
        (Some(names), Some(_)) => {
            format!("Claude in this Task can work in {names} through Ensemblr.")
        }
    };
    Look {
        lit: on.is_some() && running && !linked.is_empty(),
        label,
        tip,
    }
}

/// `name` cut to [`LABEL_MOST`] characters, the cut marked.
fn shortened(name: &str) -> String {
    if name.chars().count() <= LABEL_MOST {
        return name.to_owned();
    }
    let kept: String = name.chars().take(LABEL_MOST - 1).collect();
    format!("{kept}…")
}

/// "Website, API and 2 more", or `None` for no Projects.
fn named(linked: &[EnsemblrProjectInfo]) -> Option<String> {
    let names: Vec<&str> = linked.iter().map(|project| project.name.as_str()).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some((*one).to_owned()),
        [first @ .., last] if names.len() <= NAMED => {
            Some(format!("{} and {last}", first.join(", ")))
        }
        _ => {
            let shown = names.get(..NAMED - 1).unwrap_or_default().join(", ");
            Some(format!("{shown} and {} more", names.len() - (NAMED - 1)))
        }
    }
}

/// What the menu says under its setting about the Task's reach, if
/// anything: that it links nothing yet, or that its links wait while the
/// Bridge is Off.
pub(crate) fn reach_line(
    linked: usize,
    effective: Option<ConnectorSetting>,
) -> Option<&'static str> {
    match (linked, effective) {
        (0, Some(setting)) if setting != ConnectorSetting::Off => Some(NO_LINKS),
        (1.., Some(ConnectorSetting::Off)) => Some(OFF_WITH_LINKS),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
