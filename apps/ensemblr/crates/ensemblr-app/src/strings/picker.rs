//! The words of several Environments in the sidebar, on the Board's cards and
//! in the composer's Environment picker (phase 19, ADR 0189).

use ensemblr_client::Older;

use crate::model::environment_picker::{EnvState, Unavailable};
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

pub(crate) use super::environments::{CANT_REACH as UNREACHABLE, RETRY_NOW as RETRY_TIP, SECTION};

/// What a row says while its Environment is dialing.
pub(crate) const CONNECTING: Msg = msg("picker-connecting");

/// What a row says when this app and that Environment need one another's
/// update.
pub(crate) const NEEDS_UPDATE: Msg = msg("picker-needs-update");

/// What a Ready Environment's row says in the footer's popover.
pub(crate) const CONNECTED: Msg = msg("picker-connected");

/// The popover's button to the Environments pane of Settings.
pub(crate) const OPEN_SETTINGS: Msg = msg("picker-open-settings");

/// The globe's tip: its name, and the worst state when something isn't Ready.
pub(crate) fn globe_tip(worst: Option<EnvState>) -> String {
    match worst {
        None => SECTION.to_string(),
        Some(EnvState::Duplicate(_)) => {
            tr_with("picker-globe-tip-duplicate", &[("section", SECTION.into())])
        }
        Some(state) => tr_with(
            "picker-globe-tip-state",
            &[
                ("section", SECTION.into()),
                ("state", self::state(state).into()),
            ],
        ),
    }
}

/// A row for an Environment that is another entry's.
pub(crate) fn same_as(name: &str) -> String {
    tr_with("picker-same-as", &[("name", name.into())])
}

/// What the row says for `state`.
pub(crate) fn state(state: EnvState) -> &'static str {
    match state {
        EnvState::Ready => "",
        EnvState::Connecting => CONNECTING.get(),
        EnvState::Unreachable => UNREACHABLE.into(),
        EnvState::Incompatible(_) => NEEDS_UPDATE.get(),
        EnvState::Duplicate(_) => tr("picker-state-duplicate"),
    }
}

/// What to do about a mismatch of versions, in the details.
pub(crate) fn update(older: Option<Older>, machine: &str) -> String {
    super::environments::mismatch(machine, older)
}

/// The Environment mark's tip on a Workspace row or a card.
pub(crate) fn mark_tip(name: &str) -> String {
    tr_with("picker-mark-tip", &[("name", name.into())])
}

/// The composer's Environment button's tip.
pub(crate) const PICKER_TIP: Msg = msg("picker-environment-tip");

/// The tip while attachments hold the button.
pub(crate) const PICKER_HELD: Msg = msg("picker-environment-held");

/// What the menu says about the choice's effect, under its first entry.
pub(crate) const PICKER_NOTE: Msg = msg("picker-environment-note");

/// The menu's heading.
pub(crate) const PICKER_HEADING: Msg = msg("picker-environment-heading");

/// A choice that can't be picked.
pub(crate) fn unavailable(why: &Unavailable) -> String {
    match why {
        Unavailable::NoRemote => tr("picker-unavailable-no-remote").to_owned(),
        Unavailable::Down(down) => state(*down).to_owned(),
    }
}

/// A choice that clones the Project first.
pub(crate) const CLONES_FIRST: Msg = msg("picker-clones-first");

/// The tip on a New Workspace dialog's Machine picker, naming `machine` in
/// full.
pub(crate) fn runs_on(machine: &str) -> String {
    tr_with(
        "picker-environment-tip-named",
        &[("machine", machine.into())],
    )
}

/// A clone that couldn't reach the repository from `machine`.
pub(crate) fn clone_unreachable(machine: &str) -> String {
    tr_with("picker-clone-unreachable", &[("machine", machine.into())])
}

/// The composer's line while it clones.
pub(crate) fn cloning(machine: &str) -> String {
    tr_with("picker-cloning", &[("machine", machine.into())])
}

/// The tip on the button that clears a failure.
pub(crate) const DISMISS: Msg = msg("picker-dismiss");

/// The Cancel button while it clones.
pub(crate) const CANCEL: Msg = msg("picker-cancel");

/// Why a switch stopped, when the Workspace changed under it.
pub(crate) const TOUCHED: Msg = msg("picker-touched");

/// Why a switch stopped, when the Project can't be cloned.
pub(crate) const NO_REMOTE: Msg = msg("picker-no-remote");

/// Why a switch can't start yet: a cancelled one's work is still ending.
pub(crate) const CANCEL_FINISHING: Msg = msg("picker-cancel-finishing");

/// The line before why a New Workspace dialog's clone failed. The dialog's
/// Machine picker names the Machine, so this leaves the room to the reason.
pub(crate) const CLONE_FAILED: Msg = msg("picker-clone-failed");

/// The line before a failure's own words.
pub(crate) fn failed(machine: &str) -> String {
    tr_with("picker-failed", &[("machine", machine.into())])
}
