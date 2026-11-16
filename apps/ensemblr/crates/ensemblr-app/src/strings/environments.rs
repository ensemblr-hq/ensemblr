//! Words for Environments in Settings, the Add dialog, `ssh`'s questions and
//! the version-mismatch message (phase 19 §3.5, §7.1, §8). Plain words for
//! people: an Environment is another computer running Ensemblr.

use ensemblr_client::{DialError, Older};

/// The pane's name in the nav and its title.
pub(crate) const PANE: &str = "Environments";
/// The line under the pane's title.
pub(crate) const PANE_LINE: &str =
    "The computers Ensemblr works on. Each one runs its own copy of Ensemblr.";
/// The own Environment, on a Mac.
#[cfg(target_os = "macos")]
pub(crate) const THIS_MACHINE: &str = "This Mac";
/// The own Environment, on Linux.
#[cfg(not(target_os = "macos"))]
pub(crate) const THIS_MACHINE: &str = "This computer";
/// The section holding the list.
pub(crate) const LIST_TITLE: &str = "Your computers";
/// The pane's add button.
pub(crate) const ADD: &str = "Add Environment…";
/// Its tooltip.
pub(crate) const ADD_TIP: &str = "Connect to another computer over SSH";
/// A fact's label: its version.
pub(crate) const FACT_VERSION: &str = "Version";
/// What the own Environment's route says.
pub(crate) const ROUTE_OWN: &str = "On this computer";
/// A fact value when nothing is known yet.
pub(crate) const UNKNOWN: &str = "Not known yet";
/// The row's Reconnect button, an icon: its tooltip.
pub(crate) const RECONNECT: &str = "Reconnect";
/// The row's ⋯ button: its tooltip.
pub(crate) const MORE: &str = "More actions";
/// The ⋯ menu: show the log.
pub(crate) const SHOW_LOG: &str = "Show Log";
/// Hide it.
pub(crate) const HIDE_LOG: &str = "Hide Log";
/// Edit the entry.
pub(crate) const EDIT: &str = "Edit…";
/// Remove the entry.
pub(crate) const REMOVE: &str = "Remove…";
/// The row's Details disclosure: what it holds, as it reads closed, such
/// as "Version 0.3.0 · 4 addresses · What ssh said".
pub(crate) fn details(version: Option<&str>, count: usize, said: bool) -> String {
    version
        .map(|version| format!("{FACT_VERSION} {version}"))
        .into_iter()
        .chain((count > 0).then(|| addresses(count)))
        .chain(said.then(|| "What ssh said".to_owned()))
        .collect::<Vec<_>>()
        .join(" · ")
}
/// How many network addresses a Machine has: "1 address", "4 addresses".
pub(crate) fn addresses(count: usize) -> String {
    if count == 1 {
        "1 address".to_owned()
    } else {
        format!("{count} addresses")
    }
}
/// Nothing in the log yet.
pub(crate) const LOG_EMPTY: &str = "Nothing to show. Ensemblr there hasn't said anything.";
/// The empty list, under the own row.
pub(crate) const NONE_ADDED: &str =
    "No other computers yet. Add one to run agents there, then work on it from here.";
/// What the Remove dialog asks.
pub(crate) fn remove_title(name: &str) -> String {
    format!("Remove {name}?")
}
/// What it explains.
pub(crate) const REMOVE_BODY: &str = "Ensemblr stops connecting to it. Nothing on that computer changes: its Workspaces and Sessions stay where they are, and you can add it again.";
/// Its button.
pub(crate) const REMOVE_OK: &str = "Remove";
/// The Cancel button.
pub(crate) const CANCEL: &str = "Cancel";

/// How an Environment stands, as the chip says.
pub(crate) const STATE_READY: &str = "Connected";
/// Connecting.
pub(crate) const STATE_CONNECTING: &str = "Connecting";
/// Can't be reached.
pub(crate) const STATE_UNREACHABLE: &str = "Can't be reached";
/// Needs an update.
pub(crate) const STATE_UPDATE: &str = "Needs an update";

/// The Duplicate state.
pub(crate) fn state_duplicate(of: &str) -> String {
    format!("Same Environment as {of}")
}

// The Add dialog.

/// Its title.
pub(crate) const ADD_TITLE: &str = "Add Environment";
/// Its title while editing.
pub(crate) const EDIT_TITLE: &str = "Edit Environment";
/// What it is.
pub(crate) const ADD_BODY: &str = "Ensemblr signs in with your own SSH setup, so a host from your ~/.ssh/config works as it is. Ensemblr must be installed on that computer.";
/// Field label.
pub(crate) const FIELD_HOST: &str = "Host";
/// Its placeholder.
pub(crate) const FIELD_HOST_PLACEHOLDER: &str = "build-box or build.example.com";
/// Field label.
pub(crate) const FIELD_USER: &str = "User";
/// Field label.
pub(crate) const FIELD_PORT: &str = "Port";
/// Placeholder.
pub(crate) const FIELD_OPTIONAL: &str = "Optional";
/// Field label.
pub(crate) const FIELD_KEY: &str = "Key file";
/// The key file's picker.
pub(crate) const KEY_CHOOSE: &str = "Choose";
/// No key file.
pub(crate) const KEY_NONE: &str = "Use the default key or the SSH agent";
/// The Advanced disclosure.
pub(crate) const ADVANCED: &str = "Advanced";
/// The remote command.
pub(crate) const FIELD_COMMAND: &str = "Remote command";
/// Its note.
pub(crate) const FIELD_COMMAND_NOTE: &str =
    "Leave empty to find Ensemblr on that computer by itself.";
