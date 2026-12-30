//! The shared memory's three tools: save, recall and delete (ADR 0318). Who
//! may call each, and for which place, the policy has settled.

use std::collections::BTreeSet;
use std::sync::Arc;

use chrono::{DateTime, SecondsFormat};
use ensemblr_control::args::workspace::{
    Args, DeleteMemory, MemoryScope, MemoryType, RecallMemory, SaveMemory,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, Origin, OriginKind, Reply};
use ensemblr_core::memory::{
    DraftProblem, Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace, SavedBy,
};
use serde_json::{Value, json};

use crate::memory::{self, Refused, Replaces};
use crate::shared::Shared;

/// The most entries the index answers with.
const INDEX_MAX: usize = 200;

/// The text a recall's answer stops at.
const TEXTS_MAX_BYTES: usize = 64 * 1024;

/// What a save under a used name is told, beside the stored memories.
const IN_USE: &str = "This name is in use. Read these, then save again with `replaces` naming \
     the ids your text covers.";

/// Routes the memory's three ops; `None` for every other. `args` is the call
/// `origin` made of the daemon in `shared`.
pub(super) fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Reply> {
    Some(match args {
        Args::SaveMemory(args) => save(shared, origin, args),
        Args::RecallMemory(args) => recall(shared, origin, args),
        Args::DeleteMemory(args) => delete(shared, origin, args),
        _ => return None,
    })
}

/// `save_memory`: a name in use answers with what is stored under it, so the
/// model reads before it overwrites.
fn save(shared: &Arc<Shared>, origin: &Origin, args: &SaveMemory) -> Reply {
    let OriginKind::Session { harness, .. } = origin.kind else {
        return Err(internal("a save came from no Session"));
    };
    let place = place(shared, origin, args.place)?;
    let replaces = args
        .replaces
        .iter()
        .flatten()
        .map(|id| parsed(id))
        .collect::<Result<Vec<_>, _>>()?;
    let by = SavedBy::Agent {
        harness,
        at: chrono::Utc::now().timestamp_millis(),
    };
    let draft = MemoryDraft {
        name: args.name.clone(),
        kind: kind(args.kind),
        description: args.description.clone(),
        text: args.text.clone(),
    };
    let ids: Vec<String> = replaces.iter().map(ToString::to_string).collect();
    match memory::save(shared, place, draft, &Replaces::Agent(replaces), by) {
        Ok(saved) => Ok(json!({
            "saved": true,
            "id": saved.id.to_string(),
            "name": saved.draft.name,
            "place": scope_word(&saved.place),
            "replaced": ids,
        })),
        Err(Refused::InUse(stored)) => Ok(json!({
            "saved": false,
            "message": IN_USE,
            "memories": stored.iter().map(|memory| entry(memory, true)).collect::<Vec<_>>(),
        })),
        Err(refused) => Err(envelope(refused)),
    }
}

/// `delete_memory`.
fn delete(shared: &Arc<Shared>, origin: &Origin, args: &DeleteMemory) -> Reply {
    let id = parsed(&args.id)?;
    let place = place(shared, origin, args.place)?;
    let description = memory::delete(shared, id, Some(&place)).map_err(envelope)?;
    Ok(json!({"deleted": true, "id": id.to_string(), "description": description}))
}

/// `recall_memory`: of this repository and of all repositories, and of all
/// repositories alone when the clone can't be read, which the note says. A
/// search by name or words also reads the Unfiled memories.
fn recall(shared: &Arc<Shared>, origin: &Origin, args: &RecallMemory) -> Reply {
    let here = place(shared, origin, MemoryScope::Repository);
    let note = match &here {
        Ok(_) => ensemblr_base::memory::BACKGROUND.to_owned(),
        Err(_) => format!(
            "{} This clone couldn't be read, so what is remembered for this repository isn't \
             here.",
            ensemblr_base::memory::BACKGROUND
        ),
    };
    let within: Vec<MemoryPlace> = [Some(MemoryPlace::All), here.ok()]
        .into_iter()
        .flatten()
        .collect();
    let search = args.names.is_some() || args.query.is_some();
    let mut memories = memory::read(shared, None).map_err(|error| {
        tracing::error!(%error, "couldn't read the memories");
        internal("the store failed")
    })?;
    memories.retain(|memory| {
        within.contains(&memory.place)
            || (search && matches!(memory.place, MemoryPlace::Unfiled { .. }))
    });
    let (memories, more) = if search {
        matches(memories, args)
    } else {
        index(memories)
    };
    Ok(json!({"memories": memories, "more": more, "note": note}))
}

