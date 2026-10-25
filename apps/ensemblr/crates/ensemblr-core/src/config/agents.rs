//! The keys of `config.json` agent Sessions read (phase 6): the follow-up
//! behaviour, the model and thinking level new Sessions open on, the
//! environment they get, the Permission mode's layers, and each Harness's
//! executable.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ensemblr_base::ThinkingLevel;
use serde_json::Value;

use super::{Reader, RepoLayer, UserConfig};
use crate::diagnostics::{DiagnosticCode, child};
use crate::followup::FollowUp;
use crate::permission::PermissionMode;

/// `app.general` keys this crate doesn't model.
const GENERAL_PASS_THROUGH: [&str; 9] = [
    "sendShortcut",
    "language",
    "desktopNotifications",
    "notificationSound",
    "autoConvertLongText",
    "alwaysShowContextUsage",
    "caffeinateWhileRunning",
    "automaticUpdates",
    "toolCallCollapse",
];
/// `app.models` keys this crate doesn't model.
const MODELS_PASS_THROUGH: [&str; 4] = [
    "hiddenModels",
    "allowCrossRuntimeDelegation",
    "delegationInitiative",
    "roleAssignments",
];
/// The `repositorySettings` keys this module reads.
pub(super) const LAYER_KEYS: [&str; 5] = [
    "security",
    "environmentVariables",
    "claudeExecutablePath",
    "codexExecutablePath",
    "piExecutablePath",
];

impl Reader {
    /// `app.general`, of which only `followUpBehavior` is modelled.
    pub(super) fn general(&mut self, path: &str, value: &Value, config: &mut UserConfig) {
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "followUpBehavior" => {
                    config.follow_up = self.follow_up(&path, value).unwrap_or_default();
                }
                key if GENERAL_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
    }

    fn follow_up(&mut self, path: &str, value: &Value) -> Option<FollowUp> {
        let word = self.notes.string(path, value)?;
        let follow_up = FollowUp::from_word(&word);
        if follow_up.is_none() {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
        }
        follow_up
    }

    /// `app.models`: the model and thinking level new Sessions open on. A
    /// level Ensemblr doesn't offer, such as Pi's `off` or Codex's `ultra`
    /// (phase 6 Q5), reads as none: the schema allows any id.
    pub(super) fn models(&mut self, path: &str, value: &Value, config: &mut UserConfig) {
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "defaultModel" => {
                    config.default_model = self
                        .nullable_string(&path, value)
                        .filter(|model| !model.is_empty());
                }
                "defaultThinkingLevel" => {
                    config.default_thinking = self
                        .nullable_string(&path, value)
                        .and_then(|word| ThinkingLevel::from_word(&word));
                }
                // The Review action's Session (phase 10).
                "reviewModel" => {
                    config.review_model = self
                        .nullable_string(&path, value)
                        .filter(|model| !model.is_empty());
                }
                "reviewThinkingLevel" => {
                    config.review_thinking = self
                        .nullable_string(&path, value)
                        .and_then(|word| ThinkingLevel::from_word(&word));
                }
                key if MODELS_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
    }

    /// `security`, at the root or in a `repositorySettings`: its
    /// `permissionMode`.
    pub(super) fn security(&mut self, path: &str, value: &Value) -> Option<PermissionMode> {
        let mut mode = None;
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "permissionMode" => mode = self.permission_mode(&path, value),
                _ => self.notes.unknown(&path),
            }
        }
        mode
    }

    fn permission_mode(&mut self, path: &str, value: &Value) -> Option<PermissionMode> {
        let word = self.notes.string(path, value)?;
        let mode = PermissionMode::ALL
            .into_iter()
            .find(|mode| serde_json::to_value(mode).is_ok_and(|named| named == word.as_str()));
        if mode.is_none() {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
        }
        mode
    }

    /// An environment map: names as a shell takes them, string values. One
    /// bad entry and the whole map falls back, with a diagnostic at it.
    pub(super) fn environment(
        &mut self,
        path: &str,
        value: &Value,
    ) -> Option<BTreeMap<String, String>> {
        let object = self.object(path, value)?;
        let mut environment = BTreeMap::new();
        for (name, value) in object {
            let path = child(path, name);
            if !is_variable_name(name) {
                self.notes.warn(&path, DiagnosticCode::InvalidValue);
                return None;
            }
            environment.insert(name.clone(), self.notes.string(&path, value)?);
        }
        Some(environment)
    }

    /// One of [`LAYER_KEYS`] in a `repositorySettings`.
    pub(super) fn agent_layer(
        &mut self,
        path: &str,
        key: &str,
        value: &Value,
        layer: &mut RepoLayer,
    ) {
        match key {
            "security" => layer.permission_mode = self.security(path, value),
            "environmentVariables" => layer.environment_variables = self.environment(path, value),
            "claudeExecutablePath" => layer.claude_executable_path = self.executable(path, value),
            "codexExecutablePath" => layer.codex_executable_path = self.executable(path, value),
            _ => layer.pi_executable_path = self.executable(path, value),
        }
    }

    /// A Harness's executable: a path, never empty.
    fn executable(&mut self, path: &str, value: &Value) -> Option<PathBuf> {
        let text = self.notes.string(path, value)?;
        if text.trim().is_empty() {
            self.notes.warn(path, DiagnosticCode::EmptyValue);
            return None;
        }
        Some(PathBuf::from(text))
    }
}

