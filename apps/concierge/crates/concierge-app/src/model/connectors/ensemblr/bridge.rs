//! The composer's Ensemblr Bridge button and its menu as plain data
//! (ADR 0186): whether the button's e is lit, the Linked Ensemblr Projects
//! it names beside the e, its tooltip, and what the menu says about the
//! Task's reach.

use concierge_client::{EnsemblrProjectInfo, EnsemblrState};
use concierge_core::ConnectorSetting;

use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

use super::links::{LinkRow, NO_LINKS};
use super::state_status;

/// What the menu says under its title.
pub(crate) const ABOUT: Msg = msg("connectors-bridge-about");

/// What the menu's setting is labelled.
pub(crate) const SETTING_LABEL: Msg = msg("connectors-bridge-setting-label");

/// What the menu says while the Task links Projects and the Bridge is Off.
pub(crate) const OFF_WITH_LINKS: Msg = msg("connectors-bridge-off-with-links");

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
            count => tr_with(
                "connectors-bridge-label-more",
                &[("first", first.into()), ("count", (count - 1).into())],
            ),
        };
        if off {
            tr_with("connectors-bridge-label-off", &[("label", counted.into())])
        } else {
            counted
        }
    });
    let running = *state == EnsemblrState::Running;
    let tip = match (names, on) {
        (None, _) => tr_with(
            "connectors-bridge-tip-no-links",
            &[("no_links", NO_LINKS.get().into())],
        ),
        (Some(names), None) if off => {
            tr_with("connectors-bridge-tip-off", &[("names", names.into())])
        }
        (Some(names), None) => tr_with("connectors-bridge-tip-pending", &[("names", names.into())]),
        (Some(names), Some(_)) if !running => {
            let word = state_status(state).word;
            tr_with(
                "connectors-bridge-tip-not-running",
                &[
                    ("word", word.trim_end_matches('.').into()),
                    ("names", names.into()),
                ],
            )
        }
        (Some(names), Some(ConnectorSetting::AskFirst)) => tr_with(
            "connectors-bridge-tip-ask-first",
            &[("names", names.into())],
        ),
        (Some(names), Some(_)) => tr_with("connectors-bridge-tip-on", &[("names", names.into())]),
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
        [first @ .., last] if names.len() <= NAMED => Some(tr_with(
            "connectors-bridge-names-few",
            &[("first", first.join(", ").into()), ("last", (*last).into())],
        )),
        _ => {
            let shown = names.get(..NAMED - 1).unwrap_or_default().join(", ");
            Some(tr_with(
                "connectors-bridge-names-more",
                &[
                    ("shown", shown.into()),
                    ("count", (names.len() - (NAMED - 1)).into()),
                ],
            ))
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
        (0, Some(setting)) if setting != ConnectorSetting::Off => Some(NO_LINKS.get()),
        (1.., Some(ConnectorSetting::Off)) => Some(OFF_WITH_LINKS.get()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
