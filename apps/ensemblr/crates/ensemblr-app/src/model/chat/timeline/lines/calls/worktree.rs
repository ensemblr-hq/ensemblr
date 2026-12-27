//! The ledger line of a child worktree's three control calls (phase 21,
//! ADR 0206), in one sentence of the call's own: "Cut worktree Auth from
//! you/main", "Merged Auth into you/main: 4 files", "Discarded Auth, kept
//! as refs/ensemblr/…". A refused merge says why and which files. Their
//! facts come from the call's input and its JSON result; one the result
//! lacks leaves its words out, so a card never names what it doesn't know.

use ensemblr_ui::timeline::CallState;
use serde_json::Value;

use crate::model::workspaces::Store;
use crate::strings::control_calls::{self, Op};
use crate::strings::worktree_marks as words;

/// Which of the three a call is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    /// `start_conversation` with a new worktree's name.
    Cut,
    /// `merge_worktree`.
    Merge,
    /// `discard_worktree`.
    Discard,
}

/// Returns the worktree operation named by `op` and `input`, if any.
fn which(op: Op, input: &Value) -> Option<Which> {
    match op {
        Op::MergeWorktree => Some(Which::Merge),
        Op::DiscardWorktree => Some(Which::Discard),
        Op::StartConversation => text(input, &["worktreeName"]).map(|_| Which::Cut),
        _ => None,
    }
}

/// `input` of a merge or discard with the name `store` has for the Child
/// worktree it asks for by id in that id's place; `None` for another call or
/// an id the store doesn't know.
pub(super) fn named_input(op: Op, input: &Value, store: Option<&Store>) -> Option<Value> {
    if !matches!(op, Op::MergeWorktree | Op::DiscardWorktree) {
        return None;
    }
    let id = text(input, &["worktreeId"])?;
    let child = store?
        .workspaces
        .values()
        .flat_map(|workspace| &workspace.children)
        .find(|child| child.id.to_string() == id)?;
    let mut named = input.clone();
    named
        .as_object_mut()?
        .insert("worktreeId".to_owned(), Value::from(child.name.as_str()));
    Some(named)
}

/// The first of `names` `value` has as non-empty text.
fn text<'a>(value: &'a Value, names: &[&str]) -> Option<&'a str> {
    names
        .iter()
        .find_map(|name| value.get(name).and_then(Value::as_str))
        .filter(|text| !text.is_empty())
}

/// Returns the worktree sentence when `op` and `input` name one, using its `state` and `result`.
pub(super) fn verb(op: Op, input: &Value, state: &CallState, result: &Value) -> Option<String> {
    let which = which(op, input)?;
    let name = text(result, &["worktree", "name", "worktreeName"])
        .or_else(|| text(input, &["worktreeName", "worktreeId", "worktree"]))
        .unwrap_or("worktree");
    let root = text(result, &["rootBranch", "root_branch"]);
    let running = matches!(state, CallState::Running | CallState::AwaitingApproval);
    Some(match (which, state) {
        (Which::Merge, CallState::Failed { reason }) => refusal(name, result, reason.as_deref()),
        (Which::Cut, CallState::Failed { .. }) => control_calls::cut_failed(name),
        (Which::Discard, CallState::Failed { .. }) => control_calls::discard_failed(name),
        (_, CallState::Stopped | CallState::Refused) => {
            let verb = match which {
                Which::Cut => control_calls::CUT_ATTEMPT,
                Which::Merge => control_calls::MERGE_ATTEMPT,
                Which::Discard => control_calls::DISCARD_ATTEMPT,
            };
            control_calls::interrupted(&words::attempt(verb.get(), name), state)
        }
        (Which::Cut, _) => words::cut(running, name, root),
        (Which::Merge, _) if running => words::merging(name, root),
        (Which::Merge, _) => words::merged(name, root, files(result)),
        (Which::Discard, _) if running => words::discarding(name),
        (Which::Discard, _) => words::discarded(name, text(result, &["snapshotRef", "snapshot"])),
    })
}

/// How many files a merge changed, as its result says.
fn files(result: &Value) -> Option<u32> {
    result
        .get("filesChanged")
        .and_then(Value::as_u64)
        .and_then(|count| u32::try_from(count).ok())
}

/// A refused merge's sentence: the refusal's code in words, with the
/// files it names; its own reason when it has no code.
fn refusal(name: &str, result: &Value, reason: Option<&str>) -> String {
    let refusal = result.get("refusal").unwrap_or(result);
    let files: Vec<String> = refusal
        .get("files")
        .and_then(Value::as_array)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| file.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let why = crate::strings::chat::timeline::worktree_why(text(refusal, &["code"]), reason);
    words::refused(name, why, &files)
}

#[cfg(test)]
mod tests;
