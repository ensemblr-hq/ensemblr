//! What a failed Account request says, in words a person can act on.

use concierge_core::EmailAddress;
use concierge_protocol::{Failure, FailureKind};
use concierge_sync::client::{ServerAddress, SyncError};
use concierge_sync::wire::ErrorKind;

/// Why the server refuses a sign-in for a Machine it still lists.
const STILL_SIGNED_IN: &str = "This Machine is still signed in to an Account on this server, \
    under a token it no longer has. Sign it out from another of the Account's Machines, or ask \
    the server's operator to remove it, then sign in again.";

/// A request that failed at the Sync server, as the clients get it: a
/// wrong code as [`FailureKind::WrongCode`], so a client knows to ask for
/// it again, and everything else as [`FailureKind::SyncServer`].
pub(super) fn sync_failure(error: &SyncError, server: &ServerAddress) -> Failure {
    let kind = if error.kind() == Some(ErrorKind::WrongCode) {
        FailureKind::WrongCode
    } else {
        FailureKind::SyncServer
    };
    Failure::new(kind, explain(error, server))
}

/// `error` in words a person can act on.
pub(crate) fn explain(error: &SyncError, server: &ServerAddress) -> String {
    match error {
        SyncError::Refused(body) => match (body.kind, body.retry_after_seconds) {
            (ErrorKind::RateLimited, Some(seconds)) if !body.message.contains("Try again") => {
                format!("{} {}", sentence(&body.message), try_again(seconds))
            }
            // The server keeps refusing a Machine id signed in under a
            // token it no longer has (ADR 0011); only a sign-out frees it.
            (ErrorKind::MachineSignedIn, _) => STILL_SIGNED_IN.to_owned(),
            _ => sentence(&body.message),
        },
        SyncError::Unreachable { reason } => {
            sentence(&format!("Couldn't reach {server}: {reason}"))
        }
        // The server did nothing wrong: say what happened here.
        SyncError::Local { reason } => {
            sentence(&format!("Couldn't use a file on this computer: {reason}"))
        }
        SyncError::NotSyncServer { status, server: by } => {
            not_sync_server(server, *status, by.as_deref())
        }
        SyncError::UnsupportedApi { .. } => sentence(&error.to_string()),
    }
}

/// What an answer that isn't from a Sync server says, and what to check.
fn not_sync_server(server: &ServerAddress, status: u16, by: Option<&str>) -> String {
    let by = by.map_or_else(String::new, |by| format!(" (server: {by})"));
    if (200..300).contains(&status) {
        format!(
            "{server} answered HTTP {status}{by}, but not with what a Concierge Sync server \
             sends. Check that the address is the Sync server's and that the proxy or tunnel in \
             front of it passes its answers through."
        )
    } else {
        format!(
            "{server} answered HTTP {status}{by}, which isn't an answer from a Concierge Sync \
             server. Check that the proxy or tunnel in front of it sends this hostname to the \
             Sync server."
        )
    }
}

/// When to ask again, in whole minutes.
fn try_again(seconds: u32) -> String {
    match seconds.div_ceil(60) {
        0 | 1 => "Try again in a minute.".to_owned(),
        minutes => format!("Try again in {minutes} minutes."),
    }
}

/// `text` as a sentence: a capital first letter and a full stop.
fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    let mut sentence: String = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    if !sentence.ends_with(['.', '!', '?']) {
        sentence.push('.');
    }
    sentence
}

/// Bad input from a client.
pub(super) fn invalid(error: &dyn std::error::Error) -> Failure {
    Failure::new(FailureKind::InvalidRequest, sentence(&error.to_string()))
}

/// The notice a code that stopped working leaves.
pub(super) fn code_stopped(email: &EmailAddress) -> String {
    format!("The code sent to {email} expired or was tried too often. Send a new one.")
}

/// The notice a forced sign-out leaves when the server wasn't told.
pub(super) fn not_told(error: &SyncError, server: &ServerAddress) -> String {
    format!(
        "Signed out on this Machine only. {} {server} still lists this Machine as signed in, so \
         it refuses this Machine's next sign-in there until another of the Account's Machines \
         or the server's operator signs it out.",
        explain(error, server)
    )
}
