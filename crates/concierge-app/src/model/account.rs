//! Settings' Account section as plain data (ADR 0065, ADR 0070): what the
//! user's entries come to before they go to the daemon, the lines each step
//! says, the Machines as rows, and what a failed request is called.

use concierge_client::{AccountMachine, ClientError, FailureKind, PendingSignIn, SignedInAccount};
use concierge_core::{EmailAddress, MachineId, SignInCode};

use crate::model::automations::relative;

/// What the pane says while this Machine isn't signed in.
pub(crate) const SIGNED_OUT_LINE: &str = "Sign in to a Sync server to keep this Machine's \
     Projects, Automations and Tasks in sync with your other Machines. Without one, everything \
     stays on this Machine.";

/// What the Sync server's field shows while it is empty.
pub(crate) const SERVER_PLACEHOLDER: &str = "https://sync.example.com";

/// What the email field shows while it is empty.
pub(crate) const EMAIL_PLACEHOLDER: &str = "you@example.com";

/// What the code field shows while it is empty.
pub(crate) const CODE_PLACEHOLDER: &str = "123456";

/// What the pane says to a server's address that is missing.
const SERVER_MISSING: &str = "Enter the Sync server's address.";

/// What the pane says to a code that isn't six digits.
const CODE_INVALID: &str = "A code is six digits.";

/// What "Sign in" says it does.
pub(crate) const SIGN_IN_LINE: &str = "The server mails a six-digit code to the address. An \
     address without an Account gets a new one.";

/// What the Sync server's row says.
pub(crate) const SERVER_ROW_LINE: &str = "The address of the server you run.";

/// What the email row says.
pub(crate) const EMAIL_ROW_LINE: &str = "Where the server mails the code.";

/// What the code row says.
pub(crate) const CODE_ROW_LINE: &str = "Six digits, from the email.";

/// What the Machines list is.
pub(crate) const MACHINES_LINE: &str = "Every Machine signed in to this Account.";

/// What signing this Machine out comes to.
pub(crate) const SIGN_OUT_LINE: &str =
    "It needs a new code to sign in again. Everything on it stays.";

/// What the pane says while the Account lists no Machines.
pub(crate) const NO_MACHINES: &str = "No Machines listed yet.";

/// What the user was doing when a request ran or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Asking the server to mail a code.
    SendCode,
    /// Signing in with the code.
    SignIn,
    /// Forgetting the code that waits, to start again.
    UseAnotherAddress,
    /// Signing another Machine out.
    SignOutMachine(MachineId),
    /// Signing this Machine out.
    SignOutThisMachine,
    /// Forgetting the Account here when the server can't be told.
    ForgetAccount,
}

/// A request that failed, and where the pane says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failed {
    pub(crate) action: Action,
    /// What went wrong, in words for the user.
    pub(crate) message: String,
    /// What kind of refusal the daemon gave, when it gave one.
    pub(crate) kind: Option<FailureKind>,
}

impl Failed {
    /// Whether the Sync server refused or couldn't be reached while this
    /// Machine was being signed out, which "Sign out here only" answers.
    pub(crate) fn can_forget_here(&self) -> bool {
        self.action == Action::SignOutThisMachine && self.kind == Some(FailureKind::SyncServer)
    }
}

/// The Sync server's address as typed, or why it can't be one. The daemon
/// decides whether it is a server it can reach.
pub(crate) fn check_server(text: &str) -> Result<String, String> {
    let server = text.trim();
    if server.is_empty() {
        Err(SERVER_MISSING.to_owned())
    } else {
        Ok(server.to_owned())
    }
}

/// The email address as typed, or why it isn't one.
pub(crate) fn check_email(text: &str) -> Result<EmailAddress, String> {
    EmailAddress::parse(text).map_err(|error| sentence(&error.to_string()))
}

/// The code as typed, or why it isn't one.
pub(crate) fn check_code(text: &str) -> Result<SignInCode, String> {
    SignInCode::parse(text).map_err(|_| CODE_INVALID.to_owned())
}

/// `text` as a sentence: its first letter capital and a full stop at the
/// end.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut sentence: String = first.to_uppercase().chain(chars).collect();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence
}

/// What a failed request says: the daemon's own words, written for people,
/// or what went wrong reaching it.
pub(crate) fn failure_message(error: &ClientError) -> String {
    match error {
        ClientError::Daemon(failure) => failure.message.clone(),
        other => other.to_string(),
    }
}

/// What kind of refusal `error` is, when the daemon refused.
pub(crate) const fn failure_kind(error: &ClientError) -> Option<FailureKind> {
    match error {
        ClientError::Daemon(failure) => Some(failure.kind),
        _ => None,
    }
}

/// The line above the code field.
pub(crate) fn code_sent_line(pending: &PendingSignIn) -> String {
    format!(
        "We sent a code to `{}`. It works for ten minutes.",
        pending.email
    )
}

/// What signing in with the code does, when it makes the Account.
pub(crate) fn new_account_line(pending: &PendingSignIn) -> Option<String> {
    pending
        .new_account
        .then(|| format!("Signing in makes a new Account on `{}`.", pending.server))
}

/// The line over the Machines.
pub(crate) fn signed_in_line(account: &SignedInAccount) -> String {
    format!("Signed in to `{}` as `{}`.", account.server, account.email)
}

/// One Machine in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MachineRow {
    pub(crate) id: MachineId,
    pub(crate) name: String,
    /// Whether it is the Machine the app runs on, which has no "Sign out"
    /// here: the button below the list signs it out.
    pub(crate) this: bool,
    /// When the server last heard from another Machine, as "Last seen 5
    /// min ago".
    pub(crate) seen: Option<String>,
}

/// `machines` as rows, `now` being milliseconds since the Unix epoch.
pub(crate) fn machine_rows(machines: &[AccountMachine], now: u64) -> Vec<MachineRow> {
    machines
        .iter()
        .map(|machine| MachineRow {
            id: machine.id,
            name: machine.name.clone(),
            this: machine.this,
            seen: (!machine.this).then(|| last_seen(machine.last_seen, now)),
        })
        .collect()
}

/// When the server last heard from a Machine.
fn last_seen(at: i64, now: u64) -> String {
    match u64::try_from(at) {
        Ok(at) if at > 0 => format!("Last seen {}", relative(at, now)),
        _ => "Not seen yet".to_owned(),
    }
}

#[cfg(test)]
mod tests;
