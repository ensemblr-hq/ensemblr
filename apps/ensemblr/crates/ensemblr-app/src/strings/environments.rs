//! Words for Environments in Settings, the Add dialog, `ssh`'s questions and
//! the version-mismatch message (phase 19 §3.5, §7.1, §8). Plain words for
//! people: an Environment is another computer running Ensemblr.

use ensemblr_client::{DialError, Older};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The line under the pane's title.
pub(crate) const PANE_LINE: Msg = msg("environments-pane-line");
/// The own Environment, on a Mac.
#[cfg(target_os = "macos")]
pub(crate) const THIS_MACHINE: Msg = msg("environments-this-machine-mac");
/// The own Environment, on Linux.
#[cfg(not(target_os = "macos"))]
pub(crate) const THIS_MACHINE: Msg = msg("environments-this-machine-other");
/// The section holding the list.
pub(crate) const LIST_TITLE: Msg = msg("environments-list-title");
/// The pane's add button.
pub(crate) const ADD: Msg = msg("environments-add");
/// Its tooltip.
pub(crate) const ADD_TIP: Msg = msg("environments-add-tip");
/// What the own Environment's route says.
pub(crate) const ROUTE_OWN: Msg = msg("environments-route-own");
/// A fact value when nothing is known yet.
pub(crate) const UNKNOWN: Msg = msg("environments-unknown");
/// The row's Reconnect button, an icon: its tooltip.
pub(crate) const RECONNECT: Msg = msg("environments-reconnect");
/// The row's ⋯ button: its tooltip.
pub(crate) const MORE: Msg = msg("environments-more");
/// The ⋯ menu: show the log.
pub(crate) const SHOW_LOG: Msg = msg("environments-show-log");
/// Hide it.
pub(crate) const HIDE_LOG: Msg = msg("environments-hide-log");
/// Edit the entry.
pub(crate) const EDIT: Msg = msg("environments-edit");
/// Remove the entry.
pub(crate) const REMOVE: Msg = msg("environments-remove");
/// The row's Details disclosure: what it holds, as it reads closed, such
/// as "Version 0.3.0 · 4 addresses · What ssh said".
pub(crate) fn details(version: Option<&str>, count: usize, said: bool) -> String {
    version
        .map(|version| {
            tr_with(
                "environments-details-version",
                &[("version", version.into())],
            )
        })
        .into_iter()
        .chain((count > 0).then(|| addresses(count)))
        .chain(said.then(|| tr("environments-details-said").to_owned()))
        .collect::<Vec<_>>()
        .join(" · ")
}
/// How many network addresses a Machine has: "1 address", "4 addresses".
pub(crate) fn addresses(count: usize) -> String {
    tr_with("environments-addresses", &[("count", count.into())])
}
/// Nothing in the log yet.
pub(crate) const LOG_EMPTY: Msg = msg("environments-log-empty");
/// The empty list, under the own row.
pub(crate) const NONE_ADDED: Msg = msg("environments-none-added");
/// What the Remove dialog asks.
pub(crate) fn remove_title(name: &str) -> String {
    tr_with("environments-remove-title", &[("name", name.into())])
}
/// What it explains.
pub(crate) const REMOVE_BODY: Msg = msg("environments-remove-body");
/// Its button.
pub(crate) const REMOVE_OK: Msg = msg("environments-remove-ok");
/// The Cancel button.
pub(crate) const CANCEL: Msg = msg("environments-cancel");

/// How an Environment stands, as the chip says.
pub(crate) const STATE_READY: Msg = msg("environments-state-ready");
/// Connecting.
pub(crate) const STATE_CONNECTING: Msg = msg("environments-state-connecting");
/// Can't be reached.
pub(crate) const STATE_UNREACHABLE: Msg = msg("environments-state-unreachable");
/// Needs an update.
pub(crate) const STATE_UPDATE: Msg = msg("environments-state-update");

/// The Duplicate state.
pub(crate) fn state_duplicate(of: &str) -> String {
    tr_with("environments-state-duplicate", &[("of", of.into())])
}

// The Add dialog.

