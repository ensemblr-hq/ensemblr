//! The Repository panes' rows from a `RepoSettingsView`: each key's value
//! in effect, the user's own value and whether a layer above hides it,
//! what clearing it falls back to, and every layer that sets it (phase 15,
//! Builder A). Plain data: no GPUI, no I/O.

use std::collections::BTreeMap;

use ensemblr_client::WorkspaceSummary;
use ensemblr_client::settings::{LayerValue, RepoKey, RepoKeyView, RepoSettingsView};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::layers::{BUILT_IN_FILES_TO_COPY, DEFAULT_REMOTE, Provenance};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::settings::{RunIcon, RunScript, Scripts};
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use serde_json::Value;

/// One key as its row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyRow {
    /// Which.
    pub(crate) key: RepoKey,
    /// The value in effect and its layer; `None` when nothing applies.
    pub(crate) effective: Option<LayerValue>,
    /// The user's own value for the Project, when one is kept.
    pub(crate) personal: Option<Value>,
    /// The user's value is kept, but a layer above it wins.
    pub(crate) shadowed: bool,
    /// What applies without the user's value: the next layer, else the
    /// built-in value.
    pub(crate) fallback: Option<LayerValue>,
    /// Every layer that sets it, highest first.
    pub(crate) layers: Vec<LayerValue>,
}

impl KeyRow {
    /// A row for `key` with nothing set.
    const fn empty(key: RepoKey) -> Self {
        Self {
            key,
            effective: None,
            personal: None,
            shadowed: false,
            fallback: None,
            layers: Vec::new(),
        }
    }

    /// The fallback's value as a boolean, for a switch.
    pub(crate) fn fallback_flag(&self) -> Option<bool> {
        self.fallback
            .as_ref()
            .and_then(|layer| layer.value.as_bool())
    }

    /// The user's own value as text, for a field.
    pub(crate) fn personal_text(&self) -> String {
        match &self.personal {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            _ => String::new(),
        }
    }
}

/// `key`'s row in `view`.
pub(crate) fn row(view: &RepoSettingsView, key: RepoKey) -> KeyRow {
    let Some(shown) = view.keys.iter().find(|shown| shown.key == key) else {
        return KeyRow::empty(key);
    };
    row_of(shown)
}

fn row_of(shown: &RepoKeyView) -> KeyRow {
    let personal = shown
        .layers
        .iter()
        .find(|layer| layer.provenance == Provenance::Personal)
        .map(|layer| layer.value.clone());
    let shadowed = personal.is_some()
        && shown
            .effective
            .as_ref()
            .is_some_and(|effective| effective.provenance != Provenance::Personal);
    let fallback = shown
        .layers
        .iter()
        .find(|layer| layer.provenance != Provenance::Personal)
        .cloned()
        .or_else(|| {
            shown
                .effective
                .clone()
                .filter(|effective| effective.provenance == Provenance::BuiltIn)
        })
        .or_else(|| {
            built_in(shown.key).map(|value| LayerValue {
                provenance: Provenance::BuiltIn,
                value,
            })
        });
    KeyRow {
        key: shown.key,
        effective: shown.effective.clone(),
        personal,
        shadowed,
        fallback,
        layers: shown.layers.clone(),
    }
}

/// The built-in value of `key`, when it has one: what the daemon applies
/// when no layer sets it.
pub(crate) fn built_in(key: RepoKey) -> Option<Value> {
    let flag = |id: SettingId| id.spec().map(|spec| (spec.default)());
    match key {
        RepoKey::Forge => Some(Value::from("auto")),
        RepoKey::RemoteOrigin => Some(Value::from(DEFAULT_REMOTE)),
        RepoKey::FilesToCopy => Some(Value::from(BUILT_IN_FILES_TO_COPY.to_vec())),
        RepoKey::DeleteLocalBranchOnArchive => flag(SettingId::DeleteLocalBranchOnArchive),
        RepoKey::ArchiveAfterMerge => flag(SettingId::ArchiveAfterMerge),
        RepoKey::UpdateBaseAfterMerge => flag(SettingId::UpdateBaseAfterMerge),
        RepoKey::SetUpstreamOnPush => flag(SettingId::SetUpstreamOnPush),
        RepoKey::AutoRunAfterSetup => flag(SettingId::AutoRunAfterSetup),
        RepoKey::ShowUpstreamIssues => Some(Value::Bool(false)),
        RepoKey::RunMode => Some(Value::from("concurrent")),
        RepoKey::PermissionMode => serde_json::to_value(PermissionMode::default()).ok(),
        RepoKey::BranchFrom
        | RepoKey::BranchPrefix
        | RepoKey::SetupScript
        | RepoKey::ArchiveScript
        | RepoKey::EnvironmentVariables
        | RepoKey::Prompt(_) => None,
    }
}

