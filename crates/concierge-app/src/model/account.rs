//! Settings' Accounts section as plain data (ADR 0065, 0070, 0097): what
//! the user's entries come to before they go to the daemon, the lines each
//! step says, the Machines as rows, and what a failed request is called.

use concierge_client::{AccountEntry, AccountMachine, ClientError, FailureKind, PendingSignIn};
use concierge_core::{AccountId, EmailAddress, MachineId, SignInCode};

use crate::model::automations::relative;
use crate::model::placement::host;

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

/// What the Accounts section says.
pub(crate) const ACCOUNTS_LINE: &str = "Each Account syncs through its own Sync server. Every \
     Project, Task, Automation and Skill lives in one of them, or on This Machine only.";

/// What an Account's Alias row says (ADR 0100).
pub(crate) const ALIAS_ROW_LINE: &str = "The name this Machine shows the Account by in the \
     Composer, the Quick panel and the sidebar. Leave it empty to show the email address.";

/// What the Default Account row says.
pub(crate) const DEFAULT_ACCOUNT_LINE: &str = "Where new Chats and Tasks outside a Project start.";

/// What the pane says while the Account lists no Machines.
pub(crate) const NO_MACHINES: &str = "No Machines listed yet.";

/// Whether the code step asks for the Recovery key: signing in to an
/// Account that exists already, which a Machine can't read without it.
pub(crate) const fn asks_for_key(pending: &PendingSignIn) -> bool {
    !pending.new_account
}

/// What the user was doing when a request ran or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Asking the server to mail a code.
    SendCode,
    /// Signing in with the code.
    SignIn,
    /// Forgetting the code that waits, to start again.
    UseAnotherAddress,
    /// Forgetting the code that waits, to add no Account after all.
    CancelSignIn,
    /// Signing another Machine out.
    SignOutMachine(MachineId),
    /// Signing this Machine out of an Account.
    SignOutThisMachine(AccountId),
    /// Forgetting an Account here when the server can't be told.
    ForgetAccount(AccountId),
    /// Changing the Default Account.
    SetDefaultAccount,
    /// Unlocking an Account with its Recovery key.
    Unlock(AccountId),
    /// Saying the Recovery key shown for an Account was kept.
    KeyKept(AccountId),
    /// Making a new Recovery key for an Account.
    NewRecoveryKey(AccountId),
    /// Changing an Account's Alias.
    SetAlias(AccountId),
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
    /// The Account whose server refused or couldn't be reached while this
    /// Machine was being signed out of it, which "Sign out here only"
    /// answers.
    pub(crate) fn forgettable(&self) -> Option<AccountId> {
        match self.action {
            Action::SignOutThisMachine(account) if self.kind == Some(FailureKind::SyncServer) => {
                Some(account)
            }
            _ => None,
        }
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

/// What the card of an Account this Machine was signed out of elsewhere
/// says under its address (ADR 0097).
pub(crate) const SIGNED_OUT_ELSEWHERE_LINE: &str = "Another Machine of the Account, or the Sync \
    server's operator, signed this Machine out. Its Tasks and Projects stay here but don't sync \
    until you sign in again.";

/// The line under an Account's address: its server, then when it last
/// synced and how much waits to be sent, when the daemon said. Why syncing
/// is stuck shows apart, as a warning. An Account this Machine was signed
/// out of elsewhere says so instead.
pub(crate) fn card_line(account: &AccountEntry, now: u64) -> String {
    if account.signed_out_elsewhere {
        return format!("{} · Signed out elsewhere", host(&account.server));
    }
    let lines = sync_lines(account, now);
    [
        Some(host(&account.server).to_owned()),
        lines.synced,
        lines.unsent,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Whether this Machine may be the only one the server lists for `account`:
/// signing it out then deletes the Account (ADR 0097). A list the server
/// never sent says nothing either way, so it counts as possibly the last:
/// a warning that turns out needless costs less than a deletion nobody was
/// warned of. [`machines_known`] tells the two apart.
pub(crate) fn is_last_machine(account: &AccountEntry) -> bool {
    !machines_known(account) || matches!(account.machines.as_slice(), [only] if only.this)
}

/// Whether the server's list of `account`'s Machines has been read.
pub(crate) fn machines_known(account: &AccountEntry) -> bool {
    !account.machines.is_empty()
}

/// What the pane says about how syncing goes (ADR 0073), each line only when
/// there is something to say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyncLines {
    /// When this Machine last pushed and pulled everything.
    pub(crate) synced: Option<String>,
    /// How many of its changes the server doesn't have yet.
    pub(crate) unsent: Option<String>,
    /// Why syncing is stuck, as a warning.
    pub(crate) problem: Option<String>,
}

/// The sync lines of `account`, `now` being milliseconds since the Unix
/// epoch. Empty while the daemon hasn't said how syncing goes. Syncing's
/// problem is left out when the Account's own says the same, so one outage
/// shows once.
pub(crate) fn sync_lines(account: &AccountEntry, now: u64) -> SyncLines {
    let Some(sync) = &account.sync else {
        return SyncLines::default();
    };
    SyncLines {
        synced: sync
            .last_synced
            .and_then(|at| u64::try_from(at).ok())
            .filter(|at| *at > 0)
            .map(|at| format!("Last synced {}", relative(at, now))),
        unsent: match sync.unsent {
            0 => None,
            1 => Some("1 change not sent yet".to_owned()),
            unsent => Some(format!("{unsent} changes not sent yet")),
        },
        problem: sync
            .problem
            .clone()
            .filter(|problem| account.problem.as_ref() != Some(problem)),
    }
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