/// Its title.
pub(crate) const ADD_TITLE: Msg = msg("environments-add-title");
/// Its title while editing.
pub(crate) const EDIT_TITLE: Msg = msg("environments-edit-title");
/// What it is.
pub(crate) const ADD_BODY: Msg = msg("environments-add-body");
/// Field label.
pub(crate) const FIELD_HOST: Msg = msg("environments-field-host");
/// Its placeholder.
pub(crate) const FIELD_HOST_PLACEHOLDER: Msg = msg("environments-field-host-placeholder");
/// Field label.
pub(crate) const FIELD_USER: Msg = msg("environments-field-user");
/// Field label.
pub(crate) const FIELD_PORT: Msg = msg("environments-field-port");
/// Placeholder.
pub(crate) const FIELD_OPTIONAL: Msg = msg("environments-field-optional");
/// Field label.
pub(crate) const FIELD_KEY: Msg = msg("environments-field-key");
/// The key file's picker.
pub(crate) const KEY_CHOOSE: Msg = msg("environments-key-choose");
/// No key file.
pub(crate) const KEY_NONE: Msg = msg("environments-key-none");
/// The Advanced disclosure.
pub(crate) const ADVANCED: Msg = msg("environments-advanced");
/// The remote command.
pub(crate) const FIELD_COMMAND: Msg = msg("environments-field-command");
/// Its note.
pub(crate) const FIELD_COMMAND_NOTE: Msg = msg("environments-field-command-note");
/// The connect button.
pub(crate) const CONNECT: Msg = msg("environments-connect");
/// While dialing.
pub(crate) const CONNECTING: Msg = msg("environments-connecting");
/// After a successful connection: the save button.
pub(crate) const SAVE: Msg = msg("environments-save");
/// Save after editing.
pub(crate) const SAVE_EDIT: Msg = msg("environments-save-edit");
/// Try again after a failure.
pub(crate) const TRY_AGAIN: Msg = msg("environments-try-again");
/// The failure's title.
pub(crate) const FAILED: Msg = msg("environments-failed");

/// What a form problem says.
pub(crate) const PROBLEM_HOST: Msg = msg("environments-problem-host");
/// A host that ssh would read as an option.
pub(crate) const PROBLEM_HOST_DASH: Msg = msg("environments-problem-host-dash");
/// A bad port.
pub(crate) const PROBLEM_PORT: Msg = msg("environments-problem-port");
/// A user that ssh would read as an option.
pub(crate) const PROBLEM_USER: Msg = msg("environments-problem-user");

/// The line after a good connection: what answered.
pub(crate) fn connected_line(machine: &str, version: &str) -> String {
    tr_with(
        "environments-connected-line",
        &[("machine", machine.into()), ("version", version.into())],
    )
}

// ssh's questions.

/// A password prompt's title.
pub(crate) fn password_title(host: &str) -> String {
    tr_with("environments-password-title", &[("host", host.into())])
}
/// A passphrase prompt's title.
pub(crate) fn passphrase_title(file: &str) -> String {
    tr_with("environments-passphrase-title", &[("file", file.into())])
}
/// Their note.
pub(crate) const SECRET_NOTE: Msg = msg("environments-secret-note");
/// The remember switch.
pub(crate) const REMEMBER: Msg = msg("environments-remember");
/// The field's placeholder.
pub(crate) const SECRET_PLACEHOLDER: Msg = msg("environments-secret-placeholder");
/// The passphrase's.
pub(crate) const PASSPHRASE_PLACEHOLDER: Msg = msg("environments-passphrase-placeholder");
/// Submit.
pub(crate) const SUBMIT: Msg = msg("environments-submit");
/// A new host's title.
pub(crate) const HOST_KEY_TITLE: Msg = msg("environments-host-key-title");
/// What it says above ssh's text.
pub(crate) const HOST_KEY_BODY: Msg = msg("environments-host-key-body");
/// Its button.
pub(crate) const HOST_KEY_OK: Msg = msg("environments-host-key-ok");
/// Other questions.
pub(crate) const OTHER_TITLE: Msg = msg("environments-other-title");
/// Their field.
pub(crate) const OTHER_PLACEHOLDER: Msg = msg("environments-other-placeholder");

