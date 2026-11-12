//! The window Claude Code compacts a conversation at, which the context
//! meter reads against (ADR 0176).
//!
//! Claude Code 2.1.319 compacts at the model's window, or at the user's
//! cap when that is smaller. The cap comes from, first to last:
//!
//! - `CLAUDE_CODE_AUTO_COMPACT_WINDOW` in its environment, the settings'
//!   `env` included;
//! - `modelSettings.<model>.autoCompactWindow`, keyed by the canonical model
//!   name, which also matches its dated, `[1m]`, Bedrock and Vertex
//!   spellings;
//! - the top-level `autoCompactWindow`.
//!
//! `"auto"` leaves the window to Claude Code. A turn's `result` names only
//! the model's window, so [`CompactWindow::apply`] caps it there and states
//! the capped window on each answer. The cap is read from the answer to
//! `get_settings` when the session starts; a settings change shows from the
//! next start.

use std::collections::HashMap;

use ensemblr_harness::{Event, context_window};
use serde_json::Value;

/// The variable that caps the window over every setting.
pub(crate) const VARIABLE: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";

/// The smallest cap Claude Code takes.
const LEAST: u64 = 100_000;

/// The largest cap Claude Code takes.
const MOST: u64 = 1_000_000;

/// One `autoCompactWindow` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    /// `"auto"`: the window Claude Code picks for the model.
    Auto,
    /// A cap in tokens.
    Tokens(u64),
}

/// The caps a session's settings set, and the windows its results named.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CompactWindow {
    /// The variable's cap, over every setting.
    variable: Option<u64>,
    /// `modelSettings`' caps, by canonical model name.
    by_model: HashMap<String, Setting>,
    /// The top-level setting.
    default: Option<Setting>,
    /// The window each model's last result named, before the cap: it
    /// beats the guess from the name.
    named: HashMap<String, u64>,
}

impl CompactWindow {
    /// The caps in `answer`, Claude Code's answer to `get_settings`, with
    /// `inherited` the variable's value in the environment the process
    /// started with, which its settings' `env` overrides.
    pub(crate) fn from_settings(answer: &Value, inherited: Option<&str>) -> Self {
        let effective = |pointer: &str| answer.pointer(&format!("/effective{pointer}"));
        let variable = effective(&format!("/env/{VARIABLE}"))
            .and_then(Value::as_str)
            .or(inherited)
            .and_then(variable_tokens);
        let by_model = effective("/modelSettings")
            .and_then(Value::as_object)
            .map(|models| {
                models
                    .iter()
                    .filter_map(|(name, model)| {
                        Some((canonical(name), setting(model.get("autoCompactWindow")?)?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            variable,
            by_model,
            default: effective("/autoCompactWindow").and_then(setting),
            named: HashMap::new(),
        }
    }

    /// Whether any setting caps any model.
    fn caps(&self) -> bool {
        self.variable.is_some()
            || self.default.is_some_and(|setting| setting != Setting::Auto)
            || self
                .by_model
                .values()
                .any(|setting| *setting != Setting::Auto)
    }

    /// The cap on `model`'s window, if the settings set one.
    fn cap(&self, model: &str) -> Option<u64> {
        if self.variable.is_some() {
            return self.variable;
        }
        let setting = self
            .by_model
            .get(&canonical(model))
            .copied()
            .or(self.default)?;
        match setting {
            Setting::Tokens(tokens) => Some(tokens),
            Setting::Auto => None,
        }
    }

    /// Caps the window `event` names at what the settings cap it to: a
    /// result's `modelUsage` entries, and an answer, which then states the
    /// window its model's last result named, or the guess from its name.
    pub(crate) fn apply(&mut self, event: &mut Event) {
        if !self.caps() {
            return;
        }
        match event {
            Event::Assistant(answer) => {
                let model = &answer.message.model;
                if let Some(cap) = self.cap(model) {
                    let window = self
                        .named
                        .get(model)
                        .copied()
                        .unwrap_or_else(|| context_window(model));
                    answer.set_context_window(window.min(cap));
                }
            }
            Event::Result(result) => {
                let Some(usage) = result
                    .extra
                    .get_mut("modelUsage")
                    .and_then(Value::as_object_mut)
                else {
                    return;
                };
                for (model, entry) in usage.iter_mut() {
                    let Some(entry) = entry.as_object_mut() else {
                        continue;
                    };
                    let Some(window) = entry
                        .get("contextWindow")
                        .and_then(Value::as_u64)
                        .filter(|window| *window > 0)
                    else {
                        continue;
                    };
                    self.named.insert(model.clone(), window);
                    if let Some(cap) = self.cap(model).filter(|cap| *cap < window) {
                        entry.insert("contextWindow".to_owned(), Value::from(cap));
                    }
                }
            }
            _ => {}
        }
    }
}

/// An `autoCompactWindow` value: `"auto"`, or tokens in Claude Code's
/// bounds. Anything else Claude Code refuses, so it counts as unset.
fn setting(value: &Value) -> Option<Setting> {
    if value.as_str() == Some("auto") {
        return Some(Setting::Auto);
    }
    value
        .as_u64()
        .filter(|tokens| (LEAST..=MOST).contains(tokens))
        .map(Setting::Tokens)
}

/// The variable's value in tokens: digits, optionally with `k` or `m`,
/// held to Claude Code's bounds. `None` for anything else.
fn variable_tokens(value: &str) -> Option<u64> {
    let value = value.trim().to_ascii_lowercase();
    let (digits, unit) = if let Some(digits) = value.strip_suffix('k') {
        (digits, 1_000)
    } else if let Some(digits) = value.strip_suffix('m') {
        (digits, 1_000_000)
    } else {
        (value.as_str(), 1)
    };
    let tokens = digits.parse::<u64>().ok()?.checked_mul(unit)?;
    Some(tokens.clamp(LEAST, MOST))
}

/// `model` as `modelSettings` keys it: lowercase, without a `[1m]` suffix,
/// a Bedrock prefix and version, a Vertex `@` date or a dated id's date.
fn canonical(model: &str) -> String {
    let lower = model.trim().to_ascii_lowercase();
    let name = lower.strip_suffix("[1m]").unwrap_or(&lower);
    let name = name
        .rsplit_once("anthropic.")
        .map_or(name, |(_, rest)| rest);
    let name = name.split(['@', ':']).next().unwrap_or(name);
    let name = without_number(name, "-v", None);
    without_number(name, "-", Some(8)).to_owned()
}

/// `name` without its last `marker` and the number after it, of `digits`
/// digits when that is given; `name` itself when it doesn't end so.
fn without_number<'a>(name: &'a str, marker: &str, digits: Option<usize>) -> &'a str {
    match name.rsplit_once(marker) {
        Some((head, number))
            if !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && digits.is_none_or(|digits| number.len() == digits) =>
        {
            head
        }
        _ => name,
    }
}

#[cfg(test)]
mod tests;
