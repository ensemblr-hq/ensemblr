//! Config transfer described by the reviewed cutover plan.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use ensemblr_core::config::resolve::{self, Source};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::config::{self, Loaded};
use ensemblr_core::cutover::{
    ConfigDigest, CutoverConfig, CutoverConfigImport, CutoverConfigSkip, CutoverConfigSkipReason,
};
use ensemblr_protocol::{CutoverApplyProblem, CutoverFailure, Failure};
use serde_json::{Map, Value};

use crate::{config::Config, files};

use super::evidence;

/// A config change prepared from the exact reviewed source and destination.
#[derive(Default)]
pub(super) struct Transfer {
    pub(super) keys: CutoverConfig,
    tracked: bool,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

impl Transfer {
    /// Plans missing, schema-valid keys from `source` for `config`'s destination.
    pub(super) fn plan(config: &Config, source: &[u8]) -> Result<Self, Failure> {
        if evidence::shared_config(config) {
            return Ok(Self {
                keys: CutoverConfig {
                    shared: true,
                    ..CutoverConfig::default()
                },
                ..Self::default()
            });
        }
        if source.is_empty() {
            return Ok(Self::default());
        }
        let before = read(&config.places.config_file()).map_err(config_error)?;
        let (after, keys) = prepare(source, before.as_deref())?;
        Ok(Self {
            keys,
            tracked: true,
            before,
            after,
        })
    }

    /// Verifies that `path` still matches the reviewed destination, including absence.
    pub(super) fn verify(&self, path: &Path) -> Result<(), Failure> {
        if self.tracked {
            check_revision(path, self.before.as_deref()).map_err(config_error)?;
        }
        Ok(())
    }

    /// Installs the prepared config at `path` only if the reviewed bytes remain.
    pub(super) fn install(self, path: &Path) -> Result<(), Failure> {
        let Some(after) = self.after else {
            return self.verify(path);
        };
        files::write_atomic_if(path, &after, || {
            check_revision(path, self.before.as_deref())?;
            Ok(true)
        })
        .map(|_| ())
        .map_err(config_error)
    }
}

/// Compares the current bytes at `path` with the reviewed revision, or returns an I/O error.
fn check_revision(path: &Path, before: Option<&[u8]>) -> io::Result<()> {
    if read(path)?.as_deref() == before {
        Ok(())
    } else {
        Err(io::Error::other("cutover destination config changed"))
    }
}

/// Prepares the destination bytes and review report for the two config snapshots.
fn prepare(
    source: &[u8],
    before: Option<&[u8]>,
) -> Result<(Option<Vec<u8>>, CutoverConfig), Failure> {
    let source = load(source)?;
    let destination = load(before.unwrap_or(b"{}"))?;
    let mut next = destination.raw.clone();
    let source_keys = source.raw.as_object().ok_or_else(invalid_config)?;
    let next_keys = next.as_object_mut().ok_or_else(invalid_config)?;
    if next_keys
        .get("schemaVersion")
        .is_some_and(|version| *version != 1)
    {
        return Err(invalid_config());
    }

    let mut report = CutoverConfig {
        destination_digest: before.map(ConfigDigest::of),
        ..CutoverConfig::default()
    };
    let source_diagnostics = source_diagnostics(&source)?;
    let resolved = resolve::resolve(&destination);
    let protected: BTreeSet<_> = resolved
        .iter()
        .filter(|setting| setting.locked || setting.source != Source::BuiltIn)
        .map(|setting| format!("$.{}", setting.id.key()))
        .collect();
    Merge {
        protected: &protected,
        block_repository_layers: repository_choices(&destination.raw, &resolved),
        locks: destination.raw.pointer("/managed/locked"),
        invalid: &source_diagnostics,
        report: &mut report,
    }
    .merge(source_keys, next_keys, "", "$", true);
    let after = candidate(&destination, &next, &report)?;
    Ok((after, report))
}

/// Whether a higher-priority repository import could replace an explicit Rust choice.
fn repository_choices(raw: &Value, resolved: &[resolve::Resolved]) -> bool {
    raw.get("repositoryDefaults").is_some()
        || raw.get("repositoryRules").is_some()
        || resolved.iter().any(|setting| {
            matches!(
                setting.id,
                SettingId::Environment
                    | SettingId::PermissionMode
                    | SettingId::BranchPrefixSource
                    | SettingId::BranchPrefixCustom
                    | SettingId::DeleteLocalBranchOnArchive
                    | SettingId::ArchiveAfterMerge
                    | SettingId::UpdateBaseAfterMerge
                    | SettingId::SetUpstreamOnPush
            ) && (setting.locked
                || setting.source != Source::BuiltIn
                || setting
                    .id
                    .segments()
                    .try_fold(raw, |value, key| value.get(key))
                    .is_some())
        })
}

/// Reads source diagnostics even when the source's version marker cannot be imported.
fn source_diagnostics(source: &Loaded) -> Result<BTreeSet<String>, Failure> {
    let mut invalid: BTreeSet<_> = source
        .diagnostics
        .iter()
        .map(|note| note.path.clone())
        .collect();
    if invalid.contains("$.schemaVersion") {
        let mut raw = source.raw.clone();
        if let Some(object) = raw.as_object_mut() {
            object.remove("schemaVersion");
        }
        let bytes = serde_json::to_vec(&raw).map_err(config_error)?;
        invalid.extend(load(&bytes)?.diagnostics.into_iter().map(|note| note.path));
    }
    Ok(invalid)
}

/// Merges source entries using an index of the schema diagnostics and protected Settings.
struct Merge<'a> {
    protected: &'a BTreeSet<String>,
    block_repository_layers: bool,
    locks: Option<&'a Value>,
    invalid: &'a BTreeSet<String>,
    report: &'a mut CutoverConfig,
}

