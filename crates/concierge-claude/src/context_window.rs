//! How full a session's context window is, read from what `claude` reports
//! (ADR 0042).
//!
//! Claude Code 2.1.292 says it in three places:
//!
//! - Every assistant message carries the API's `usage` for the request that
//!   wrote it. Its input, cache read and cache creation tokens add up to
//!   everything the model read: the whole conversation so far.
//! - Every `result` carries `modelUsage`, keyed by model id, and each entry
//!   has the `contextWindow` Claude Code itself works with for that model.
//! - A compaction ends with a `compact_boundary` system message whose
//!   `compact_metadata` has `post_tokens`, the size of what's left. No
//!   assistant message follows a manual `/compact` until the next turn.
//!
//! Before the first `result`, [`context_window`] stands in for
//! `contextWindow` with the sizes Claude Code 2.1.292 knows.

use serde_json::{Map, Value};

use crate::event::{AssistantMessage, SystemMessage, TurnResult};

/// The window of a model Claude Code doesn't run with a million tokens.
const STANDARD_WINDOW: u64 = 200_000;

/// The window of the models that have a million tokens.
const LONG_WINDOW: u64 = 1_000_000;

/// The model ids, or their beginnings, that Claude Code 2.1.292 gives a
/// million tokens without the `[1m]` suffix (`native_1m` in its model
/// table).
const LONG_WINDOW_MODELS: &[&str] = &[
    "claude-opus-4-7",
    "claude-opus-4-8",
    "claude-opus-5",
    "claude-sonnet-5",
    "claude-fable-",
    "claude-mythos-",
];

/// The `subtype` of the system message that ends a compaction.
const COMPACT_BOUNDARY: &str = "compact_boundary";

/// How large `model`'s context window is, as far as its name tells: a
/// million tokens for the models Claude Code gives a million and for any
/// id with the `[1m]` suffix, 200,000 for the rest. The `contextWindow`
/// of a turn's result says it for certain; see
/// [`TurnResult::context_window`].
#[must_use]
pub fn context_window(model: &str) -> u64 {
    let model = model.trim().to_ascii_lowercase();
    let long = model.ends_with("[1m]")
        || LONG_WINDOW_MODELS
            .iter()
            .any(|prefix| model.starts_with(prefix));
    if long { LONG_WINDOW } else { STANDARD_WINDOW }
}

/// What a compaction left of the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compaction {
    /// How many tokens the conversation took before it.
    pub before: Option<u64>,
    /// How many it takes now, or `None` when Claude Code didn't say.
    pub after: Option<u64>,
}

impl AssistantMessage {
    /// How many tokens of the context window the conversation took when
    /// the model wrote this message: the input, cache read and cache
    /// creation tokens of its `usage`. `None` for a message without usage,
    /// such as the ones Claude Code writes itself, which report none.
    #[must_use]
    pub fn context_window_used(&self) -> Option<u64> {
        let usage = self.message.extra.get("usage")?.as_object()?;
        let used = [
            "input_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ]
        .iter()
        .filter_map(|field| usage.get(*field).and_then(Value::as_u64))
        .fold(0_u64, u64::saturating_add);
        (used > 0).then_some(used)
    }
}

impl TurnResult {
    /// The context window Claude Code works with for `model`, from the
    /// result's `modelUsage`.
    ///
    /// A turn can use more than one model: a subagent or Claude Code's own
    /// background calls may run on another. The entry for `model`, the
    /// model of the Task's own assistant messages, is the one that counts,
    /// matched by its id or its `canonicalModel`. When no entry matches
    /// and there's only one, that one is it if it's of `model`'s family
    /// (Opus, Sonnet, Haiku…): a lone entry of another family is a
    /// background call's, whose window isn't the Task's. Otherwise, or
    /// when the result has no `modelUsage`, it's `None`.
    #[must_use]
    pub fn context_window(&self, model: &str) -> Option<u64> {
        let usage = self.extra.get("modelUsage")?.as_object()?;
        let entry = usage
            .get(model)
            .or_else(|| canonical_entry(usage, model))
            .or_else(|| only_entry(usage, model))?;
        entry
            .get("contextWindow")
            .and_then(Value::as_u64)
            .filter(|window| *window > 0)
    }
}

/// The entry whose `canonicalModel` `model` starts with, so that
/// `claude-haiku-4-5-20251001` finds `claude-haiku-4-5`.
fn canonical_entry<'a>(usage: &'a Map<String, Value>, model: &str) -> Option<&'a Value> {
    usage.values().find(|entry| {
        entry
            .get("canonicalModel")
            .and_then(Value::as_str)
            .is_some_and(|canonical| !canonical.is_empty() && model.starts_with(canonical))
    })
}

/// The only entry, when there is one and it's of `model`'s family by its
/// id or its `canonicalModel`.
fn only_entry<'a>(usage: &'a Map<String, Value>, model: &str) -> Option<&'a Value> {
    let wanted = family(model)?;
    let mut entries = usage.iter();
    let (id, only) = entries.next()?;
    if entries.next().is_some() {
        return None;
    }
    let canonical = only.get("canonicalModel").and_then(Value::as_str);
    let same = [Some(id.as_str()), canonical]
        .into_iter()
        .flatten()
        .any(|other| family(other).as_deref() == Some(wanted.as_str()));
    same.then_some(only)
}

/// The family a model id or alias names, the word after `claude-`:
/// `opus` for `claude-opus-5-5`, `us.anthropic.claude-opus-5-5` and the
/// alias `opus[1m]`. `None` for an empty name.
fn family(model: &str) -> Option<String> {
    let model = model.trim().to_ascii_lowercase();
    let name = model
        .rsplit_once("claude-")
        .map_or(model.as_str(), |(_, name)| name);
    let family = name
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .filter(|family| !family.is_empty())?;
    Some(family.to_owned())
}

impl SystemMessage {
    /// Whether this message ends a compaction, manual or automatic.
    #[must_use]
    pub fn is_compact_boundary(&self) -> bool {
        self.subtype == COMPACT_BOUNDARY
    }

    /// What the compaction this message ends left, or `None` when it
    /// doesn't end one.
    #[must_use]
    pub fn compaction(&self) -> Option<Compaction> {
        if !self.is_compact_boundary() {
            return None;
        }
        let metadata = self
            .extra
            .get("compact_metadata")
            .and_then(Value::as_object);
        let tokens = |field: &str| {
            metadata
                .and_then(|metadata| metadata.get(field))
                .and_then(Value::as_u64)
        };
        Some(Compaction {
            before: tokens("pre_tokens"),
            after: tokens("post_tokens"),
        })
    }
}

#[cfg(test)]
mod tests;
