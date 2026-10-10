//! The Access level and Approval mode a new Task starts with when its
//! request names neither: the ones the user last switched a Task to on this
//! Machine (ADR 0032).
//!
//! They are a preference, not history, so they live in the store's meta
//! table rather than the log, and never sync to another Machine. Only a
//! client's request to change a Task sets them; a Task started with
//! explicit values, an Automation's Run and the daemon's own changes leave
//! them alone.

use concierge_core::{AccessLevel, ApprovalMode};
use concierge_protocol::Failure;

use crate::registry::internal;
use crate::store::StoreHandle;

/// The meta key of the remembered Access level.
const ACCESS_KEY: &str = "new_task_access";
/// The meta key of the remembered Approval mode.
const APPROVAL_MODE_KEY: &str = "new_task_approval_mode";

/// The Access level a new Task starts with when none is remembered.
const DEFAULT_ACCESS: AccessLevel = AccessLevel::FullAccess;
/// The Approval mode a new Task starts with when none is remembered: Ask,
/// so nothing is written without the user seeing it first.
const DEFAULT_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

/// A change the user made to one Task that the next new Task starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The Task's Access level.
    Access(AccessLevel),
    /// The Task's Approval mode.
    ApprovalMode(ApprovalMode),
}

impl Choice {
    /// The meta pair that remembers it.
    fn meta(self) -> (String, String) {
        match self {
            Self::Access(level) => (ACCESS_KEY.to_owned(), level_word(level).to_owned()),
            Self::ApprovalMode(mode) => (APPROVAL_MODE_KEY.to_owned(), mode_word(mode).to_owned()),
        }
    }
}

/// Remembers `choice` for the next new Task. The change it records has
/// already happened, so a store that can't keep it is logged, not
/// reported to the client that asked for the change.
pub(crate) async fn remember(store: &StoreHandle, choice: Choice) {
    if let Err(error) = store
        .append_with_meta(Vec::new(), vec![choice.meta()])
        .await
    {
        tracing::warn!(%error, ?choice, "couldn't remember a choice for the next new Task");
    }
}

/// The Access level and Approval mode a new Task starts with: `access` and
/// `approval_mode` where given, the remembered ones where not, and Full
/// access and Ask where nothing is remembered either.
pub(crate) async fn access_and_mode(
    store: &StoreHandle,
    access: Option<AccessLevel>,
    approval_mode: Option<ApprovalMode>,
) -> Result<(AccessLevel, ApprovalMode), Failure> {
    let access = match access {
        Some(level) => level,
        None => recall(store, ACCESS_KEY, parse_level)
            .await?
            .unwrap_or(DEFAULT_ACCESS),
    };
    let approval_mode = match approval_mode {
        Some(mode) => mode,
        None => recall(store, APPROVAL_MODE_KEY, parse_mode)
            .await?
            .unwrap_or(DEFAULT_APPROVAL_MODE),
    };
    Ok((access, approval_mode))
}

/// The value remembered under `key`, or `None` when there is none or it
/// isn't one this version can read.
async fn recall<T>(
    store: &StoreHandle,
    key: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<Option<T>, Failure> {
    let Some(word) = store.meta(key).await.map_err(|error| internal(&error))? else {
        return Ok(None);
    };
    let value = parse(&word);
    if value.is_none() {
        tracing::warn!(key, %word, "ignored a remembered value this version can't read");
    }
    Ok(value)
}

const fn level_word(level: AccessLevel) -> &'static str {
    match level {
        AccessLevel::Sandboxed => "sandboxed",
        AccessLevel::FolderAccess => "folder_access",
        AccessLevel::HomeAccess => "home_access",
        AccessLevel::FullAccess => "full_access",
    }
}

fn parse_level(word: &str) -> Option<AccessLevel> {
    match word {
        "sandboxed" => Some(AccessLevel::Sandboxed),
        "folder_access" => Some(AccessLevel::FolderAccess),
        "home_access" => Some(AccessLevel::HomeAccess),
        "full_access" => Some(AccessLevel::FullAccess),
        _ => None,
    }
}

const fn mode_word(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => "ask",
        ApprovalMode::Auto => "auto",
    }
}

fn parse_mode(word: &str) -> Option<ApprovalMode> {
    match word {
        "ask" => Some(ApprovalMode::Ask),
        "auto" => Some(ApprovalMode::Auto),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode};

    use super::{level_word, mode_word, parse_level, parse_mode};

    #[test]
    fn every_access_level_reads_back_as_written() {
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
            AccessLevel::FullAccess,
        ] {
            assert_eq!(parse_level(level_word(level)), Some(level));
        }
    }

    #[test]
    fn every_approval_mode_reads_back_as_written() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            assert_eq!(parse_mode(mode_word(mode)), Some(mode));
        }
    }

    #[test]
    fn a_word_this_version_does_not_know_reads_as_nothing_remembered() {
        assert_eq!(parse_level("everything"), None);
        assert_eq!(parse_mode("yolo"), None);
    }
}
