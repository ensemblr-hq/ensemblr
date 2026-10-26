//! What phase 16 records on a Workspace's Subject so another Machine can
//! carry it on (ADR 0113): its Workspace lease changing hands, the Bundle
//! parts that move its git state, its `.context/`, its Sessions'
//! transcripts and timelines, and its Collaborators. One variant of
//! [`crate::events::WorkspaceEvent`], `Sync`, tagged `sync`, and folded
//! apart from the record into a [`WorkspaceSync`]; the record ignores it.
//!
//! Everything here comes from another Machine once it syncs, so nothing is
//! trusted: an oid is checked when read ([`GitOid`]), a `.context/` path is
//! a [`RepoPath`], and the daemon checks a bundled ref's name before any
//! git command sees it.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use ensemblr_event::{BlobRef, EventId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::branch::{BaseBranch, BranchName};
use crate::id::SessionId;
use crate::project::ProjectName;
use crate::repo_path::RepoPath;
use crate::timeline::TimelineSeq;

/// Where Ensemblr's own refs live in a Project's clone. Every ref a bundle
/// carries is under it, and under the Workspace's id below that.
pub const REF_ROOT: &str = "refs/ensemblr/";

/// A git object id: 40 lowercase hex characters (SHA-1), or 64 (SHA-256).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitOid(String);

/// Text that isn't a git object id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a git object id: {0:?}")]
pub struct InvalidGitOid(pub String);

impl GitOid {
    /// Reads `text` as git prints an oid.
    ///
    /// # Errors
    ///
    /// [`InvalidGitOid`] when it isn't 40 or 64 lowercase hex characters,
    /// so it can never reach a git command as an option.
    pub fn parse(text: &str) -> Result<Self, InvalidGitOid> {
        let hex = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if hex && matches!(text.len(), 40 | 64) {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidGitOid(text.to_owned()))
        }
    }

    /// The oid as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GitOid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for GitOid {
    type Err = InvalidGitOid;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl Serialize for GitOid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for GitOid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// The remote-tracking tip a bundle left out: what the claimer fetches
/// from origin before it applies the bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleBase {
    /// The Base branch.
    pub branch: BaseBranch,
    /// Its tip when the bundle was written.
    pub tip: GitOid,
}

/// A ref a bundle carries: a checkpoint, an Orphaned ref or the archive
/// ref, under [`REF_ROOT`] and the Workspace's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundledRef {
    /// The full ref name, `refs/ensemblr/…`.
    pub name: String,
    /// Its tip.
    pub tip: GitOid,
}

/// One Bundle part: one upload of a Workspace bundle. Part 0 holds
/// everything origin doesn't have; part `n` only what changed since part
/// `n - 1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleRecord {
    /// Its number in the chain since the last part 0.
    pub part: u32,
    /// The Owned branch's tip. The claimer takes it from here, never from
    /// the bundle's ref list, which leaves out a ref origin already has.
    pub head: GitOid,
    /// The Owned branch.
    pub branch: BranchName,
    /// What the bundle left out, if it left out a base.
    pub base: Option<BundleBase>,
    /// The WIP commit: its tree is the worktree, uncommitted and untracked
    /// files included, its parent `head`.
    pub wip: GitOid,
    /// What the claimer must have before the bundle applies.
    pub prerequisites: Vec<GitOid>,
    /// The checkpoint, Orphaned and archive refs, as bundled.
    pub refs: Vec<BundledRef>,
    /// The bundle's bytes in order, split to fit the server's file limit.
    pub chunks: Vec<BlobRef>,
    /// Their total length in bytes.
    pub size: u64,
}

/// What a `.context/` file holds on the server, as Concierge's Scratch
/// keeps it (Concierge ADR 0074).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContextContent {
    /// Its bytes, as a blob.
    Stored {
        /// The blob.
        blob: BlobRef,
    },
    /// It is over the size limit, so only its size travels.
    TooLarge {
        /// Its size in bytes.
        size: u64,
    },
    /// It was removed.
    Removed,
}

/// A `.context/` file that changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextFile {
    /// Its path inside `.context/`.
    pub path: RepoPath,
    /// What it holds now.
    pub content: ContextContent,
}

