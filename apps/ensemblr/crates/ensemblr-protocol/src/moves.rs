//! The Move (ADR 0194): sending a Workspace to another Environment because
//! the user asked. Daemons never talk to each other (ADR 0189), so the app
//! holds a client for each side and drives it: the source answers the first
//! group of [`MoveRequest`]s, the target the second. The source's `Finish`
//! is the commit point; before it a failed Move rolls back, after it the
//! Move only rolls forward.
//!
//! Rides [`crate::Request::Move`] (`{"type":"move","op":"check",…}`); the
//! answers are [`crate::Response::Move`] (`{"type":"move","answer":…}`) and
//! a refusal is [`crate::Failure::Move`]. The package's bytes move in
//! [`crate::BlobChunk`]s of at most [`crate::BLOB_CHUNK_MAX`].

use std::path::PathBuf;

use ensemblr_core::session::HarnessId;
use ensemblr_core::{
    BranchName, EnvironmentId, MoveId, ProjectId, SessionId, WorkspaceId, WorkspaceName,
};
use serde::{Deserialize, Serialize};

use crate::blob::{BlobChunk, BlobHash};
use crate::info::WorkspaceSummary;

/// A request about a Move. The first group is asked of the source, the
/// second of the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum MoveRequest {
    /// Whether `workspace` can move now, and what the dialog shows. Holds
    /// nothing → `Checked`.
    Check {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Holds the Workspace, checks it isn't busy and writes the package →
    /// `Prepared`.
    Prepare {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Environment it goes to.
        to: EnvironmentId,
    },
    /// Up to `len` bytes of the package from `offset` → `Chunk`. Refreshes
    /// the hold.
    Read {
        /// The Move.
        mv: MoveId,
        /// Where to start.
        offset: u64,
        /// At most this many bytes, and at most [`crate::BLOB_CHUNK_MAX`].
        len: u32,
    },
    /// The commit point: archives the source's copy and writes its
    /// `MovedAway` → `Finished`. Asked again after it worked, it answers
    /// the same.
    Finish {
        /// The Move.
        mv: MoveId,
    },
    /// Lifts the hold and deletes the package; the source stays live →
    /// `Abandoned`.
    Abandon {
        /// The Move.
        mv: MoveId,
    },
    /// What became of a Move this Environment started → `State`.
    Status {
        /// The Move.
        mv: MoveId,
    },
    /// Makes room for a package → `Receiving`.
    Receive {
        /// What is coming.
        manifest: Box<MoveManifest>,
        /// The target's clone of the Project, which the app made first.
        project: ProjectId,
    },
    /// The next bytes of the package, in order → `Received`.
    Write {
        /// The Move.
        mv: MoveId,
        /// Where these bytes start: the size received so far.
        offset: u64,
        /// The bytes, in base64.
        bytes: String,
    },
    /// Checks the hash, then restores git, the worktree, `.context/` and the
    /// transcripts. The Workspace isn't live yet → `Applied`.
    Apply {
        /// The Move.
        mv: MoveId,
    },
    /// Takes the events and rows in and makes the Workspace live. Asked
    /// again after it worked, it answers the same → `Committed`.
    Commit {
        /// The Move.
        mv: MoveId,
    },
    /// Removes what `Receive` and `Apply` made → `Discarded`. Refused once
    /// committed.
    Discard {
        /// The Move.
        mv: MoveId,
    },
    /// The arrivals not yet committed or discarded, for an app to finish →
    /// `Pending`.
    Pending,
}

/// An answer to a [`MoveRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum MoveResponse {
    /// What `Check` found.
    Checked(MoveCheck),
    /// The package is written.
    Prepared(Box<MovePrepared>),
    /// Bytes of the package.
    Chunk(BlobChunk),
    /// The source's copy is archived and marked as moved.
    Finished,
    /// The hold is lifted.
    Abandoned,
    /// What became of the Move.
    State {
        /// Its state.
        state: MoveState,
    },
    /// The target is ready for the package.
    Receiving {
        /// The most bytes one `Write` may carry.
        chunk: u32,
    },
    /// The bytes were kept.
    Received {
        /// The size received so far.
        received: u64,
    },
    /// The package is unpacked and the worktree made.
    Applied {
        /// The new worktree.
        worktree: PathBuf,
    },
    /// The Workspace is live on the target.
    Committed(Box<WorkspaceSummary>),
    /// What `Receive` and `Apply` made is gone.
    Discarded,
    /// The arrivals waiting for an app.
    Pending {
        /// Each one.
        arrivals: Vec<PendingArrival>,
    },
}

/// What the Move dialog shows about a Workspace, before anything is held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveCheck {
    /// What is running that refuses the Move; empty when it can go.
    pub busy: Vec<MoveBusy>,
    /// The Harnesses its Sessions use, the fake left out.
    pub harnesses: Vec<HarnessId>,
    /// About how many bytes move: the bundle, `.context/` and the
    /// transcripts, before packing.
    pub estimate: u64,
    /// The most one Move carries.
    pub limit: u64,
    /// The Project's normalised origin; `None` when it has no remote and
    /// can't move.
    pub origin: Option<String>,
}

