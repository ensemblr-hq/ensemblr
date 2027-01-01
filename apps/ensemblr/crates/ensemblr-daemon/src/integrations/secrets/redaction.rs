//! The redaction set (plan §2.8): every value put into a process's
//! environment this run, Infisical's and the Secret rows', by Workspace and
//! name, in memory only, plus phase 12's live control tokens. It feeds the
//! streaming [`Redactor`] every terminal and run script starts with, the
//! compute queue's logs, `redactText` and the diagnostics bundle. A value
//! under four bytes is skipped: too common a run to replace (Ensemblr 0.2's
//! floor). Best effort: a value split by an escape sequence, or transformed
//! (base64, JSON escapes), gets through.

use std::sync::Mutex;

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::Redactor;
use ensemblr_secrets::Secret;

use crate::shared::Shared;
use crate::state::lock;

/// The shortest value replaced.
pub(crate) const SHORTEST: usize = 4;

/// The values remembered, oldest first.
#[derive(Debug, Default)]
pub(crate) struct Set {
    held: Mutex<Vec<Held>>,
}

#[derive(Debug)]
struct Held {
    workspace: WorkspaceId,
    name: String,
    value: Secret,
}

impl Set {
    /// Remembers `values`, put into a process of `workspace`.
    pub(crate) fn remember(&self, workspace: WorkspaceId, values: &[(String, Secret)]) {
        let mut held = lock(&self.held);
        for (name, value) in values {
            if value.len() < SHORTEST {
                continue;
            }
            let known = held
                .iter()
                .any(|known| known.workspace == workspace && known.value == *value);
            if !known {
                held.push(Held {
                    workspace,
                    name: name.clone(),
                    value: value.clone(),
                });
            }
        }
    }

    /// The values of `workspace`, or every one for `None`, by name.
    fn values(&self, workspace: Option<WorkspaceId>) -> Vec<(String, Vec<u8>)> {
        lock(&self.held)
            .iter()
            .filter(|held| workspace.is_none_or(|workspace| held.workspace == workspace))
            .map(|held| (held.name.clone(), held.value.as_bytes().to_vec()))
            .collect()
    }
}

/// What `workspace`'s output loses (every Workspace's for `None`): its
/// secrets and its live tokens, each by name, longest first.
pub(crate) fn pairs(shared: &Shared, workspace: Option<WorkspaceId>) -> Vec<(String, Vec<u8>)> {
    let mut pairs = shared.live_tokens(workspace);
    pairs.extend(shared.integrations.secrets.values(workspace));
    pairs.retain(|(_, value)| value.len() >= SHORTEST);
    pairs.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    pairs.dedup_by(|a, b| a.1 == b.1);
    pairs
}

/// The streaming redactor a process of `workspace` starts with.
pub(crate) fn redactor(shared: &Shared, workspace: WorkspaceId) -> Redactor {
    Redactor::with(pairs(shared, Some(workspace)))
}

/// The streaming redactor an automation run starts with: every value its
/// environment got from `layers`, and each `(name, value)` of `tokens`,
/// such as the run's live control token, each by name, longest first. A
/// value under [`SHORTEST`] bytes is skipped, as everywhere else.
pub(crate) fn project_redactor(
    shared: &Shared,
    layers: &super::Layers,
    tokens: &[(String, Vec<u8>)],
) -> Redactor {
    let mut pairs = shared.live_tokens(None);
    pairs.extend(tokens.iter().cloned());
    pairs.extend(
        layers
            .infisical
            .iter()
            .chain(&layers.rows)
            .map(|(name, value)| (name.clone(), value.as_bytes().to_vec())),
    );
    pairs.retain(|(_, value)| value.len() >= SHORTEST);
    pairs.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    pairs.dedup_by(|a, b| a.1 == b.1);
    Redactor::with(pairs)
}

/// `text` with every value of `workspace` (every Workspace's for `None`)
/// replaced by `[redacted:NAME]`, and whether anything was.
pub(crate) fn redact_text(
    shared: &Shared,
    workspace: Option<WorkspaceId>,
    text: &str,
) -> (String, bool) {
    redact_with(&Redactor::with(pairs(shared, workspace)), text)
}

/// `text`, the end of an output whose start was cut, with every value of a
/// fresh `redactor` replaced as [`redact_with`] does, the end of one that the
/// cut went through included.
pub(crate) fn redact_tail(redactor: &Redactor, text: &str) -> String {
    let Some((length, name)) = redactor.cut_value(text.as_bytes(), SHORTEST) else {
        return redact_with(redactor, text).0;
    };
    let (rest, _) = redact_with(redactor, text.get(length..).unwrap_or_default());
    format!("[redacted:{name}]{rest}")
}

/// `text` with every value of a fresh `redactor` replaced by
/// `[redacted:NAME]`, and whether anything was: for many texts against one
/// set, built once (a clone shares its automaton).
pub(crate) fn redact_with(redactor: &Redactor, text: &str) -> (String, bool) {
    let mut redactor = redactor.clone();
    if redactor.is_empty() {
        return (text.to_owned(), false);
    }
    let mut out = Vec::with_capacity(text.len());
    redactor.finish(text.as_bytes(), &mut out);
    let redacted = String::from_utf8_lossy(&out).into_owned();
    let changed = redacted != text;
    (redacted, changed)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::WorkspaceId;
    use ensemblr_secrets::Secret;

    use super::Set;

    #[test]
    fn the_set_keeps_a_workspaces_values_once_and_skips_short_ones() {
        let set = Set::default();
        let one = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        let two = WorkspaceId::from_uuid(uuid::Uuid::from_u128(2));
        let values = [
            ("API_KEY".to_owned(), Secret::from("sk-live-1".to_owned())),
            ("PIN".to_owned(), Secret::from("123".to_owned())),
        ];
        set.remember(one, &values);
        set.remember(one, &values);
        set.remember(two, &values[..1]);

        assert_eq!(
            set.values(Some(one)),
            [("API_KEY".to_owned(), b"sk-live-1".to_vec())]
        );
        assert_eq!(set.values(None).len(), 2);
    }
}