/// The current index: entries without their texts, all repositories first,
/// and how many didn't fit. All repositories leave this repository's entries
/// their room, up to half.
fn index(memories: Vec<Memory>) -> (Vec<Value>, usize) {
    let more = memories.len().saturating_sub(INDEX_MAX);
    let (everywhere, here): (Vec<_>, Vec<_>) = memories
        .into_iter()
        .partition(|memory| memory.place == MemoryPlace::All);
    let kept = everywhere
        .len()
        .min(INDEX_MAX - here.len().min(INDEX_MAX / 2));
    let entries = everywhere
        .iter()
        .take(kept)
        .chain(here.iter().take(INDEX_MAX - kept))
        .map(|memory| entry(memory, false))
        .collect();
    (entries, more)
}

/// The memories `args` asks for, each with its text, and how many matches
/// were left out.
fn matches(memories: Vec<Memory>, args: &RecallMemory) -> (Vec<Value>, usize) {
    let names: Option<BTreeSet<&str>> = args
        .names
        .as_ref()
        .map(|names| names.iter().map(String::as_str).collect());
    let words: Vec<String> = args
        .query
        .iter()
        .flat_map(|query| query.split_whitespace())
        .map(str::to_lowercase)
        .collect();
    let found: Vec<Memory> = memories
        .into_iter()
        .filter(|memory| {
            let draft = &memory.draft;
            let said =
                format!("{} {} {}", draft.name, draft.description, draft.text).to_lowercase();
            names
                .as_ref()
                .is_none_or(|names| names.contains(draft.name.as_str()))
                && words.iter().all(|word| said.contains(word))
        })
        .collect();
    let limit = args.limit.and_then(|limit| usize::try_from(limit).ok());
    let mut bytes = 0;
    let shown: Vec<Value> = found
        .iter()
        .take(limit.unwrap_or(10))
        .take_while(|memory| {
            bytes += memory.draft.text.len();
            bytes <= TEXTS_MAX_BYTES
        })
        .map(|memory| entry(memory, true))
        .collect();
    let more = found.len() - shown.len();
    (shown, more)
}

/// `memory` as an agent reads it, with its `text` or without.
fn entry(memory: &Memory, text: bool) -> Value {
    let (saved_by, saved_at) = match &memory.by {
        SavedBy::Agent { harness, at } => (harness.word().to_owned(), Some(*at)),
        SavedBy::User { at } => ("the user".to_owned(), Some(*at)),
        SavedBy::Imported => ("an import".to_owned(), None),
    };
    let saved_at = saved_at
        .and_then(DateTime::from_timestamp_millis)
        .map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true));
    let mut entry = json!({
        "id": memory.id.to_string(),
        "name": memory.draft.name,
        "place": scope_word(&memory.place),
        "type": memory.draft.kind.as_str(),
        "description": memory.draft.description,
        "savedBy": saved_by,
        "savedAt": saved_at,
    });
    if let Some(object) = entry.as_object_mut() {
        if let MemoryPlace::Unfiled { folder } = &memory.place {
            object.insert("folder".to_owned(), folder.clone().into());
        }
        if text {
            object.insert("text".to_owned(), memory.draft.text.clone().into());
        }
    }
    entry
}

/// The word an agent has for where `place` is: `unsorted` for an Unfiled
/// memory, which only a search reaches.
const fn scope_word(place: &MemoryPlace) -> &'static str {
    match place {
        MemoryPlace::All => "all",
        MemoryPlace::Unfiled { .. } => "unsorted",
        _ => "repository",
    }
}

