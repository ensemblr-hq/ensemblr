//! Delegation's roles, `app.models.roleAssignments`, as plain data: which
//! models each advisory role has, and the array with one role given to a
//! model or taken from it. The array holds one `{ modelId, roles, runtime }`
//! per model, with every role that model has.

use ensemblr_core::HarnessId;
use serde_json::{Map, Value, json};

/// An advisory role, in the order Settings lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Frames a decision and what is uncertain about it.
    Sage,
    /// Proposes the smallest safe change to an uncertain implementation.
    Coder,
    /// Carries a settled implementation through to working code.
    Builder,
    /// Follows a fully specified brief.
    Grunt,
    /// Reads only, and returns a plan.
    Explorer,
}

impl Role {
    /// Every role, in Settings' order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Sage,
        Self::Coder,
        Self::Builder,
        Self::Grunt,
        Self::Explorer,
    ];

    /// The word `config.json` writes.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Sage => "sage",
            Self::Coder => "coder",
            Self::Builder => "builder",
            Self::Grunt => "grunt",
            Self::Explorer => "explorer",
        }
    }
}

/// The runtime `config.json` names `harness` by; the fake Harness has none.
pub(crate) const fn runtime(harness: HarnessId) -> Option<&'static str> {
    match harness {
        HarnessId::ClaudeCode => Some("claude"),
        HarnessId::Codex => Some("codex"),
        HarnessId::Pi => Some("pi"),
        HarnessId::Muse => Some("muse"),
        HarnessId::Fake => None,
    }
}

/// The Harness a runtime word names.
pub(crate) fn harness(runtime: &str) -> Option<HarnessId> {
    match runtime {
        "claude" => Some(HarnessId::ClaudeCode),
        "codex" => Some(HarnessId::Codex),
        "pi" => Some(HarnessId::Pi),
        "muse" => Some(HarnessId::Muse),
        _ => None,
    }
}

/// One model a role has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Assigned {
    /// Its runtime word.
    pub(crate) runtime: String,
    /// Its id.
    pub(crate) model: String,
}

/// An entry's model id and runtime, when it has both.
fn key(entry: &Value) -> Option<(&str, &str)> {
    Some((
        entry.get("modelId")?.as_str()?,
        entry.get("runtime")?.as_str()?,
    ))
}