impl Merge<'_> {
    /// Merges absent entries and reports whole values at the first inserted pointer.
    /// `show` is false when a parent insertion will report the resulting object.
    fn merge(
        &mut self,
        source: &Map<String, Value>,
        destination: &mut Map<String, Value>,
        parent: &str,
        diagnostic_path: &str,
        show: bool,
    ) {
        for (name, value) in source {
            let pointer = pointer_child(parent, name);
            let key = ensemblr_core::diagnostic_child_path(diagnostic_path, name);
            if key == "$.managed" {
                self.skip_managed(value, pointer);
                continue;
            }
            if self.block_repository_layers
                && matches!(key.as_str(), "$.repositoryDefaults" | "$.repositoryRules")
            {
                self.report_repository_layer(name, value, destination.get(name), pointer, &key);
                continue;
            }
            if let Some(existing) = destination.get_mut(name) {
                match (existing.as_object_mut(), value.as_object()) {
                    (Some(existing), Some(children))
                        if !children.is_empty()
                            && !self.invalid_value(name, value, &key, diagnostic_path) =>
                    {
                        self.merge(children, existing, &pointer, &key, show);
                    }
                    _ => self.report.kept.push(pointer),
                }
                continue;
            }
            if let Some(added) = self.add(name, value, &pointer, &key, diagnostic_path) {
                if show {
                    self.report.imported.push(CutoverConfigImport {
                        pointer,
                        value: redact(
                            &added,
                            environment(name),
                            parent.split('/').any(environment),
                        ),
                    });
                }
                destination.insert(name.clone(), added);
            }
        }
    }

    /// Compares the filtered source layer to the destination without importing it.
    fn report_repository_layer(
        &mut self,
        name: &str,
        value: &Value,
        existing: Option<&Value>,
        pointer: String,
        key: &str,
    ) {
        let mut filtered = CutoverConfig::default();
        let would_import = Merge {
            protected: &BTreeSet::new(),
            block_repository_layers: false,
            locks: None,
            invalid: self.invalid,
            report: &mut filtered,
        }
        .add(name, value, &pointer, key, "$");
        if would_import
            .as_ref()
            .is_some_and(|value| Some(value) == existing)
        {
            self.report.kept.push(pointer);
            self.report.skipped.extend(filtered.skipped);
        } else {
            self.skip(pointer, CutoverConfigSkipReason::Conflict);
        }
    }

    /// Filters a missing value at `pointer` and returns any subtree that can be inserted.
    fn add(
        &mut self,
        name: &str,
        value: &Value,
        pointer: &str,
        key: &str,
        parent: &str,
    ) -> Option<Value> {
        if key == "$.repositoryRules"
            && let Some(rules) = value.as_array()
        {
            return self.rules(rules, pointer, key);
        }
        if self.invalid_value(name, value, key, parent) {
            self.skip(pointer.to_owned(), CutoverConfigSkipReason::Invalid);
        } else if self.protected.contains(parent)
            || self.protected.contains(key)
            || (key == "$.ui.theme" && self.protected.contains("$.app.appearance.theme"))
        {
            self.skip(pointer.to_owned(), CutoverConfigSkipReason::Conflict);
        } else if let Some(children) = value.as_object().filter(|children| !children.is_empty()) {
            let mut added = Map::new();
            self.merge(children, &mut added, pointer, key, false);
            return (!added.is_empty()).then_some(Value::Object(added));
        } else if self.locks.is_some_and(|locks| locked_at(locks, pointer)) {
            self.skip(pointer.to_owned(), CutoverConfigSkipReason::Conflict);
        } else {
            return Some(value.clone());
        }
        None
    }

    /// Filters each rule at its original index and returns the exact array to write.
    fn rules(&mut self, rules: &[Value], pointer: &str, key: &str) -> Option<Value> {
        let mut filtered = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            let path = format!("{key}[{index}]");
            let pointer = format!("{pointer}/{index}");
            let Some(fields) = rule.as_object() else {
                self.skip(pointer, CutoverConfigSkipReason::Invalid);
                continue;
            };
            let match_path = format!("{path}.match");
            if self.invalid.contains(&match_path)
                || ['.', '['].into_iter().any(|separator| {
                    let prefix = format!("{match_path}{separator}");
                    self.invalid
                        .range(prefix.clone()..)
                        .next()
                        .is_some_and(|note| note.starts_with(&prefix))
                })
            {
                self.skip(
                    pointer_child(&pointer, "match"),
                    CutoverConfigSkipReason::Invalid,
                );
                continue;
            }
            let mut added = Map::new();
            self.merge(fields, &mut added, &pointer, &path, false);
            filtered.push(Value::Object(added));
        }
        (rules.is_empty() || !filtered.is_empty()).then_some(Value::Array(filtered))
    }

    /// Checks `value` against indexed diagnostics, handling each environment entry separately.
    fn invalid_value(&self, name: &str, value: &Value, key: &str, parent: &str) -> bool {
        if environment_path(parent) {
            let entry = Value::Object(Map::from_iter([(name.to_owned(), value.clone())]));
            return config::patch::validate(SettingId::Environment, &entry).is_err();
        }
        if value.is_object() && environment_path(key) {
            return false;
        }
        !valid_compatibility_value(key, value)
            || self.invalid.contains(key)
            || (value.is_array()
                && self
                    .invalid
                    .range(format!("{key}[")..)
                    .next()
                    .is_some_and(|path| {
                        path.strip_prefix(key)
                            .is_some_and(|tail| tail.starts_with('['))
                    }))
    }

    /// Records every managed leaf under `pointer`, including an empty managed container.
    fn skip_managed(&mut self, value: &Value, pointer: String) {
        if let Some(children) = value.as_object().filter(|children| !children.is_empty()) {
            for (key, child) in children {
                self.skip_managed(child, pointer_child(&pointer, key));
            }
        } else {
            self.skip(pointer, CutoverConfigSkipReason::Managed);
        }
    }

    /// Records why the value at `pointer` stays behind.
    fn skip(&mut self, pointer: String, reason: CutoverConfigSkipReason) {
        self.report
            .skipped
            .push(CutoverConfigSkip { pointer, reason });
    }
}