/// Whether `name` is a variable name a shell takes:
/// `[A-Za-z_][A-Za-z0-9_]*`.
fn is_variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use ensemblr_base::ThinkingLevel;

    use super::is_variable_name;
    use crate::config::{RepoLayer, parse};
    use crate::followup::FollowUp;
    use crate::permission::PermissionMode;
    use crate::{Diagnostic, DiagnosticCode, Severity};

    fn warning(path: &str, code: DiagnosticCode) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            path: path.to_owned(),
            code,
        }
    }

    #[test]
    fn the_agent_keys_are_read() {
        let loaded = parse(
            r#"{
                "app": {
                    "general": { "followUpBehavior": "queue", "language": "en" },
                    "models": { "defaultModel": "opus", "defaultThinkingLevel": "high", "hiddenModels": [] }
                },
                "environment": { "FOO": "bar", "_X1": "" },
                "security": { "permissionMode": "read-only" },
                "repositoryDefaults": {
                    "security": { "permissionMode": "approval-required" },
                    "environmentVariables": { "RUST_LOG": "debug" },
                    "claudeExecutablePath": "/opt/claude",
                    "codexExecutablePath": "codex",
                    "piExecutablePath": "/usr/bin/pi"
                }
            }"#,
        )
        .unwrap();

        assert_eq!(loaded.diagnostics, []);
        let config = loaded.config;
        assert_eq!(config.follow_up, FollowUp::Queue);
        assert_eq!(config.default_model.as_deref(), Some("opus"));
        assert_eq!(config.default_thinking, Some(ThinkingLevel::High));
        assert_eq!(
            config.environment,
            BTreeMap::from([
                ("FOO".to_owned(), "bar".to_owned()),
                ("_X1".to_owned(), String::new())
            ])
        );
        assert_eq!(config.permission_mode, Some(PermissionMode::ReadOnly));
        assert_eq!(
            config.repository_defaults,
            RepoLayer {
                permission_mode: Some(PermissionMode::ApprovalRequired),
                environment_variables: Some(BTreeMap::from([(
                    "RUST_LOG".to_owned(),
                    "debug".to_owned()
                )])),
                claude_executable_path: Some(PathBuf::from("/opt/claude")),
                codex_executable_path: Some(PathBuf::from("codex")),
                pi_executable_path: Some(PathBuf::from("/usr/bin/pi")),
                ..RepoLayer::default()
            }
        );
    }

    #[test]
    fn a_bad_agent_key_falls_back_alone() {
        let loaded = parse(
            r#"{
                "app": {
                    "general": { "followUpBehavior": "interrupt" },
                    "models": { "defaultModel": null, "defaultThinkingLevel": "ultra" }
                },
                "environment": { "OK": "1", "BAD-NAME": "2" },
                "security": { "permissionMode": "yolo" },
                "repositoryDefaults": {
                    "security": 3,
                    "environmentVariables": { "N": 4 },
                    "claudeExecutablePath": " "
                }
            }"#,
        )
        .unwrap();

        let config = &loaded.config;
        assert_eq!(config.follow_up, FollowUp::Steer);
        assert_eq!(
            (&config.default_model, config.default_thinking),
            (&None, None)
        );
        assert!(config.environment.is_empty());
        assert_eq!(config.permission_mode, None);
        assert_eq!(config.repository_defaults, RepoLayer::default());
        let mut diagnostics = loaded.diagnostics.clone();
        diagnostics.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            diagnostics,
            [
                warning(
                    "$.app.general.followUpBehavior",
                    DiagnosticCode::InvalidValue
                ),
                warning("$.environment.BAD-NAME", DiagnosticCode::InvalidValue),
                warning(
                    "$.repositoryDefaults.claudeExecutablePath",
                    DiagnosticCode::EmptyValue
                ),
                warning(
                    "$.repositoryDefaults.environmentVariables.N",
                    DiagnosticCode::WrongType {
                        expected: crate::ValueKind::String
                    }
                ),
                warning(
                    "$.repositoryDefaults.security",
                    DiagnosticCode::WrongType {
                        expected: crate::ValueKind::Table
                    }
                ),
                warning("$.security.permissionMode", DiagnosticCode::InvalidValue),
            ]
        );
    }

    #[test]
    fn a_variable_name_is_a_shells() {
        for good in ["A", "_", "a_1", "PATH"] {
            assert!(is_variable_name(good), "{good}");
        }
        for bad in ["", "1A", "A-B", "A B", "É"] {
            assert!(!is_variable_name(bad), "{bad}");
        }
    }
}
