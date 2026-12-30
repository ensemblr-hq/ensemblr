//! The shared memory as Settings shows and changes it. Rides
//! [`crate::Request::Memory`] (`{"type":"memory","op":"subscribe"}`),
//! answered with [`crate::Response::Memory`], and pushed to its
//! subscription as [`crate::Update::Memory`].

use serde::{Deserialize, Serialize};

pub use ensemblr_core::memory::{
    DraftProblem, Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace, MemoryRow, SavedBy,
};

/// A request about the shared memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum MemoryRequest {
    /// The list, and every change of it → `Subscribed`, then `Changed`;
    /// ends with `Unsubscribe`.
    Subscribe,
    /// One memory with its text, for the Edit dialog → `Memory`.
    Read {
        /// The memory.
        id: MemoryId,
    },
    /// Adds a memory, or replaces one → `Saved`.
    Save {
        /// Where it belongs.
        place: MemoryPlace,
        /// Its content.
        draft: MemoryDraft,
        /// The memory it replaces, wherever that one lives: `place` is where
        /// it belongs from now on.
        replaces: Option<MemoryId>,
    },
    /// Move to…, of one memory or a group's shown ones → `Done`.
    Move {
        /// The memories.
        ids: Vec<MemoryId>,
        /// Where they go.
        to: MemoryPlace,
    },
    /// Deletes a memory → `Done`.
    Delete {
        /// The memory.
        id: MemoryId,
    },
    /// Turns the daemon's Shared memory switch on or off → `Done`.
    Set {
        /// Whether it is on from now on.
        on: bool,
    },
}

/// What a [`MemoryRequest`] answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum MemoryResponse {
    /// The list, as the subscription starts.
    Subscribed {
        /// It.
        list: MemoryList,
    },
    /// One memory.
    Memory {
        /// It.
        memory: Memory,
    },
    /// It is saved.
    Saved {
        /// The new memory.
        id: MemoryId,
    },
    /// The memories were moved or deleted.
    Done,
}

/// What changed about the shared memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "memory", rename_all = "snake_case")]
pub enum MemoryUpdate {
    /// The list, as it is now.
    Changed {
        /// It.
        list: MemoryList,
    },
}

/// Why a memory request was refused: a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "refusal", rename_all = "snake_case")]
pub enum MemoryFailure {
    /// The memory was deleted or moved.
    #[error("that memory is gone")]
    Gone,
    /// A field is over its limits.
    #[error("the memory is over its limits: {problem:?}")]
    Invalid {
        /// The field.
        problem: DraftProblem,
    },
    /// It holds a secret or a token.
    #[error("the memory holds a secret or a token")]
    Secret,
}

/// Every memory, without its text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryList {
    /// Whether this daemon's Shared memory switch is on.
    pub on: bool,
    /// All repositories, then repositories, Projects and Unfiled folders.
    pub groups: Vec<MemoryGroup>,
}

/// The Shared memory switch as a Fleet holds it (ADR 0318): of two, the higher
/// revision wins, and off wins a tie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySwitch {
    /// Counts the changes made to it.
    pub revision: u64,
    /// Whether it is on.
    pub on: bool,
}

/// The memories of one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryGroup {
    /// The place.
    pub place: MemoryPlace,
    /// Its memories.
    pub rows: Vec<MemoryInfo>,
}

/// A memory as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryInfo {
    /// Its id.
    pub id: MemoryId,
    /// Its name.
    pub name: String,
    /// Its type.
    pub kind: MemoryKind,
    /// One line about it.
    pub description: String,
    /// Who saved it.
    pub by: SavedBy,
}