/// Something that refuses a Move while it runs. Terminals that are shells
/// don't count: they don't move (ADR 0189).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "busy", rename_all = "snake_case")]
pub enum MoveBusy {
    /// A turn is starting or running, or waits for an approval or an
    /// answer.
    Turn {
        /// Its Session.
        session: SessionId,
    },
    /// Messages wait to be sent to a Session.
    Queued {
        /// The Session.
        session: SessionId,
        /// How many.
        count: u32,
    },
    /// A run script runs.
    RunScript {
        /// Its name.
        name: String,
    },
    /// The setup script runs.
    Setup,
    /// A job waits in or runs from the compute queue.
    Job {
        /// What the queue shows it as.
        label: String,
    },
}

/// What a package holds and where it came from, which `Prepare` answers and
/// `Receive` takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveManifest {
    /// The Move.
    pub mv: MoveId,
    /// The Workspace.
    pub workspace: WorkspaceId,
    /// The source's Environment.
    pub from: EnvironmentId,
    /// The source's Machine's name.
    pub from_machine: String,
    /// The Workspace's name.
    pub name: WorkspaceName,
    /// Its Owned branch.
    pub branch: BranchName,
    /// The Project's origin, normalised, which finds the target's clone.
    pub origin: String,
    /// The URL the target clones it from when it has no clone.
    pub origin_url: String,
    /// The Harnesses its Sessions use, the fake left out.
    pub harnesses: Vec<HarnessId>,
    /// How many Sessions it has.
    pub sessions: u32,
    /// The package's size in bytes.
    pub size: u64,
    /// The package's SHA-256.
    pub hash: BlobHash,
    /// `.context/` entries left out: links, sockets and pipes.
    pub skipped: Vec<String>,
}

/// A package is written and waits to be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovePrepared {
    /// What it holds.
    pub manifest: MoveManifest,
    /// The most bytes one `Read` returns.
    pub chunk: u32,
}

/// An arrival the target holds and no app has finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingArrival {
    /// What came.
    pub manifest: MoveManifest,
    /// `Apply` finished: its worktree is made and only `Commit` is left.
    pub applied: bool,
}

/// What became of a Move, as its source tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveState {
    /// The package is written and the Workspace is held.
    Prepared,
    /// The source archived its copy: the Move rolls forward from here.
    Finished,
    /// The app gave it up and the source is live again.
    Abandoned,
    /// The hold ran out before `Finish`.
    Expired,
    /// The user restored the archived copy on the source, so the target's
    /// arrival must be discarded.
    Reclaimed,
    /// This Environment has no such Move.
    Unknown,
}

/// Why a Move request was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum MoveFailure {
    /// Something runs in the Workspace.
    #[error("something runs in the Workspace")]
    Busy {
        /// What.
        busy: Vec<MoveBusy>,
    },
    /// The Workspace is held for a Move: what it answers to other requests
    /// that would change it or start work in it.
    #[error("the Workspace is being moved")]
    Moving {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The Workspace is archived, missing or still being made.
    #[error("the Workspace isn't live")]
    NotLive,
    /// The Project has no remote, so the target can't clone it.
    #[error("the Project has no remote")]
    NoRemote,
    /// The target is this Environment.
    #[error("the Workspace is already on this Environment")]
    SameEnvironment,
    /// The package is over what a Move carries.
    #[error("{size} bytes is over the {limit} a Move carries")]
    TooLarge {
        /// What it would be.
        size: u64,
        /// The most.
        limit: u64,
        /// The biggest parts, by name and size, for the dialog to say what
        /// to clean up.
        largest: Vec<(String, u64)>,
    },
    /// The target hasn't room for the package.
    #[error("the package needs {needed} bytes and {free} are free")]
    DiskFull {
        /// What it needs.
        needed: u64,
        /// What is free.
        free: u64,
    },
    /// The target already has this Workspace live.
    #[error("the Workspace is already live here")]
    AlreadyHere,
    /// The target's branch has commits the bundle doesn't.
    #[error("branch {branch} here has commits that the Workspace doesn't")]
    BranchDiverged {
        /// The branch.
        branch: BranchName,
    },
    /// The branch is checked out in another worktree on the target.
    #[error("branch {branch} is checked out at {}", at.display())]
    BranchCheckedOut {
        /// The branch.
        branch: BranchName,
        /// Where.
        at: PathBuf,
    },
    /// The target's origin lacks a commit the bundle builds on.
    #[error("commit {commit} is missing from the Project's remote")]
    BaseMissing {
        /// The commit.
        commit: String,
    },
    /// The target's disk takes two of the package's names for one, as a
    /// case-insensitive one takes `A.md` and `a.md`.
    #[error("the disk takes {first} and {second} for one file")]
    NamesCollide {
        /// The one placed first, relative to the worktree.
        first: String,
        /// The one that would have replaced it.
        second: String,
    },
    /// The Workspace has live Child worktrees, which a Move doesn't carry:
    /// merge them back or discard them first (ADR 0205).
    #[error("the Workspace has Child worktrees")]
    HasChildWorktrees,
    /// A `Write` didn't start where the last one ended.
    #[error("the bytes should start at {expected}")]
    OutOfOrder {
        /// The offset the daemon expected.
        expected: u64,
    },
    /// The bytes received don't hash to what the manifest said.
    #[error("the bytes received don't match their hash")]
    HashMismatch,
    /// The hold ran out before `Finish`.
    #[error("the Move took too long and was given up")]
    Expired,
    /// There is no such Move here.
    #[error("no such Move")]
    Unknown,
    /// `Discard` after `Commit`: the Workspace lives here now.
    #[error("the Move is committed")]
    Committed,
    /// git or the disk failed; the log has the detail.
    #[error("the Move failed: {reason}")]
    Failed {
        /// A short reason.
        reason: String,
    },
}
