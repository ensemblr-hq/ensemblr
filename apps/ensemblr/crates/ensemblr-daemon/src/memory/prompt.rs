//! What a turn's preamble says of the shared memory: the index, once per
//! Harness process and again after a compaction or clear, and the reminder to save.
//!
//! Both travel with the turn and not in the system prompt, which Claude Code
//! and Codex keep from a conversation's first start.

use std::sync::Arc;

use ensemblr_base::memory::{Note, block};
use ensemblr_control::audience::MemoryUse;
use ensemblr_core::memory::{Memory, MemoryPlace};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_policy::Spelling;

use crate::shared::Shared;
use crate::store::StoreError;

/// The line a caller who may save gets with every turn. Without it no Harness
/// saved a correction on its own.
const REMINDER: &str = "If this message corrects how you work or states a lasting rule, \
     preference or fact, save it with {tool:save_memory} before you answer.";

/// Where a Harness process stands with the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Index {
    /// It keeps its own memory, so it is told nothing.
    Off,
    /// It has yet to be told.
    Owed,
    /// It has been told.
    Told,
}

impl Index {
    /// Where a new process stands, started with its own memory on or off.
    pub(crate) const fn new(native_memory: bool) -> Self {
        if native_memory { Self::Off } else { Self::Owed }
    }

    /// Where it stands after its context was compacted or cleared.
    pub(crate) const fn forgotten(self) -> Self {
        match self {
            Self::Off => Self::Off,
            Self::Owed | Self::Told => Self::Owed,
        }
    }

    /// Where it stands once a turn reached the Harness, with the index in it
    /// when `indexed`.
    pub(crate) const fn told(self, indexed: bool) -> Self {
        if indexed { Self::Told } else { self }
    }

    /// `preamble` with the memory's part of `session`'s turn in `workspace`
    /// after it: the index where it is owed, then the reminder where the
    /// caller may save now. Returns the text, and whether the index is in it,
    /// so it counts as told once the turn reaches the Harness.
    pub(crate) fn added(
        self,
        shared: &Arc<Shared>,
        session: SessionId,
        workspace: WorkspaceId,
        preamble: Option<String>,
    ) -> (Option<String>, bool) {
        if self == Self::Off {
            return (preamble, false);
        }
        let index = (self == Self::Owed)
            .then(|| index_block(shared, workspace))
            .and_then(|read| {
                read.inspect_err(|error| tracing::warn!(%error, "couldn't read the memories"))
                    .ok()
            });
        let told = index.is_some();
        let parts = [preamble, index.flatten(), reminder(shared, session)];
        let text = parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
        ((!text.is_empty()).then_some(text), told)
    }
}

/// The index of what is remembered for `workspace`, without the texts: all
/// repositories first, which [`block`] keeps from crowding out the
/// repository's.
/// A clone that can't be read gets all repositories alone.
fn index_block(shared: &Arc<Shared>, workspace: WorkspaceId) -> Result<Option<String>, StoreError> {
    let here = super::place_of(shared, workspace)
        .inspect_err(|error| tracing::warn!(%error, "the index leaves the repository out"))
        .ok();
    let within: Vec<MemoryPlace> = [Some(MemoryPlace::All), here]
        .into_iter()
        .flatten()
        .collect();
    let memories = super::read(shared, Some(&within))?;
    let notes = |everywhere: bool| -> Vec<Note<'_>> {
        memories
            .iter()
            .filter(|memory| (memory.place == MemoryPlace::All) == everywhere)
            .map(line)
            .collect()
    };
    Ok(block(&[
        ("All repositories", &notes(true)),
        ("This repository", &notes(false)),
    ]))
}

/// `memory` as the index lists it.
fn line(memory: &Memory) -> Note<'_> {
    Note {
        name: &memory.draft.name,
        kind: memory.draft.kind.as_str(),
        description: &memory.draft.description,
        text: None,
    }
}

/// [`REMINDER`], where `session` may save now: its launch let it, and it is
/// neither in Plan Mode nor Read only.
fn reminder(shared: &Shared, session: SessionId) -> Option<String> {
    let facts = shared.agent.modes.facts(session)?;
    let saves =
        crate::control::server::registry(shared).memory_use(session) >= MemoryUse::Repository;
    let may = saves && !facts.modes.normalized().plan && facts.mode != PermissionMode::ReadOnly;
    may.then(|| ensemblr_policy::brief::render(REMINDER, Spelling::of(facts.harness)))
}