/// The Permission mode a JSON value names.
pub(crate) fn permission_mode(value: &Value) -> Option<PermissionMode> {
    serde_json::from_value(value.clone()).ok()
}

/// Patterns typed into a field, separated by commas or new lines; none is
/// `None`, which clears the user's own value.
pub(crate) fn patterns(text: &str) -> Option<Vec<String>> {
    let patterns: Vec<String> = text
        .split([',', '\n'])
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .map(str::to_owned)
        .collect();
    (!patterns.is_empty()).then_some(patterns)
}

/// A field's text as a value: blank clears it.
pub(crate) fn text_value(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// One variable in effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variable {
    /// Its name.
    pub(crate) name: String,
    /// Its value.
    pub(crate) value: String,
    /// The layer it comes from.
    pub(crate) source: Provenance,
    /// The user's own value for it is kept, but `source` wins.
    pub(crate) shadowed: bool,
}

/// Every variable in effect, by name: each from the highest layer that
/// sets it.
pub(crate) fn variables(view: &RepoSettingsView) -> Vec<Variable> {
    let row = row(view, RepoKey::EnvironmentVariables);
    let mut found: BTreeMap<String, Variable> = BTreeMap::new();
    for layer in &row.layers {
        let Some(names) = layer.value.as_object() else {
            continue;
        };
        for (name, value) in names {
            let value = value.as_str().unwrap_or_default().to_owned();
            match found.get_mut(name) {
                Some(winner) => {
                    winner.shadowed |= layer.provenance == Provenance::Personal;
                }
                None => {
                    found.insert(
                        name.clone(),
                        Variable {
                            name: name.clone(),
                            value,
                            source: layer.provenance,
                            shadowed: false,
                        },
                    );
                }
            }
        }
    }
    found.into_values().collect()
}

