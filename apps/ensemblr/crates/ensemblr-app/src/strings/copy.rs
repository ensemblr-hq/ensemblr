//! Words for copying settings and sign-ins between Environments, and for
//! Open in over SSH (phase 19 §7.2 to §7.4, §9).

/// "Copy settings to…"'s title.
pub(crate) const SETTINGS_TITLE: &str = "Copy settings";
/// What it does.
pub(crate) fn settings_body(from: &str) -> String {
    format!(
        "Your settings on {from} are written to the computer you pick. Settings on that computer that you haven't set here stay as they are."
    )
}
/// The picker's label.
pub(crate) const COPY_TO: &str = "Copy to";
/// While the plan loads.
pub(crate) const PLANNING: &str = "Counting settings…";
/// What would be written.
pub(crate) fn will_write(count: usize, to: &str) -> String {
    match count {
        0 => format!("Nothing to copy: you haven't set anything that travels to {to}."),
        1 => format!("1 setting will be written to {to}."),
        n => format!("{n} settings will be written to {to}."),
    }
}
/// What stays.
pub(crate) fn left_out(keys: &[&str]) -> String {
    const SHOWN: usize = 5;
    let shown = keys
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let more = keys.len().saturating_sub(SHOWN);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!("Left out because they belong to one computer: {shown}{tail}.")
}
/// The button.
pub(crate) fn settings_ok(count: usize) -> String {
    match count {
        1 => "Copy 1 setting".to_owned(),
        n => format!("Copy {n} settings"),
    }
}
/// The button before the count is known.
pub(crate) const SETTINGS_OK_PLAIN: &str = "Copy settings";
/// The working button.
pub(crate) const COPYING: &str = "Copying…";
/// The toast after a copy.
pub(crate) fn settings_copied(count: usize, to: &str) -> String {
    match count {
        1 => format!("Copied 1 setting to {to}."),
        n => format!("Copied {n} settings to {to}."),
    }
}
/// Cancel.
pub(crate) const CANCEL: &str = "Cancel";
/// The plan couldn't be read.
pub(crate) const PLAN_FAILED: &str = "Couldn't read the settings to copy.";

/// "Copy sign-in to…"'s title.
pub(crate) const SIGN_IN_TITLE: &str = "Copy sign-in";
/// What it does.
pub(crate) fn sign_in_body(from: &str) -> String {
    format!("Pick a sign-in on {from} and the computer to give it to.")
}
/// The what picker's label.
pub(crate) const WHAT: &str = "Sign-in";
/// GitHub's row.
pub(crate) const GITHUB: &str = "GitHub";
/// Its note.
pub(crate) const GITHUB_NOTE: &str = "Copies the token gh prints for github.com, which can be a GH_TOKEN set for Ensemblr there. It is never saved on this computer.";
/// Linear's row.
pub(crate) const LINEAR: &str = "Linear";
/// Its note.
pub(crate) const LINEAR_NOTE: &str = "Linear signs each computer in separately: your browser opens here and the other computer gets its own access. Tokens are never copied.";
/// An Infisical row.
pub(crate) fn infisical(label: &str) -> String {
    format!("Infisical: {label}")
}
/// Its note.
pub(crate) const INFISICAL_NOTE: &str = "Copies the Machine Identity's client id and secret. The secret passes through this app once and is never saved here.";
/// The weaker file store's warning.
pub(crate) fn file_store(to: &str) -> String {
    format!(
        "{to} keeps secrets in a file, not in a keychain, because it has none. Anyone who can read that user's files can read this sign-in."
    )
}
/// The button.
pub(crate) const SIGN_IN_OK: &str = "Copy sign-in";
/// The toast after a copy.
pub(crate) fn sign_in_copied(what: &str, to: &str) -> String {
    format!("Copied the {what} sign-in to {to}.")
}
/// The toast after Linear's own sign-in.
pub(crate) fn linear_connected(to: &str) -> String {
    format!("Linear is connected on {to}.")
}
/// Waiting for the browser.
pub(crate) const WAITING_BROWSER: &str = "Waiting for you to finish in your browser…";
/// Nothing to copy.
pub(crate) const NO_SIGN_INS: &str = "Nothing to copy.";

/// The Open in menu's note for a Workspace on another computer.
pub(crate) const REMOTE_NOTE: &str = "Opens over SSH with your own SSH setup.";
