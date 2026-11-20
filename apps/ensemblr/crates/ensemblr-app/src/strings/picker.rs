//! The words of several Environments in the sidebar, on the Board's cards and
//! in the composer's Environment picker (phase 19, ADR 0189).

use ensemblr_client::Older;

use crate::model::environment_picker::{EnvState, Unavailable};

pub(crate) use super::environments::{CANT_REACH as UNREACHABLE, RETRY_NOW as RETRY_TIP, SECTION};

/// What a row says while its Environment is dialing.
pub(crate) const CONNECTING: &str = "Connecting";

/// What a row says when this app and that Environment need one another's
/// update.
pub(crate) const NEEDS_UPDATE: &str = "Needs an update";

/// What a Ready Environment's row says in the footer's popover.
pub(crate) const CONNECTED: &str = "Connected";

/// The popover's button to the Environments pane of Settings.
pub(crate) const OPEN_SETTINGS: &str = "Open settings";

/// The globe's tip: its name, and the worst state when something isn't Ready.
pub(crate) fn globe_tip(worst: Option<EnvState>) -> String {
    match worst {
        None => SECTION.to_owned(),
        Some(EnvState::Duplicate(_)) => format!("{SECTION}: a duplicate"),
        Some(state) => format!("{SECTION}: {}", self::state(state)),
    }
}

/// A row for an Environment that is another entry's.
pub(crate) fn same_as(name: &str) -> String {
    format!("Same Environment as {name}")
}

/// What the row says for `state`.
pub(crate) fn state(state: EnvState) -> &'static str {
    match state {
        EnvState::Ready => "",
        EnvState::Connecting => CONNECTING,
        EnvState::Unreachable => UNREACHABLE,
        EnvState::Incompatible(_) => NEEDS_UPDATE,
        EnvState::Duplicate(_) => "Duplicate",
    }
}

/// What to do about a mismatch of versions, in the details.
pub(crate) fn update(older: Option<Older>, machine: &str) -> String {
    super::environments::mismatch(machine, older)
}

/// The Environment mark's tip on a Workspace row or a card.
pub(crate) fn mark_tip(name: &str) -> String {
    format!("Runs on {name}")
}

/// The composer's Environment button's tip.
pub(crate) const PICKER_TIP: &str = "Where this Workspace runs";

/// The tip while attachments hold the button.
pub(crate) const PICKER_HELD: &str = "Remove attachments to switch Environment";

/// What the menu says about the choice's effect, under its first entry.
pub(crate) const PICKER_NOTE: &str = "Switching makes a new Workspace there and removes this empty one. A terminal opened here closes with it.";

/// The menu's heading.
pub(crate) const PICKER_HEADING: &str = "Environment";

/// A choice that can't be picked.
pub(crate) fn unavailable(why: &Unavailable) -> String {
    match why {
        Unavailable::NoRemote => "This Project has no remote".to_owned(),
        Unavailable::Down(down) => state(*down).to_owned(),
    }
}

/// A choice that clones the Project first.
pub(crate) const CLONES_FIRST: &str = "Clones the Project first";

/// The composer's line while it clones.
pub(crate) fn cloning(machine: &str) -> String {
    format!("Cloning the Project to {machine}…")
}

/// The tip on the button that clears a failure.
pub(crate) const DISMISS: &str = "Dismiss";

/// The Cancel button while it clones.
pub(crate) const CANCEL: &str = "Cancel";

/// Why a switch stopped, when the Workspace changed under it.
pub(crate) const TOUCHED: &str =
    "This Workspace changed while it was being moved, so it stays where it is.";

/// Why a switch stopped, when the Project can't be cloned.
pub(crate) const NO_REMOTE: &str =
    "This Project has no remote, so it can't be cloned to another Environment.";

/// Why a switch can't start yet: a cancelled one's work is still ending.
pub(crate) const CANCEL_FINISHING: &str =
    "The cancelled move is still finishing. Try again once it has.";

/// The line before a failure's own words.
pub(crate) fn failed(machine: &str) -> String {
    format!("Couldn't move the Workspace to {machine}.")
}