/// The user's own variables as the field shows them: `NAME=value`, one a
/// line, by name (sorted here: `serde_json` keeps the wire's order when
/// GPUI's build turns on `preserve_order`).
pub(crate) fn variables_text(view: &RepoSettingsView) -> String {
    let personal = row(view, RepoKey::EnvironmentVariables).personal;
    let names: BTreeMap<&String, &str> = personal
        .as_ref()
        .and_then(Value::as_object)
        .map(|names| {
            names
                .iter()
                .map(|(name, value)| (name, value.as_str().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    names
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The variables typed into the field: `None` for none, which clears
/// them, or the first line (from 1) that isn't `NAME=value`.
pub(crate) fn parse_variables(text: &str) -> Result<Option<BTreeMap<String, String>>, usize> {
    let mut variables = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            return Err(index + 1);
        };
        let name = name.trim();
        if !is_variable_name(name) {
            return Err(index + 1);
        }
        variables.insert(name.to_owned(), value.to_owned());
    }
    Ok((!variables.is_empty()).then_some(variables))
}

/// Whether `name` is one a shell takes: `[A-Za-z_][A-Za-z0-9_]*`.
fn is_variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

/// A live Workspace the Repository panes may write to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    /// Which.
    pub(crate) id: WorkspaceId,
    /// Its name.
    pub(crate) name: String,
    /// Its branch.
    pub(crate) branch: String,
}

/// `project`'s live Workspaces, the oldest first, from the summaries.
pub(crate) fn targets<'a>(
    workspaces: impl Iterator<Item = &'a WorkspaceSummary>,
    project: ProjectId,
) -> Vec<Target> {
    let mut targets: Vec<Target> = workspaces
        .filter(|workspace| workspace.project == project && workspace.lifecycle == Lifecycle::Live)
        .map(|workspace| Target {
            id: workspace.id,
            name: workspace.name.as_str().to_owned(),
            branch: workspace.branch.as_str().to_owned(),
        })
        .collect();
    targets.sort_by_key(|target| target.id);
    targets
}

/// An icon's name, as settings.toml writes it: `shield-check`.
pub(crate) fn icon_name(icon: RunIcon) -> String {
    serde_json::to_value(icon)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// `scripts` with the script at `index` running `command`; a blank one is
/// refused, as a script needs a command.
pub(crate) fn with_command(scripts: &Scripts, index: usize, command: &str) -> Option<Scripts> {
    let command = text_value(command)?;
    if scripts.run.get(index)?.command.trim() == command {
        return None;
    }
    let mut next = scripts.clone();
    next.run.get_mut(index)?.command = command;
    Some(next)
}

/// `scripts` with the script at `index` showing `icon`.
pub(crate) fn with_icon(scripts: &Scripts, index: usize, icon: RunIcon) -> Option<Scripts> {
    let mut next = scripts.clone();
    next.run.get_mut(index)?.icon = icon;
    Some(next)
}

/// `scripts` with `index` the default, and no other.
pub(crate) fn with_default(scripts: &Scripts, index: usize) -> Option<Scripts> {
    let mut next = scripts.clone();
    if index >= next.run.len() {
        return None;
    }
    for (at, script) in next.run.iter_mut().enumerate() {
        script.default = at == index;
    }
    Some(next)
}

/// `scripts` without the script at `index`.
pub(crate) fn without(scripts: &Scripts, index: usize) -> Option<Scripts> {
    let mut next = scripts.clone();
    (index < next.run.len()).then(|| {
        next.run.remove(index);
        next
    })
}

/// `scripts` with a new script `name` running `command`, last: refused
/// when either is blank or the name is taken.
/// Why `name` and `command` can't be added to `scripts`, if they can't.
pub(crate) fn add_refusal(scripts: &Scripts, name: &str, command: &str) -> Option<&'static str> {
    match (text_value(name), text_value(command)) {
        (None, _) => Some(crate::strings::repo_settings::NEEDS_NAME.get()),
        (_, None) => Some(crate::strings::repo_settings::NEEDS_COMMAND.get()),
        (Some(name), _) if scripts.run.iter().any(|script| script.name == name) => {
            Some(crate::strings::repo_settings::NAME_TAKEN.get())
        }
        _ => None,
    }
}

pub(crate) fn with_new(scripts: &Scripts, name: &str, command: &str) -> Option<Scripts> {
    let name = text_value(name)?;
    let command = text_value(command)?;
    if scripts.run.iter().any(|script| script.name == name) {
        return None;
    }
    let mut next = scripts.clone();
    next.run.push(RunScript {
        name,
        command,
        icon: RunIcon::default(),
        default: false,
        available_in: None,
    });
    Some(next)
}

/// The settings.toml diagnostics of the keys under `prefix`, such as
/// `$.scripts.setup`, with the rest of their path.
pub(crate) fn diagnostics_under<'a>(
    view: &'a RepoSettingsView,
    prefix: &'a str,
) -> impl Iterator<Item = &'a ensemblr_core::Diagnostic> {
    view.diagnostics.iter().filter(move |diagnostic| {
        diagnostic
            .path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_client::settings::{LayerValue, RepoFile, RepoKey, RepoKeyView, RepoSettingsView};
    use ensemblr_core::automation::pickup::PickupSettings;
    use ensemblr_core::layers::Provenance;
    use ensemblr_core::settings::{RunIcon, RunScript, Scripts};
    use serde_json::{Value, json};

    use super::{
        Variable, parse_variables, patterns, row, targets, variables, variables_text, with_command,
        with_default, with_new,
    };
    use crate::model::workspaces::testing::{project_id, workspace};

    fn layer(provenance: Provenance, value: Value) -> LayerValue {
        LayerValue { provenance, value }
    }

    fn view(keys: Vec<RepoKeyView>) -> RepoSettingsView {
        RepoSettingsView {
            project: project_id(1),
            workspace: None,
            path: PathBuf::from("/home/you/code/api/.ensemblr/settings.toml"),
            file: RepoFile::Parsed,
            keys,
            scripts: Scripts::default(),
            infisical: None,
            diagnostics: Vec::new(),
            stranded: false,
            pickup: PickupSettings::default(),
        }
    }

    #[test]
    fn a_command_written_with_a_final_newline_is_unchanged_as_typed() {
        let scripts = Scripts {
            run: vec![RunScript {
                name: "dev".to_owned(),
                command: "a\nb\n".to_owned(),
                icon: RunIcon::default(),
                default: false,
                available_in: None,
            }],
            ..Scripts::default()
        };
        assert_eq!(with_command(&scripts, 0, "a\nb\n"), None);
        let changed = with_command(&scripts, 0, "a\nc\n").expect("the second line changed");
        assert_eq!(changed.run[0].command, "a\nc");
    }

    #[test]
    fn a_personal_value_under_a_committed_one_is_shadowed() {
        let committed = layer(Provenance::Committed, json!("main"));
        let shown = view(vec![RepoKeyView {
            key: RepoKey::BranchFrom,
            effective: Some(committed.clone()),
            layers: vec![committed.clone(), layer(Provenance::Personal, json!("dev"))],
        }]);

        let branch = row(&shown, RepoKey::BranchFrom);

        assert!(branch.shadowed);
        assert_eq!(branch.personal, Some(json!("dev")));
        assert_eq!(branch.personal_text(), "dev");
        assert_eq!(branch.fallback, Some(committed));
    }

    #[test]
    fn a_personal_value_in_effect_falls_back_to_the_next_layer_or_the_default() {
        let personal = layer(Provenance::Personal, json!("upstream"));
        let shown = view(vec![RepoKeyView {
            key: RepoKey::RemoteOrigin,
            effective: Some(personal.clone()),
            layers: vec![personal],
        }]);

        let remote = row(&shown, RepoKey::RemoteOrigin);

        assert!(!remote.shadowed);
        assert_eq!(
            remote.fallback,
            Some(layer(Provenance::BuiltIn, json!("origin")))
        );
        assert_eq!(row(&shown, RepoKey::BranchFrom).effective, None);
    }

    #[test]
    fn variables_take_each_name_from_its_highest_layer() {
        let shown = view(vec![RepoKeyView {
            key: RepoKey::EnvironmentVariables,
            effective: None,
            layers: vec![
                layer(Provenance::Committed, json!({ "RUST_LOG": "info" })),
                layer(
                    Provenance::Personal,
                    json!({ "RUST_LOG": "debug", "PORT": "4000" }),
                ),
                layer(Provenance::UserDefault, json!({ "EDITOR": "hx" })),
            ],
        }]);

        assert_eq!(
            variables(&shown),
            [
                Variable {
                    name: "EDITOR".to_owned(),
                    value: "hx".to_owned(),
                    source: Provenance::UserDefault,
                    shadowed: false,
                },
                Variable {
                    name: "PORT".to_owned(),
                    value: "4000".to_owned(),
                    source: Provenance::Personal,
                    shadowed: false,
                },
                Variable {
                    name: "RUST_LOG".to_owned(),
                    value: "info".to_owned(),
                    source: Provenance::Committed,
                    shadowed: true,
                },
            ]
        );
        assert_eq!(variables_text(&shown), "PORT=4000\nRUST_LOG=debug");
    }

    #[test]
    fn typed_variables_need_a_name_a_shell_takes() {
        assert_eq!(
            parse_variables("A=1\n\n B_2 = x=y \n"),
            Ok(Some(
                [("A", "1"), ("B_2", " x=y")]
                    .map(|(name, value)| (name.to_owned(), value.to_owned()))
                    .into()
            ))
        );
        assert_eq!(parse_variables("  \n"), Ok(None));
        assert_eq!(parse_variables("OK=1\n2BAD=x"), Err(2));
        assert_eq!(parse_variables("NOEQUALS"), Err(1));
    }

    #[test]
    fn patterns_split_on_commas_and_lines_and_none_clears() {
        assert_eq!(
            patterns(".env, .npmrc\n config/*.local.yml"),
            Some(vec![
                ".env".to_owned(),
                ".npmrc".to_owned(),
                "config/*.local.yml".to_owned()
            ])
        );
        assert_eq!(patterns(" , "), None);
    }

    #[test]
    fn only_live_workspaces_of_the_project_are_targets() {
        let mut archived = workspace(3, 1, "Old");
        archived.lifecycle = ensemblr_core::Lifecycle::Archived;
        let summaries = [
            workspace(2, 1, "Second"),
            workspace(1, 1, "First"),
            workspace(4, 2, "Elsewhere"),
            archived,
        ];

        let names: Vec<String> = targets(summaries.iter(), project_id(1))
            .into_iter()
            .map(|target| target.name)
            .collect();

        assert_eq!(names, ["First", "Second"]);
    }

    #[test]
    fn a_new_script_needs_a_free_name_and_a_command_and_one_default_stays() {
        let scripts = Scripts {
            run: vec![RunScript {
                name: "dev".to_owned(),
                command: "bun dev".to_owned(),
                icon: RunIcon::Play,
                default: true,
                available_in: None,
            }],
            ..Scripts::default()
        };

        assert_eq!(with_new(&scripts, "dev", "x"), None);
        assert_eq!(with_new(&scripts, "test", " "), None);
        // Each refusal says why, under the Add row.
        assert_eq!(
            super::add_refusal(&scripts, "dev", "x"),
            Some(crate::strings::repo_settings::NAME_TAKEN.get())
        );
        assert_eq!(
            super::add_refusal(&scripts, "test", " "),
            Some(crate::strings::repo_settings::NEEDS_COMMAND.get())
        );
        assert_eq!(
            super::add_refusal(&scripts, "", "x"),
            Some(crate::strings::repo_settings::NEEDS_NAME.get())
        );
        assert_eq!(super::add_refusal(&scripts, "test", "bun test"), None);
        let added = with_new(&scripts, " test ", "bun test").unwrap();
        let defaults: Vec<bool> = with_default(&added, 1)
            .unwrap()
            .run
            .iter()
            .map(|script| script.default)
            .collect();

        assert_eq!(added.run[1].name, "test");
        assert_eq!(defaults, [false, true]);
    }
}