// What isn't reachable.

/// The message for an Environment whose version doesn't match, naming the
/// older side (§3.5). `older` is `None` when the other side said nothing.
pub(crate) fn mismatch(machine: &str, older: Option<Older>) -> String {
    match older {
        Some(Older::Environment) => tr_with(
            "environments-mismatch-environment",
            &[("machine", machine.into())],
        ),
        Some(Older::App) => tr_with("environments-mismatch-app", &[("machine", machine.into())]),
        None => tr_with(
            "environments-mismatch-unknown",
            &[("machine", machine.into())],
        ),
    }
}

/// What the other computer's failed dial says, in words; `ssh`'s own text
/// goes under it verbatim.
pub(crate) fn dial_problem(machine: &str, error: &DialError) -> String {
    match error {
        DialError::NoPipe { .. } => {
            tr_with("environments-dial-no-pipe", &[("machine", machine.into())])
        }
        DialError::Channel { theirs, ours, .. } => tr_with(
            "environments-dial-channel",
            &[
                ("machine", machine.into()),
                ("theirs", theirs.to_string().into()),
                ("ours", ours.to_string().into()),
            ],
        ),
        DialError::Ssh { .. } => tr_with("environments-dial-ssh", &[("machine", machine.into())]),
        DialError::Pipe { .. } => tr_with("environments-dial-pipe", &[("machine", machine.into())]),
        DialError::Socket { .. } => {
            tr_with("environments-dial-socket", &[("machine", machine.into())])
        }
        DialError::Fleet { failure, .. } => super::fleet::tunnel_failure(failure, machine),
    }
}

/// The mismatch screen's title.
pub(crate) const MISMATCH_TITLE: Msg = msg("environments-mismatch-title");
/// Its action.
pub(crate) const MISMATCH_RETRY: Msg = msg("environments-mismatch-retry");

// Settings' header.

/// The switcher's tooltip; its label is the Environment's name.
pub(crate) const SWITCH_TIP: Msg = msg("environments-switch-tip");
/// A greyed switcher entry's tip.
pub(crate) const SWITCH_OFFLINE: Msg = msg("environments-switch-offline");
/// The Copy button's tooltip, beside the switcher.
pub(crate) const COPY_TIP: Msg = msg("environments-copy-tip");
/// In place of a pane while another Environment's settings are on their way.
pub(crate) fn reading(machine: &str) -> String {
    tr_with("environments-reading", &[("machine", machine.into())])
}
/// In place of a pane while that Environment can't be reached.
pub(crate) fn unreachable(machine: &str) -> String {
    tr_with("environments-unreachable", &[("machine", machine.into())])
}
/// The tooltip of a control that picks a file or folder on this computer,
/// off while Settings edits another.
pub(crate) const PICK_ELSEWHERE: Msg = msg("environments-pick-elsewhere");

// The sidebar's Environments section (B7 reads these).

/// The Environments section of the sidebar.
pub(crate) const SECTION: Msg = msg("environments-section");
/// A greyed row's line.
pub(crate) const CANT_REACH: Msg = msg("environments-cant-reach");
/// Its click.
pub(crate) const RETRY_NOW: Msg = msg("environments-retry-now");

/// The tooltip of the key file's clear button in the Add dialog.
pub(crate) const KEY_CLEAR_TIP: Msg = msg("environments-key-clear-tip");
/// The name of a Machine that has none yet.
pub(crate) const ANOTHER_MACHINE: Msg = msg("environments-another-machine");

#[cfg(test)]
mod tests {
    use super::details;

    #[test]
    fn details_name_what_the_disclosure_holds() {
        assert_eq!(
            details(Some("0.3.0"), 4, true),
            "Version 0.3.0 · 4 addresses · What ssh said"
        );
        assert_eq!(details(None, 1, false), "1 address");
        assert_eq!(details(Some("0.3.0"), 0, false), "Version 0.3.0");
    }
}