/// Something that happened to a Workspace's sync: its lease, its parts,
/// its files elsewhere, its Collaborators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncEvent {
    /// The holder stored a Bundle part while idle, so a Machine that takes
    /// the lease after a timeout starts from it.
    BundleStored {
        /// The part.
        bundle: BundleRecord,
    },
    /// The holder gave up the Workspace lease, after its last part.
    WorkspaceReleased {
        /// The Machine that asked for it, if one did.
        to: Option<MachineId>,
        /// The last part.
        bundle: BundleRecord,
    },
    /// A Machine took the lease and restored the Workspace.
    LeaseTaken {
        /// The Machine.
        machine: MachineId,
        /// The Machine whose lease timed out first, if one did.
        cut_off: Option<MachineId>,
    },
    /// A Machine asked the holder for a Hand-over (Move here).
    HandOverAsked {
        /// The Machine that asked.
        machine: MachineId,
        /// Its name, for the holder to show.
        name: String,
        /// Whether the holder stops its turns and run scripts first ("Stop
        /// it and move here").
        stop: bool,
    },
    /// What a Machine changed after the lease left it, kept as an Orphaned
    /// ref and uploaded so every Machine keeps it.
    OrphanKept {
        /// The Machine whose changes it holds.
        machine: MachineId,
        /// The Orphaned ref.
        name: String,
        /// The part that carries it.
        bundle: BundleRecord,
    },
    /// `.context/` files changed.
    ContextStored {
        /// They.
        files: Vec<ContextFile>,
    },
    /// A part of a Session's Harness transcript (Concierge ADR 0074). Part 0
    /// starts it again.
    TranscriptStored {
        /// The Session.
        session: SessionId,
        /// The part's number.
        part: u32,
        /// Its bytes.
        blob: BlobRef,
        /// The transcript's length once this part is on.
        bytes: u64,
    },
    /// A range of a Session's timeline, as JSON lines, which other Machines
    /// read but never write.
    TimelineStored {
        /// The Session.
        session: SessionId,
        /// The first entry.
        from: TimelineSeq,
        /// The last entry.
        through: TimelineSeq,
        /// The lines.
        blob: BlobRef,
    },
    /// The Workspace's owner invited another Account (Concierge ADR 0086).
    CollaboratorInvited {
        /// The Account.
        account: AccountId,
        /// Its email address.
        email: EmailAddress,
        /// Its public key's fingerprint (ADR 0098).
        fingerprint: String,
    },
    /// The owner removed a Collaborator.
    CollaboratorRemoved {
        /// The Account.
        account: AccountId,
    },
    /// What a Collaborator needs of the Project, written once before the
    /// first invitation: the Project's own events stay the owner's.
    ProjectShared {
        /// The Project's name.
        name: ProjectName,
        /// Its GitHub repository, as `owner/repo`.
        remote: String,
    },
}

impl SyncEvent {
    /// Every blob the event names: what its envelope lists for the server
    /// (ADR 0074, 0098).
    #[must_use]
    pub fn blobs(&self) -> Vec<BlobRef> {
        match self {
            Self::BundleStored { bundle }
            | Self::WorkspaceReleased { bundle, .. }
            | Self::OrphanKept { bundle, .. } => bundle.chunks.clone(),
            Self::ContextStored { files } => files
                .iter()
                .filter_map(|file| match file.content {
                    ContextContent::Stored { blob } => Some(blob),
                    ContextContent::TooLarge { .. } | ContextContent::Removed => None,
                })
                .collect(),
            Self::TranscriptStored { blob, .. } | Self::TimelineStored { blob, .. } => {
                vec![*blob]
            }
            Self::LeaseTaken { .. }
            | Self::HandOverAsked { .. }
            | Self::CollaboratorInvited { .. }
            | Self::CollaboratorRemoved { .. }
            | Self::ProjectShared { .. } => Vec::new(),
        }
    }
}

/// The newest Bundle part, and the event that named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBundle {
    /// The event; its Machine wrote the part.
    pub event: EventId,
    /// The part.
    pub record: BundleRecord,
    /// Whether it came with a release, not while idle.
    pub released: bool,
}

/// A Hand-over that waits for the holder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOver {
    /// The event that asked.
    pub event: EventId,
    /// The Machine that asked.
    pub machine: MachineId,
    /// Its name.
    pub name: String,
    /// Whether the holder stops its work first.
    pub stop: bool,
}

/// An Orphaned ref every Machine keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orphan {
    /// The Machine whose changes it holds.
    pub machine: MachineId,
    /// The ref.
    pub name: String,
    /// The part that carries it.
    pub bundle: BundleRecord,
}

/// A part of a Session's transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptPart {
    /// Its number.
    pub part: u32,
    /// Its bytes.
    pub blob: BlobRef,
    /// The transcript's length with it.
    pub bytes: u64,
}