/// The connect button.
pub(crate) const CONNECT: &str = "Connect";
/// While dialing.
pub(crate) const CONNECTING: &str = "Connecting…";
/// After a successful connection: the save button.
pub(crate) const SAVE: &str = "Add";
/// Save after editing.
pub(crate) const SAVE_EDIT: &str = "Save";
/// Try again after a failure.
pub(crate) const TRY_AGAIN: &str = "Try again";
/// The failure's title.
pub(crate) const FAILED: &str = "Couldn't connect";

/// What a form problem says.
pub(crate) const PROBLEM_HOST: &str = "Enter a host name or an address.";
/// A host that ssh would read as an option.
pub(crate) const PROBLEM_HOST_DASH: &str = "A host can't start with a dash.";
/// A bad port.
pub(crate) const PROBLEM_PORT: &str = "The port is a number from 1 to 65535.";
/// A user that ssh would read as an option.
pub(crate) const PROBLEM_USER: &str = "A user can't start with a dash.";

/// The line after a good connection: what answered.
pub(crate) fn connected_line(machine: &str, version: &str) -> String {
    format!("Connected to {machine}, running Ensemblr {version}.")
}

// ssh's questions.

/// A password prompt's title.
pub(crate) fn password_title(host: &str) -> String {
    format!("Password for {host}")
}
/// A passphrase prompt's title.
pub(crate) fn passphrase_title(file: &str) -> String {
    format!("Passphrase for {file}")
}
/// Their note.
pub(crate) const SECRET_NOTE: &str = "Ensemblr passes it to ssh and keeps nothing unless you say so. Nothing is sent to the other computer by Ensemblr.";
/// The remember switch.
pub(crate) const REMEMBER: &str = "Remember in the keychain";
/// The field's placeholder.
pub(crate) const SECRET_PLACEHOLDER: &str = "Password";
/// The passphrase's.
pub(crate) const PASSPHRASE_PLACEHOLDER: &str = "Passphrase";
/// Submit.
pub(crate) const SUBMIT: &str = "Continue";
/// A new host's title.
pub(crate) const HOST_KEY_TITLE: &str = "Trust this computer?";
/// What it says above ssh's text.
pub(crate) const HOST_KEY_BODY: &str = "You haven't connected to this computer before. Check that the fingerprint is the one it should have.";
/// Its button.
pub(crate) const HOST_KEY_OK: &str = "Connect";
/// Other questions.
pub(crate) const OTHER_TITLE: &str = "ssh is asking";
/// Their field.
pub(crate) const OTHER_PLACEHOLDER: &str = "Answer";

// What isn't reachable.

/// The message for an Environment whose version doesn't match, naming the
/// older side (§3.5). `older` is `None` when the other side said nothing.
pub(crate) fn mismatch(machine: &str, older: Option<Older>) -> String {
    match older {
        Some(Older::Environment) => {
            format!("{machine} runs an older Ensemblr. Update Ensemblr there.")
        }
        Some(Older::App) => {
            format!("This app is older than Ensemblr on {machine}. Update this app.")
        }
        None => format!("{machine} runs another version of Ensemblr. Update the older one."),
    }
}

/// What the other computer's failed dial says, in words; `ssh`'s own text
/// goes under it verbatim.
pub(crate) fn dial_problem(machine: &str, error: &DialError) -> String {
    match error {
        DialError::NoPipe { .. } => {
            format!("{machine}'s Ensemblr is older than this app. Update Ensemblr there.")
        }
        DialError::Channel { theirs, ours, .. } => format!(
            "{machine} runs Ensemblr's {theirs} channel and this app is {ours}. Each channel reaches its own."
        ),
        DialError::Ssh { .. } => format!("ssh couldn't reach {machine}."),
        DialError::Pipe { .. } => format!("Ensemblr couldn't start on {machine}."),
        DialError::Socket { .. } => format!("Nothing answers on {machine}."),
        DialError::Fleet { failure, .. } => super::fleet::tunnel_failure(failure, machine),
    }
}

/// The mismatch screen's title.
pub(crate) const MISMATCH_TITLE: &str = "Versions don't match";
/// Its action.
pub(crate) const MISMATCH_RETRY: &str = "Check again";

// Settings' header.

/// The switcher's tooltip; its label is the Environment's name.
pub(crate) const SWITCH_TIP: &str = "Choose the computer whose settings these are";
/// A greyed switcher entry's tip.
pub(crate) const SWITCH_OFFLINE: &str = "Not connected";
/// The Copy button's tooltip, beside the switcher.
pub(crate) const COPY_TIP: &str = "Copy these settings to another computer";
/// In place of a pane while another Environment's settings are on their way.
pub(crate) fn reading(machine: &str) -> String {
    format!("Reading {machine}'s settings…")
}
/// In place of a pane while that Environment can't be reached.
pub(crate) fn unreachable(machine: &str) -> String {
    format!("{machine} can't be reached. Its settings show here once it connects.")
}
/// The tooltip of a control that picks a file or folder on this computer,
/// off while Settings edits another.
pub(crate) const PICK_ELSEWHERE: &str =
    "Type the path on that computer: this picker only browses this one.";

// The sidebar's Environments section (B7 reads these).

/// The Environments section of the sidebar.
pub(crate) const SECTION: &str = "Environments";
/// A greyed row's line.
pub(crate) const CANT_REACH: &str = "Can't be reached";
/// Its click.
pub(crate) const RETRY_NOW: &str = "Try again now";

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
