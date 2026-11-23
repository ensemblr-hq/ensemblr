//! The ledger line of a child worktree's three control calls (phase 21,
//! ADR 0206), in one sentence of the call's own: "Cut worktree Auth from
//! you/main", "Merged Auth into you/main: 4 files", "Discarded Auth, kept
//! as refs/ensemblr/…". A refused merge says why and which files. Their
//! facts come from the call's input and its JSON result; one the result
//! lacks leaves its words out, so a card never names what it doesn't know.

use ensemblr_ui::timeline::{CallState, ToolCall, ToolKind};
use serde_json::Value;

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

/// Which worktree call `tool` with `input` is, if it is one.
fn which(tool: &str, input: &Value) -> Option<Which> {
    let name = tool.rsplit("__").next().unwrap_or(tool);
    match name {
        "ensemblr_merge_worktree" => Some(Which::Merge),
        "ensemblr_discard_worktree" => Some(Which::Discard),
        "ensemblr_start_conversation" => text(input, &["worktreeName"]).map(|_| Which::Cut),
        _ => None,
    }
}

/// The first of `names` `value` has as non-empty text.
fn text<'a>(value: &'a Value, names: &[&str]) -> Option<&'a str> {
    names
        .iter()
        .find_map(|name| value.get(name).and_then(Value::as_str))
        .filter(|text| !text.is_empty())
}

/// `call` of `tool` with `input`, worded as a worktree card when it is
/// one; `state` is where it stands and `output` its result's text.
pub(super) fn refine(
    call: ToolCall,
    tool: &str,
    input: &Value,
    state: &CallState,
    output: Option<&str>,
) -> ToolCall {
    let Some(which) = which(tool, input) else {
        return call;
    };
    let result: Value = output
        .and_then(|output| serde_json::from_str(output).ok())
        .unwrap_or(Value::Null);
    let name = text(&result, &["worktree", "name", "worktreeName"])
        .or_else(|| text(input, &["worktreeName", "worktreeId", "worktree"]))
        .unwrap_or("worktree");
    let root = text(&result, &["rootBranch", "root_branch"]);
    let running = matches!(state, CallState::Running);
    let verb = match (which, state) {
        (Which::Merge, CallState::Failed { reason }) => refusal(name, &result, reason.as_deref()),
        (Which::Cut, _) => words::cut(running, name, root),
        (Which::Merge, _) if running => words::merging(name, root),
        (Which::Merge, _) => words::merged(name, root, files(&result)),
        (Which::Discard, _) if running => words::discarding(name),
        (Which::Discard, _) => words::discarded(name, text(&result, &["snapshotRef", "snapshot"])),
    };
    ToolCall {
        kind: ToolKind::Worktree,
        verb: verb.into(),
        target: None,
        target_full: None,
        ..call
    }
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
    let why = match text(refusal, &["code"]) {
        Some("conflicts") => "it conflicts with the root",
        Some("child_dirty") => "it has uncommitted changes",
        Some("root_dirty") => "the root has uncommitted changes",
        Some("child_busy") => "a Session in it still works",
        Some("nothing_to_merge") => "there is nothing to merge",
        Some("git_too_old") => "this git is too old",
        Some("not_live") => "it is no longer live",
        _ => reason.unwrap_or("it failed"),
    };
    words::refused(name, why, &files)
}

#[cfg(test)]
mod tests;