/// Whether the destination lock tree protects the app field at `pointer`.
fn locked_at(locks: &Value, pointer: &str) -> bool {
    let Some(mut relative) = pointer
        .strip_prefix("/app")
        .filter(|path| path.starts_with('/'))
    else {
        return false;
    };
    loop {
        if locks.pointer(relative) == Some(&Value::Bool(true)) {
            return true;
        }
        let Some((parent, _)) = relative.rsplit_once('/') else {
            return false;
        };
        relative = parent;
    }
}

/// Appends an escaped JSON Pointer segment to `parent`.
fn pointer_child(parent: &str, name: &str) -> String {
    format!("{parent}/{}", name.replace('~', "~0").replace('/', "~1"))
}

/// Whether a property named `name` holds environment values.
fn environment(name: &str) -> bool {
    matches!(name, "environment" | "environmentVariables")
}

/// Whether a traversed merge path names a schema environment map.
fn environment_path(path: &str) -> bool {
    matches!(
        path,
        "$.environment" | "$.repositoryDefaults.environmentVariables"
    ) || (path.starts_with("$.repositoryRules[")
        && path.ends_with("].settings.environmentVariables"))
}

/// Copies `value` for review, masking environment variables at any depth.
fn redact(value: &Value, is_environment: bool, secret: bool) -> Value {
    if secret {
        return Value::String("[redacted]".to_owned());
    }
    match value {
        Value::Object(children) => Value::Object(
            children
                .iter()
                .map(|(name, child)| {
                    (
                        name.clone(),
                        redact(child, environment(name), is_environment),
                    )
                })
                .collect(),
        ),
        Value::Array(children) => Value::Array(
            children
                .iter()
                .map(|child| redact(child, false, is_environment))
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// Validates the schema values the Settings reader deliberately passes through.
fn valid_compatibility_value(path: &str, value: &Value) -> bool {
    match path {
        "$.$schema" => value.is_string(),
        "$.ui" => value.is_object(),
        "$.ui.theme" => config::patch::validate(SettingId::Theme, value).is_ok(),
        other => !other.starts_with("$.ui.") && !other.starts_with("$.ui["),
    }
}

/// Encodes `next` and verifies the merged config preserves explicit and locked settings.
fn candidate(
    destination: &Loaded,
    next: &Value,
    keys: &CutoverConfig,
) -> Result<Option<Vec<u8>>, Failure> {
    if keys.imported.is_empty() {
        return Ok(None);
    }
    let before = resolve::resolve(destination);
    let after = resolve::resolve_raw(next);
    if before.iter().zip(after).any(|(before, after)| {
        (before.locked || before.source != Source::BuiltIn) && *before != after
    }) {
        return Err(invalid_config());
    }
    let mut bytes = serde_json::to_vec_pretty(next).map_err(config_error)?;
    if bytes.len() as u64 >= files::SMALL_FILE_MAX {
        bytes = serde_json::to_vec(next).map_err(config_error)?;
    }
    if bytes.len() as u64 >= files::SMALL_FILE_MAX {
        return Err(config_error(io::Error::other(
            "the merged config exceeds the destination read limit",
        )));
    }
    bytes.push(b'\n');
    Ok(Some(bytes))
}

/// Parses `bytes` using the same configuration validator as Settings.
fn load(bytes: &[u8]) -> Result<Loaded, Failure> {
    config::parse(std::str::from_utf8(bytes).map_err(config_error)?).map_err(config_error)
}

/// Reads the optional bounded Rust config at `path`.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match files::read_small(path, files::SMALL_FILE_MAX) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(None) => Err(io::Error::other("destination config is not a file")),
        other => other,
    }
}

/// Logs `error` and returns the cutover config failure.
fn config_error(error: impl std::fmt::Display) -> Failure {
    tracing::warn!(%error, "couldn't transfer cutover config");
    invalid_config()
}

/// Returns the typed failure for a config which cannot be transferred.
fn invalid_config() -> Failure {
    Failure::Cutover(CutoverFailure::Apply {
        detail: CutoverApplyProblem::Config,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{CutoverConfig, Transfer, invalid_config, prepare};

    /// Refuses a prepared config that the next review could not reopen.
    #[test]
    fn a_merged_config_must_fit_the_destination_read_limit() {
        let text = "a".repeat(usize::try_from(crate::files::SMALL_FILE_MAX * 3 / 4).unwrap());
        let source = serde_json::to_vec(&json!({
            "repositoryDefaults": {"scripts": {"setup": text}}
        }))
        .unwrap();
        let destination = serde_json::to_vec(&json!({
            "app": {"models": {"titleInstructions": text}}
        }))
        .unwrap();
        assert!(source.len() as u64 <= crate::files::SMALL_FILE_MAX);
        assert!(destination.len() as u64 <= crate::files::SMALL_FILE_MAX);
        assert_eq!(prepare(&source, Some(&destination)), Err(invalid_config()));
    }

    /// Only tracked absence refuses a config that appeared after review.
    #[test]
    fn tracked_missing_config_is_distinct_from_untracked_config() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("config.json");
        let tracked = Transfer {
            tracked: true,
            ..Transfer::default()
        };
        assert!(tracked.verify(&path).is_ok());
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(tracked.verify(&path), Err(invalid_config()));
        assert_eq!(tracked.install(&path), Err(invalid_config()));
        assert!(Transfer::default().install(&path).is_ok());
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
    }

    /// A post-verification revision change aborts the rename and preserves the newer config.
    #[test]
    fn install_rechecks_revision_after_verify() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("config.json");
        let before = b"{}";
        std::fs::write(&path, before).unwrap();
        let transfer = Transfer {
            tracked: true,
            before: Some(before.to_vec()),
            after: Some(br#"{"schemaVersion":1}"#.to_vec()),
            ..Transfer::default()
        };
        assert!(transfer.verify(&path).is_ok());
        let edited = br#"{"environment":{"FOO":"new"}}"#;
        std::fs::write(&path, edited).unwrap();
        assert_eq!(transfer.install(&path), Err(invalid_config()));
        assert_eq!(std::fs::read(&path).unwrap(), edited);
    }

    /// Reviews two fixture configs and returns the written JSON and pointer-ordered report.
    fn transfer(source: &Value, destination: &Value) -> (Value, CutoverConfig) {
        let (after, mut report) = prepare(
            &serde_json::to_vec(source).unwrap(),
            Some(&serde_json::to_vec(destination).unwrap()),
        )
        .unwrap();
        report
            .imported
            .sort_unstable_by(|a, b| a.pointer.cmp(&b.pointer));
        report.skipped.sort_unstable();
        (serde_json::from_slice(&after.unwrap()).unwrap(), report)
    }

    /// Managed values, locks and the canonical theme cannot override existing Settings.
    #[test]
    fn protects_legacy_theme_and_locked_settings() {
        let (after, report) = transfer(
            &json!({
                "managed": {"locked": {"general": true}, "values": {"general": {"language": 7}}},
                "app": {
                    "general": {"language": "fr"},
                    "appearance": {"theme": "light"},
                    "agentControl": {"maxDepth": 1}
                },
                "repositoryDefaults": {"branchPrefix": "legacy/"}
            }),
            &json!({
                "ui": {"theme": "dark"},
                "managed": {"locked": {"general": true, "agentControl": true}}
            }),
        );
        assert!(after.pointer("/app").is_none());
        assert_eq!(after["ui"]["theme"], "dark");
        assert_eq!(
            after["managed"],
            json!({"locked": {"general": true, "agentControl": true}})
        );
        assert_eq!(
            serde_json::to_value(report.skipped).unwrap(),
            json!([
                {"pointer": "/app/agentControl/maxDepth", "reason": "conflict"},
                {"pointer": "/app/appearance/theme", "reason": "conflict"},
                {"pointer": "/app/general/language", "reason": "conflict"},
                {"pointer": "/managed/locked/general", "reason": "managed"},
                {"pointer": "/managed/values/general/language", "reason": "managed"}
            ])
        );
        assert_eq!(after["repositoryDefaults"]["branchPrefix"], "legacy/");
    }

    /// Both valid and invalid legacy managed values leave the destination language alone.
    #[test]
    fn managed_language_is_skipped_without_losing_unrelated_imports() {
        for value in [json!("fr"), json!(7)] {
            let (after, report) = transfer(
                &json!({
                    "app": {"general": {"language": "en"}, "appearance": {"theme": "dark"}},
                    "managed": {
                        "locked": {"general": {"language": true}},
                        "values": {"general": {"language": value}}
                    }
                }),
                &json!({"app": {"general": {"language": "de"}}}),
            );
            assert_eq!(
                after,
                json!({"app": {"general": {"language": "de"}, "appearance": {"theme": "dark"}}})
            );
            assert_eq!(report.kept, ["/app/general/language"]);
            assert_eq!(
                serde_json::to_value(report.skipped).unwrap(),
                json!([
                    {"pointer": "/managed/locked/general/language", "reason": "managed"},
                    {"pointer": "/managed/values/general/language", "reason": "managed"}
                ])
            );
        }
    }

    /// An invalid value leaves unrelated imports intact, including valid environment siblings.
    #[test]
    fn invalid_entries_do_not_discard_unrelated_imports() {
        let (after, report) = transfer(
            &json!({
                "app": {"appearance": {"theme": "dark", "terminalFontSize": 999}},
                "environment": {"AAA": false, "BBB": 1, "GOOD": "real"}
            }),
            &json!({}),
        );
        assert_eq!(after["app"], json!({"appearance": {"theme": "dark"}}));
        assert_eq!(after["environment"], json!({"GOOD": "real"}));
        assert_eq!(
            serde_json::to_value(report.skipped).unwrap(),
            json!([
                {"pointer": "/app/appearance/terminalFontSize", "reason": "invalid"},
                {"pointer": "/environment/AAA", "reason": "invalid"},
                {"pointer": "/environment/BBB", "reason": "invalid"}
            ])
        );
    }

    /// Repository layers cannot replace explicit permissions, executables or environment.
    #[test]
    fn repository_layers_preserve_explicit_choices() {
        let source = json!({
            "app": {"general": {"language": "fr"}},
            "repositoryDefaults": {"security": {"permissionMode": "workspace-trusted"}},
            "repositoryRules": [{
                "match": {},
                "settings": {
                    "security": {"permissionMode": "workspace-trusted"},
                    "codexExecutablePath": "/legacy/codex",
                    "environmentVariables": {"PATH": "/legacy/bin"}
                }
            }]
        });
        for destination in [
            json!({"security": {"permissionMode": "read-only"}}),
            json!({"repositoryDefaults": {"codexExecutablePath": "/rust/codex"}}),
            json!({"repositoryDefaults": {"environmentVariables": {"PATH": "/rust/bin"}}}),
            json!({"environment": {"PATH": "/rust/bin"}}),
            json!({"repositoryRules": []}),
        ] {
            let (after, report) = transfer(&source, &destination);
            assert_eq!(
                after.get("repositoryDefaults"),
                destination.get("repositoryDefaults")
            );
            assert_eq!(
                after.get("repositoryRules"),
                destination.get("repositoryRules")
            );
            assert_eq!(after.get("security"), destination.get("security"));
            assert_eq!(after["app"]["general"]["language"], "fr");
            assert_eq!(
                serde_json::to_value(report.skipped).unwrap(),
                json!([
                    {"pointer": "/repositoryDefaults", "reason": "conflict"},
                    {"pointer": "/repositoryRules", "reason": "conflict"}
                ])
            );
        }
        let (after, report) = transfer(&source, &json!({}));
        assert_eq!(after, source);
        assert_eq!(report.skipped.as_slice(), &[]);
    }

    /// Invalid fields are removed while valid rules, including matchless rules, keep their order.
    #[test]
    fn filters_each_repository_rule_in_place() {
        let (after, report) = transfer(
            &json!({"repositoryRules": [
                {"match": {"path": "one"}, "settings": {
                    "foo": 1,
                    "branchPrefix": "one/",
                    "environmentVariables": {"BAD": 5}
                }},
                {"match": {"path": ""}, "match-mode": 1, "settings": {"branchPrefix": "unsafe/"}},
                {"settings": {"branchPrefix": "missing-match/"}},
                {"settings": {"security": {"permissionMode": "read-only"}}},
                {"match": {"path": "two"}, "settings": {"security": {"permissionMode": "read-only"}}}
            ]}),
            &json!({}),
        );
        let rules = json!([
            {"match": {"path": "one"}, "settings": {"branchPrefix": "one/"}},
            {"settings": {"branchPrefix": "missing-match/"}},
            {"settings": {"security": {"permissionMode": "read-only"}}},
            {"match": {"path": "two"}, "settings": {"security": {"permissionMode": "read-only"}}}
        ]);
        assert_eq!(after["repositoryRules"], rules);
        assert_eq!(report.imported[0].value, rules);
        assert_eq!(
            serde_json::to_value(report.skipped).unwrap(),
            json!([
                {"pointer": "/repositoryRules/0/settings/environmentVariables/BAD", "reason": "invalid"},
                {"pointer": "/repositoryRules/0/settings/foo", "reason": "invalid"},
                {"pointer": "/repositoryRules/1/match", "reason": "invalid"}
            ])
        );
    }

    /// Whole values retain array order and non-secret fields, including rule matches.
    #[test]
    fn previews_whole_objects_and_redacts_environment_in_rules() {
        let rules = json!([{
            "match": {"path": "/work"},
            "settings": {
                "branchPrefix": "legacy/",
                "claudeExecutablePath": "/fixture/claude",
                "scripts": {"setup": "fixture setup"},
                "security": {"permissionMode": "approval-required"},
                "environmentVariables": {"KEY": "real"}
            }
        }]);
        let (after, report) = transfer(
            &json!({
                "repositoryRules": rules,
                "repositoryDefaults": {"environmentVariables": {"FOO": "real"}, "branchPrefix": "new/"},
                "environment": {"KEY": "real"}
            }),
            &json!({}),
        );
        assert_eq!(after["repositoryRules"], rules);
        assert_eq!(
            serde_json::to_value(report.imported).unwrap(),
            json!([
                {"pointer": "/environment", "value": {"KEY": "[redacted]"}},
                {"pointer": "/repositoryDefaults", "value": {
                    "environmentVariables": {"FOO": "[redacted]"}, "branchPrefix": "new/"
                }},
                {"pointer": "/repositoryRules", "value": [{
                    "match": {"path": "/work"},
                    "settings": {
                        "branchPrefix": "legacy/",
                        "claudeExecutablePath": "/fixture/claude",
                        "scripts": {"setup": "fixture setup"},
                        "security": {"permissionMode": "approval-required"},
                        "environmentVariables": {"KEY": "[redacted]"}
                    }
                }]}
            ])
        );
    }
}