/// Where `scope` is for `origin`'s Workspace.
///
/// # Errors
///
/// `conflict` with git's reason when the clone can't be read, so nothing is
/// filed under its Project alone instead.
fn place(
    shared: &Arc<Shared>,
    origin: &Origin,
    scope: MemoryScope,
) -> Result<MemoryPlace, Envelope> {
    if scope == MemoryScope::All {
        return Ok(MemoryPlace::All);
    }
    let workspace = origin
        .workspace
        .ok_or_else(|| internal("the caller has no Workspace"))?;
    memory::place_of(shared, workspace).map_err(|reason| {
        Envelope::new(
            Code::Conflict,
            format!(
                "Ensemblr can't read this clone, so it can't tell which repository the memory \
                 is for: {reason}"
            ),
        )
    })
}

/// The id `text` spells; a spelling that is no id names no memory here.
fn parsed(text: &str) -> Result<MemoryId, Envelope> {
    text.parse().map_err(|_| not_here(text))
}

/// The refusal for an id that no memory of the place has.
fn not_here(id: &str) -> Envelope {
    Envelope::new(
        Code::NotFound,
        format!("`{id}` isn't a memory of that place now. Recall it again."),
    )
}

/// What the agent is told of a `refused` write.
fn envelope(refused: Refused) -> Envelope {
    match refused {
        Refused::NotHere(id) => not_here(&id.to_string()),
        Refused::Secret => Envelope::new(
            Code::InvalidArgs,
            "The text holds a secret or a token. Save it without the value.",
        ),
        Refused::Invalid(problem) => Envelope::new(
            Code::InvalidArgs,
            match problem {
                DraftProblem::Name => {
                    "`name` takes `a-z`, `0-9`, `-` and `_`, from 1 to 64 characters."
                }
                DraftProblem::Description => "`description` is one line of 1 to 200 characters.",
                DraftProblem::Text => "`text` is from 1 to 8192 bytes.",
            },
        ),
        Refused::InUse(_) => internal("a name in use wasn't answered"),
        Refused::Store(error) => {
            tracing::error!(%error, "couldn't write the memory");
            internal("the store failed")
        }
    }
}

/// An `internal` refusal, saying `what` went wrong in the log.
fn internal(what: &str) -> Envelope {
    tracing::warn!(what, "a memory call failed");
    Envelope::new(
        Code::Internal,
        "The memory failed in Ensemblr. Retry once; if it fails again, tell the user.",
    )
}

/// The word a memory's type goes by.
const fn kind(kind: MemoryType) -> MemoryKind {
    match kind {
        MemoryType::User => MemoryKind::User,
        MemoryType::Feedback => MemoryKind::Feedback,
        MemoryType::Project => MemoryKind::Project,
        MemoryType::Reference => MemoryKind::Reference,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::memory::{Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace, SavedBy};

    use super::{INDEX_MAX, index};

    #[test]
    fn a_long_list_of_all_repositories_leaves_this_repository_its_entries() {
        let memory = |name: &str, place: MemoryPlace| Memory {
            id: MemoryId::from_uuid(uuid::Uuid::now_v7()),
            place,
            draft: MemoryDraft {
                name: name.to_owned(),
                kind: MemoryKind::Project,
                description: "a made-up fact".to_owned(),
                text: "Text.".to_owned(),
            },
            by: SavedBy::Imported,
        };
        let here = MemoryPlace::Repository {
            origin: "example.com/acme/heron".to_owned(),
        };
        let mut memories: Vec<Memory> = (0..INDEX_MAX + 100)
            .map(|_| memory("everywhere", MemoryPlace::All))
            .collect();
        memories.extend((0..5).map(|_| memory("here", here.clone())));

        let (entries, more) = index(memories);

        assert_eq!(entries.len(), INDEX_MAX);
        assert_eq!(more, 105);
        let named_here = entries.iter().filter(|entry| entry["name"] == "here");
        assert_eq!(named_here.count(), 5);
    }
}