/// A range of a Session's timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelinePart {
    /// The first entry.
    pub from: TimelineSeq,
    /// The last.
    pub through: TimelineSeq,
    /// The lines.
    pub blob: BlobRef,
}

/// An Account invited to the Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collaborator {
    /// Its address.
    pub email: EmailAddress,
    /// Its key's fingerprint.
    pub fingerprint: String,
    /// Whether it was removed since.
    pub removed: bool,
}

/// The Project as a Collaborator learns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedProject {
    /// Its name.
    pub name: ProjectName,
    /// Its GitHub repository.
    pub remote: String,
}

/// A Workspace's sync as its events say: [`fold`] of every [`SyncEvent`]
/// on its Subject, in log order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceSync {
    /// The Machine that took the lease last, until it released it.
    pub holder: Option<MachineId>,
    /// The newest Bundle part.
    pub latest: Option<StoredBundle>,
    /// The parts since the last part 0, in order: what a claimer applies.
    pub chain: Vec<BundleRecord>,
    /// The Hand-over that waits, until a release or a claim.
    pub wanted_by: Option<HandOver>,
    /// Every Orphaned ref, oldest first.
    pub orphans: Vec<Orphan>,
    /// `.context/`, each path's newest content.
    pub context: BTreeMap<RepoPath, ContextContent>,
    /// Each Session's transcript parts since its last part 0.
    pub transcripts: BTreeMap<SessionId, Vec<TranscriptPart>>,
    /// Each Session's timeline ranges, in log order.
    pub timelines: BTreeMap<SessionId, Vec<TimelinePart>>,
    /// Every Account ever invited.
    pub collaborators: BTreeMap<AccountId, Collaborator>,
    /// The Project, once it was shared.
    pub project: Option<SharedProject>,
}

/// `state` after `event`, which the event `id` recorded.
#[must_use]
pub fn fold(mut state: WorkspaceSync, id: EventId, event: &SyncEvent) -> WorkspaceSync {
    match event {
        SyncEvent::BundleStored { bundle } => stored(&mut state, id, bundle, false),
        SyncEvent::WorkspaceReleased { bundle, .. } => {
            stored(&mut state, id, bundle, true);
            state.holder = None;
            state.wanted_by = None;
        }
        SyncEvent::LeaseTaken { machine, .. } => {
            state.holder = Some(*machine);
            state.wanted_by = None;
        }
        SyncEvent::HandOverAsked {
            machine,
            name,
            stop,
        } => {
            state.wanted_by = Some(HandOver {
                event: id,
                machine: *machine,
                name: name.clone(),
                stop: *stop,
            });
        }
        SyncEvent::OrphanKept {
            machine,
            name,
            bundle,
        } => state.orphans.push(Orphan {
            machine: *machine,
            name: name.clone(),
            bundle: bundle.clone(),
        }),
        SyncEvent::ContextStored { files } => {
            for file in files {
                state
                    .context
                    .insert(file.path.clone(), file.content.clone());
            }
        }
        SyncEvent::TranscriptStored {
            session,
            part,
            blob,
            bytes,
        } => {
            let parts = state.transcripts.entry(*session).or_default();
            if *part == 0 {
                parts.clear();
            }
            parts.push(TranscriptPart {
                part: *part,
                blob: *blob,
                bytes: *bytes,
            });
        }
        SyncEvent::TimelineStored {
            session,
            from,
            through,
            blob,
        } => state
            .timelines
            .entry(*session)
            .or_default()
            .push(TimelinePart {
                from: *from,
                through: *through,
                blob: *blob,
            }),
        SyncEvent::CollaboratorInvited {
            account,
            email,
            fingerprint,
        } => {
            state.collaborators.insert(
                *account,
                Collaborator {
                    email: email.clone(),
                    fingerprint: fingerprint.clone(),
                    removed: false,
                },
            );
        }
        SyncEvent::CollaboratorRemoved { account } => {
            if let Some(collaborator) = state.collaborators.get_mut(account) {
                collaborator.removed = true;
            }
        }
        SyncEvent::ProjectShared { name, remote } => {
            state.project = Some(SharedProject {
                name: name.clone(),
                remote: remote.clone(),
            });
        }
    }
    state
}

/// Records a part: part 0 starts the chain again.
fn stored(state: &mut WorkspaceSync, id: EventId, bundle: &BundleRecord, released: bool) {
    if bundle.part == 0 {
        state.chain.clear();
    }
    state.chain.push(bundle.clone());
    state.latest = Some(StoredBundle {
        event: id,
        record: bundle.clone(),
        released,
    });
}

#[cfg(test)]
mod tests;
