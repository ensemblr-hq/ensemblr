//! Reading `[automations.<name>]`: each block is a command or an issue
//! pickup, and one with a problem it can't recover from is dropped.

use std::collections::BTreeMap;

use toml_edit::Item;

use super::{Entries, Reader};
use crate::automation::AutomationName;
use crate::automation::declaration::{self, Action, Automation};
use crate::automation::interval::Span;
use crate::automation::pickup::PickupLimit;
use crate::diagnostics::{DiagnosticCode, ValueKind, child};

/// The keys only a command block takes.
const COMMAND_KEYS: [&str; 2] = ["command", "timeout"];

/// The keys only a pickup block takes.
const PICKUP_KEYS: [&str; 4] = ["issues", "prompt", "max_active", "batch"];

impl Reader {
    /// `[automations]`: a table of `[automations.<name>]` blocks; a block
    /// with a bad name or a problem it can't recover from is dropped.
    pub(super) fn automations(
        &mut self,
        path: &str,
        item: &Item,
    ) -> BTreeMap<AutomationName, Automation> {
        let mut automations = BTreeMap::new();
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let block_path = child(path, key);
            let Ok(name) = AutomationName::new(key) else {
                self.notes.warn(&block_path, DiagnosticCode::InvalidValue);
                continue;
            };
            if let Some(automation) = self.automation(&block_path, item) {
                automations.insert(name, automation);
            }
        }
        automations
    }

    /// One `[automations.<name>]`: dropped without a valid `every` and one
    /// whole action, or with keys of both kinds.
    fn automation(&mut self, path: &str, item: &Item) -> Option<Automation> {
        let entries = self.table(path, item)?;
        let has = |keys: &[&str]| entries.iter().any(|(name, _)| keys.contains(name));
        let (command, pickup) = (has(&COMMAND_KEYS), has(&PICKUP_KEYS));
        if command && pickup {
            self.notes.error(path, DiagnosticCode::InvalidValue);
            return None;
        }
        let mut every = None;
        for (key, item) in &entries {
            let key_path = child(path, key);
            match *key {
                "every" => every = self.every(&key_path, item),
                key if COMMAND_KEYS.contains(&key) || PICKUP_KEYS.contains(&key) => {}
                _ => self.notes.unknown(&key_path),
            }
        }
        let action = if pickup {
            self.pickup_action(path, &entries)
        } else {
            self.command_action(path, &entries)
        };
        self.require(path, &entries, "every");
        Some(Automation {
            every: every?,
            action: action?,
        })
    }

    /// The command of the block's `entries`: dropped without a valid
    /// `command`; a bad `timeout` falls back on its default.
    fn command_action(&mut self, path: &str, entries: &Entries<'_>) -> Option<Action> {
        let mut command = None;
        let mut timeout = Span::DEFAULT_TIMEOUT;
        for (key, item) in entries {
            let key_path = child(path, key);
            match *key {
                "command" => command = self.command(&key_path, item),
                "timeout" => timeout = self.timeout(&key_path, item),
                _ => {}
            }
        }
        self.require(path, entries, "command");
        Some(Action::Command {
            command: command?,
            timeout,
        })
    }

    /// The pickup of the block's `entries`: dropped without both `issues` and
    /// `prompt`, or with a `max_active` outside its range, since someone who
    /// writes 0 wants no agents rather than the default, or with a `batch` that
    /// is no boolean, since a Session for each issue may not be what was meant.
    fn pickup_action(&mut self, path: &str, entries: &Entries<'_>) -> Option<Action> {
        let (mut issues, mut prompt) = (None, None);
        let mut max_active = Some(PickupLimit::DEFAULT);
        let mut batch = Some(false);
        for (key, item) in entries {
            let key_path = child(path, key);
            match *key {
                "issues" => issues = self.text(&key_path, item, declaration::ready_marker),
                "prompt" => prompt = self.text(&key_path, item, declaration::prompt),
                "max_active" => max_active = self.max_active(&key_path, item),
                "batch" => batch = self.batch(&key_path, item),
                _ => {}
            }
        }
        self.require(path, entries, "issues");
        self.require(path, entries, "prompt");
        Some(Action::Pickup {
            issues: issues?,
            prompt: prompt?,
            max_active: max_active?,
            batch: batch?,
        })
    }

    /// An error when the block at `path` lacks `key`.
    fn require(&mut self, path: &str, entries: &Entries<'_>, key: &str) {
        if !entries.iter().any(|(name, _)| *name == key) {
            self.notes.error(
                path,
                DiagnosticCode::MissingRequired {
                    key: key.to_owned(),
                },
            );
        }
    }

    /// A string `rule` accepts, as `rule` gives it back.
    fn text(
        &mut self,
        path: &str,
        item: &Item,
        rule: fn(&str) -> Result<String, DiagnosticCode>,
    ) -> Option<String> {
        let Some(text) = item.as_str() else {
            self.notes.error(
                path,
                DiagnosticCode::WrongType {
                    expected: ValueKind::String,
                },
            );
            return None;
        };
        rule(text).map_err(|code| self.notes.error(path, code)).ok()
    }

    /// `max_active`: a whole number from 1 to 10.
    fn max_active(&mut self, path: &str, item: &Item) -> Option<PickupLimit> {
        let Some(number) = item.as_integer() else {
            self.notes.error(
                path,
                DiagnosticCode::WrongType {
                    expected: ValueKind::Number,
                },
            );
            return None;
        };
        let limit = u8::try_from(number).ok().and_then(PickupLimit::new);
        if limit.is_none() {
            self.notes.error(
                path,
                DiagnosticCode::OutOfRange {
                    min: PickupLimit::MIN.into(),
                    max: PickupLimit::MAX.into(),
                },
            );
        }
        limit
    }

    /// `batch`: a boolean.
    fn batch(&mut self, path: &str, item: &Item) -> Option<bool> {
        let batch = item.as_bool();
        if batch.is_none() {
            self.notes.error(
                path,
                DiagnosticCode::WrongType {
                    expected: ValueKind::Boolean,
                },
            );
        }
        batch
    }

    /// An automation's `command`: a string with something in it.
    fn command(&mut self, path: &str, item: &Item) -> Option<String> {
        let command = self.required(path, item)?;
        if command.trim().is_empty() {
            self.notes.error(path, DiagnosticCode::EmptyValue);
            return None;
        }
        Some(command)
    }

    /// An automation's `every`: a string in the span grammar, at least 1m.
    fn every(&mut self, path: &str, item: &Item) -> Option<Span> {
        let text = self.notes.string(path, item)?;
        let span = Span::parse_every(&text).ok();
        if span.is_none() {
            self.notes.error(path, DiagnosticCode::InvalidValue);
        }
        span
    }

    /// An automation's `timeout`; the default when it isn't a span.
    fn timeout(&mut self, path: &str, item: &Item) -> Span {
        let Some(text) = self.notes.string(path, item) else {
            return Span::DEFAULT_TIMEOUT;
        };
        Span::parse(&text).unwrap_or_else(|_| {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
            Span::DEFAULT_TIMEOUT
        })
    }
}