/// An entry's roles.
fn roles_of(entry: &Value) -> Vec<&str> {
    entry
        .get("roles")
        .and_then(Value::as_array)
        .map(|roles| roles.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The entries of `value`, empty when it isn't an array.
fn entries(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The models `role` has in `value`, in the array's order.
pub(crate) fn assigned(value: &Value, role: Role) -> Vec<Assigned> {
    entries(value)
        .iter()
        .filter(|entry| roles_of(entry).contains(&role.word()))
        .filter_map(key)
        .map(|(model, runtime)| Assigned {
            runtime: runtime.to_owned(),
            model: model.to_owned(),
        })
        .collect()
}

/// `entry` with its roles replaced by `roles`, its other keys kept.
fn with_roles(entry: &Value, roles: &[&str]) -> Value {
    let mut object: Map<String, Value> = entry.as_object().cloned().unwrap_or_default();
    object.insert("roles".to_owned(), json!(roles));
    Value::Object(object)
}

/// `value` with `role` given to `model` on `runtime`: added to its entry's
/// roles, or a new entry for a model that has none yet.
pub(crate) fn with_role(value: &Value, runtime: &str, model: &str, role: Role) -> Value {
    let word = role.word();
    let found = entries(value)
        .iter()
        .any(|entry| key(entry) == Some((model, runtime)));
    let mut next: Vec<Value> = entries(value)
        .iter()
        .map(|entry| {
            let mut roles = roles_of(entry);
            if key(entry) == Some((model, runtime)) && !roles.contains(&word) {
                roles.push(word);
                with_roles(entry, &roles)
            } else {
                entry.clone()
            }
        })
        .collect();
    if !found {
        next.push(json!({ "modelId": model, "roles": [word], "runtime": runtime }));
    }
    Value::Array(next)
}

/// `value` with `role` taken from `model` on `runtime`; an entry left with
/// no role goes. Every other entry and role stays.
pub(crate) fn without_role(value: &Value, runtime: &str, model: &str, role: Role) -> Value {
    let word = role.word();
    Value::Array(
        entries(value)
            .iter()
            .filter_map(|entry| {
                if key(entry) != Some((model, runtime)) {
                    return Some(entry.clone());
                }
                let kept: Vec<&str> = roles_of(entry)
                    .into_iter()
                    .filter(|kept| *kept != word)
                    .collect();
                (!kept.is_empty()).then(|| with_roles(entry, &kept))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use serde_json::{Value, json};

    use super::{Assigned, Role, assigned, harness, runtime, with_role, without_role};

    fn two() -> Value {
        json!([
            { "modelId": "opus", "roles": ["sage", "coder"], "runtime": "claude" },
            { "modelId": "gpt-5", "roles": ["builder"], "runtime": "codex" },
        ])
    }

    #[test]
    fn a_role_lists_the_models_that_have_it_in_order() {
        let value = with_role(&two(), "codex", "gpt-5", Role::Sage);
        assert_eq!(
            assigned(&value, Role::Sage),
            [
                Assigned {
                    runtime: "claude".to_owned(),
                    model: "opus".to_owned()
                },
                Assigned {
                    runtime: "codex".to_owned(),
                    model: "gpt-5".to_owned()
                },
            ]
        );
        assert_eq!(assigned(&value, Role::Explorer), Vec::new());
        assert_eq!(assigned(&Value::Null, Role::Sage), Vec::new());
    }

    #[test]
    fn giving_a_role_keeps_the_models_other_roles() {
        assert_eq!(
            with_role(&two(), "claude", "opus", Role::Grunt),
            json!([
                { "modelId": "opus", "roles": ["sage", "coder", "grunt"], "runtime": "claude" },
                { "modelId": "gpt-5", "roles": ["builder"], "runtime": "codex" },
            ])
        );
    }

    #[test]
    fn giving_a_role_a_model_has_changes_nothing() {
        assert_eq!(with_role(&two(), "claude", "opus", Role::Sage), two());
    }

    #[test]
    fn a_model_with_no_entry_gets_one() {
        assert_eq!(
            with_role(&json!([]), "pi", "openai/gpt-5", Role::Explorer),
            json!([{ "modelId": "openai/gpt-5", "roles": ["explorer"], "runtime": "pi" }])
        );
    }

    #[test]
    fn the_same_model_on_another_runtime_is_another_entry() {
        let value = with_role(&two(), "pi", "opus", Role::Sage);
        assert_eq!(
            value.as_array().map(Vec::len),
            Some(3),
            "a Pi opus is not Claude Code's: {value}"
        );
    }

    #[test]
    fn taking_a_role_keeps_the_others_and_every_other_entry() {
        assert_eq!(
            without_role(&two(), "claude", "opus", Role::Sage),
            json!([
                { "modelId": "opus", "roles": ["coder"], "runtime": "claude" },
                { "modelId": "gpt-5", "roles": ["builder"], "runtime": "codex" },
            ])
        );
    }

    #[test]
    fn an_entry_left_with_no_role_goes() {
        assert_eq!(
            without_role(&two(), "codex", "gpt-5", Role::Builder),
            json!([{ "modelId": "opus", "roles": ["sage", "coder"], "runtime": "claude" }])
        );
    }

    #[test]
    fn each_harness_but_the_fake_has_a_runtime_word_and_back() {
        for id in HarnessId::ALL
            .into_iter()
            .filter(|id| *id != HarnessId::Fake)
        {
            assert_eq!(runtime(id).and_then(harness), Some(id));
        }
        assert_eq!(runtime(HarnessId::Fake), None);
        assert_eq!(harness("fake"), None);
    }

    #[test]
    fn the_roles_words_are_the_ones_config_json_takes() {
        assert_eq!(
            Role::ALL.map(Role::word),
            ["sage", "coder", "builder", "grunt", "explorer"]
        );
    }
}
