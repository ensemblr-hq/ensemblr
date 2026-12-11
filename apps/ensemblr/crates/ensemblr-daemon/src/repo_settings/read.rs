//! Every key the Repo panes show, in every layer that sets it, highest
//! first (phase 15 §1.10): pure over the layers, so the panes and the
//! daemon's other parts agree on what wins.
//!
//! A value in effect comes from the first layer that sets it; with none,
//! from the built-in value when there is one (`Provenance::BuiltIn`), else
//! there is none. Blank names say nothing, as `ensemblr_core::layers`
//! reads them; a blank script is a value, which switches a lower one off.
//! The variables merge by name, higher layers winning.

use std::collections::BTreeMap;

use ensemblr_core::config::resolve::{Resolved, Source};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::config::{BranchPrefixSource, RepoLayer};
use ensemblr_core::layers::prompts::{PromptKey, effective};
use ensemblr_core::layers::{BUILT_IN_FILES_TO_COPY, DEFAULT_REMOTE, Layers, Provenance};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::settings::RunMode;
use ensemblr_protocol::settings::{LayerValue, RepoKey, RepoKeyView};
use serde_json::{Value, json};

/// What the table is built from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Inputs<'a> {
    /// The Project's layers, the file read as the committed one.
    pub(super) layers: Layers<'a>,
    /// The `.worktreeinclude` beside that file, if there is one.
    pub(super) include: Option<&'a str>,
    /// `gh`'s login, for the branch prefix it makes.
    pub(super) gh_login: Option<&'a str>,
    /// `config.json`'s settings, resolved, for the `app.git` and
    /// `app.experimental` values a Project falls back to.
    pub(super) app: &'a [Resolved],
}

/// One layer's candidate value.
type Candidate = (Provenance, Option<Value>);

/// Every key, in `RepoKey`'s order, then each prompt.
pub(super) fn keys(inputs: &Inputs<'_>) -> Vec<RepoKeyView> {
    let mut keys = vec![
        branch_from(inputs),
        branch_prefix(inputs),
        remote(inputs),
        git_flag(
            inputs,
            RepoKey::DeleteLocalBranchOnArchive,
            SettingId::DeleteLocalBranchOnArchive,
            |layers| layers.committed.git.delete_local_branch_on_archive,
            |layers| layers.personal.delete_local_branch_on_archive,
            |layer| layer.delete_local_branch_on_archive,
        ),
        git_flag(
            inputs,
            RepoKey::ArchiveAfterMerge,
            SettingId::ArchiveAfterMerge,
            |layers| layers.committed.git.archive_after_merge,
            |layers| layers.personal.archive_after_merge,
            |layer| layer.archive_after_merge,
        ),
        git_flag(
            inputs,
            RepoKey::UpdateBaseAfterMerge,
            SettingId::UpdateBaseAfterMerge,
            |layers| layers.committed.git.update_base_after_merge,
            |layers| layers.personal.update_base_after_merge,
            |layer| layer.update_base_after_merge,
        ),
        git_flag(
            inputs,
            RepoKey::SetUpstreamOnPush,
            SettingId::SetUpstreamOnPush,
            |layers| layers.committed.git.set_upstream_on_push,
            |layers| layers.personal.set_upstream_on_push,
            |layer| layer.set_upstream_on_push,
        ),
        show_upstream_issues(inputs),
        files_to_copy(inputs),
        script(inputs, RepoKey::SetupScript),
        script(inputs, RepoKey::ArchiveScript),
        run_mode(inputs),
        auto_run(inputs),
        environment(inputs),
        permission_mode(inputs),
    ];
    keys.extend(PromptKey::ALL.map(|key| prompt(inputs, key)));
    keys.push(forge(inputs));
    keys
}

/// The view of `key` from its candidates, highest first.
fn view(key: RepoKey, candidates: Vec<Candidate>, built_in: Option<Value>) -> RepoKeyView {
    let layers: Vec<LayerValue> = candidates
        .into_iter()
        .filter_map(|(provenance, value)| value.map(|value| LayerValue { provenance, value }))
        .collect();
    let effective = layers.first().cloned().or_else(|| {
        built_in.map(|value| LayerValue {
            provenance: Provenance::BuiltIn,
            value,
        })
    });
    RepoKeyView {
        key,
        effective,
        layers,
    }
}

/// `config.json`'s two layers of a key: the last rule that matches, then
/// `repositoryDefaults`.
fn user<T>(
    layers: &Layers<'_>,
    key: impl Fn(&RepoLayer) -> Option<T>,
) -> [(Provenance, Option<T>); 2] {
    let rule = layers
        .config
        .repository_rules
        .iter()
        .rev()
        .filter(|rule| rule.applies_to(layers.project_path))
        .find_map(|rule| key(&rule.settings));
    [
        (Provenance::UserRule, rule),
        (
            Provenance::UserDefault,
            key(&layers.config.repository_defaults),
        ),
    ]
}

/// The app setting `id`'s value, when `config.json` sets it: the lowest
/// user layer of the keys it backs.
fn app(inputs: &Inputs<'_>, id: SettingId) -> Option<Value> {
    inputs
        .app
        .iter()
        .find(|resolved| resolved.id == id && resolved.source != Source::BuiltIn)
        .map(|resolved| resolved.value.clone())
}

/// The built-in value of the app setting `id`.
fn built_in(id: SettingId) -> Option<Value> {
    id.spec().map(|spec| (spec.default)())
}

/// `value`, unless it is blank.
fn named(value: Option<&String>) -> Option<Value> {
    value
        .filter(|name| !name.trim().is_empty())
        .map(|name| Value::from(name.as_str()))
}

fn text(value: Option<&String>) -> Option<Value> {
    value.map(|text| Value::from(text.as_str()))
}

fn branch_from(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let mut candidates = vec![
        (
            Provenance::Committed,
            named(layers.committed.git.branch_from.as_ref()),
        ),
        (
            Provenance::Personal,
            named(layers.personal.branch_from.as_ref()),
        ),
    ];
    candidates.extend(user(layers, |layer| named(layer.branch_from.as_ref())));
    view(RepoKey::BranchFrom, candidates, None)
}

fn branch_prefix(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let git = &layers.config.git;
    let from_app = match git.branch_prefix_source {
        BranchPrefixSource::GithubUsername => inputs
            .gh_login
            .map(|login| format!("{login}/"))
            .unwrap_or_default(),
        BranchPrefixSource::Custom => git.branch_prefix_custom.clone(),
        BranchPrefixSource::None => String::new(),
    };
    let app_set = app(inputs, SettingId::BranchPrefixSource).is_some()
        || app(inputs, SettingId::BranchPrefixCustom).is_some();
    let mut candidates = vec![
        (
            Provenance::Committed,
            text(layers.committed.git.branch_prefix.as_ref()),
        ),
        (
            Provenance::Personal,
            text(layers.personal.branch_prefix.as_ref()),
        ),
    ];
    candidates.extend(user(layers, |layer| text(layer.branch_prefix.as_ref())));
    candidates.push((
        Provenance::UserDefault,
        app_set.then(|| Value::from(from_app.as_str())),
    ));
    view(
        RepoKey::BranchPrefix,
        candidates,
        Some(Value::from(from_app)),
    )
}

fn remote(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let mut candidates = vec![
        (
            Provenance::Committed,
            named(layers.committed.git.remote_origin.as_ref()),
        ),
        (
            Provenance::Personal,
            named(layers.personal.remote_origin.as_ref()),
        ),
    ];
    candidates.extend(user(layers, |layer| named(layer.remote_origin.as_ref())));
    view(
        RepoKey::RemoteOrigin,
        candidates,
        Some(Value::from(DEFAULT_REMOTE)),
    )
}

/// A `[git]` switch: committed, personal, the user's rules and defaults,
/// then the app setting `id`.
fn git_flag(
    inputs: &Inputs<'_>,
    key: RepoKey,
    id: SettingId,
    committed: fn(&Layers<'_>) -> Option<bool>,
    personal: fn(&Layers<'_>) -> Option<bool>,
    user_layer: fn(&RepoLayer) -> Option<bool>,
) -> RepoKeyView {
    let layers = &inputs.layers;
    let flag = |value: Option<bool>| value.map(Value::Bool);
    let mut candidates = vec![
        (Provenance::Committed, flag(committed(layers))),
        (Provenance::Personal, flag(personal(layers))),
    ];
    candidates.extend(user(layers, |layer| flag(user_layer(layer))));
    candidates.push((Provenance::UserDefault, app(inputs, id)));
    view(key, candidates, built_in(id))
}

fn show_upstream_issues(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let flag = |value: Option<bool>| value.map(Value::Bool);
    let mut candidates = vec![
        (
            Provenance::Committed,
            flag(layers.committed.git.show_upstream_issues),
        ),
        (
            Provenance::Personal,
            flag(layers.personal.show_upstream_issues),
        ),
    ];
    candidates.extend(user(layers, |layer| flag(layer.show_upstream_issues)));
    view(
        RepoKey::ShowUpstreamIssues,
        candidates,
        Some(Value::Bool(false)),
    )
}

fn files_to_copy(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let included: Vec<&str> = inputs
        .include
        .into_iter()
        .flat_map(str::lines)
        .map(str::trim_end)
        .filter(|line| !line.trim_start().is_empty() && !line.starts_with('#'))
        .collect();
    let globs = |globs: Option<&Vec<String>>| globs.map(|globs| json!(globs));
    let mut candidates = vec![
        (
            Provenance::WorktreeInclude,
            (!included.is_empty()).then(|| json!(included)),
        ),
        (
            Provenance::Committed,
            globs(layers.committed.file_include_globs.as_ref()),
        ),
        (
            Provenance::Personal,
            globs(layers.personal.file_include_globs.as_ref()),
        ),
    ];
    candidates.extend(user(layers, |layer| globs(layer.files_to_copy.as_ref())));
    view(
        RepoKey::FilesToCopy,
        candidates,
        Some(json!(BUILT_IN_FILES_TO_COPY)),
    )
}

/// `[scripts] setup` or `archive`: committed, then the user's; no personal
/// layer (Ensemblr 0.2 ADR 0041).
fn script(inputs: &Inputs<'_>, key: RepoKey) -> RepoKeyView {
    let setup = key == RepoKey::SetupScript;
    let scripts = &inputs.layers.committed.scripts;
    let committed = if setup {
        &scripts.setup
    } else {
        &scripts.archive
    };
    let mut candidates = vec![(Provenance::Committed, text(committed.as_ref()))];
    candidates.extend(user(&inputs.layers, |layer| {
        text(if setup {
            layer.setup.as_ref()
        } else {
            layer.archive.as_ref()
        })
    }));
    view(key, candidates, None)
}

fn run_mode(inputs: &Inputs<'_>) -> RepoKeyView {
    let mode = inputs.layers.committed.scripts.run_mode;
    view(
        RepoKey::RunMode,
        vec![(
            Provenance::Committed,
            mode.and_then(|mode| serde_json::to_value(mode).ok()),
        )],
        serde_json::to_value(RunMode::default()).ok(),
    )
}

fn auto_run(inputs: &Inputs<'_>) -> RepoKeyView {
    let committed = inputs.layers.committed.scripts.auto_run_after_setup;
    view(
        RepoKey::AutoRunAfterSetup,
        vec![
            (Provenance::Committed, committed.map(Value::Bool)),
            (
                Provenance::UserDefault,
                app(inputs, SettingId::AutoRunAfterSetup),
            ),
        ],
        built_in(SettingId::AutoRunAfterSetup),
    )
}

/// The variables: every layer's map, highest first; in effect, all of them
/// merged by name, a higher layer's value winning, under the highest
/// layer's name.
fn environment(inputs: &Inputs<'_>) -> RepoKeyView {
    type Map = BTreeMap<String, String>;
    let layers = &inputs.layers;
    let map = |map: Option<&Map>| map.map(|map| json!(map));
    let mut candidates = vec![
        (
            Provenance::Committed,
            map(layers.committed.environment_variables.as_ref()),
        ),
        (
            Provenance::Personal,
            map(layers.personal.environment_variables.as_ref()),
        ),
    ];
    candidates.extend(user(layers, |layer| {
        map(layer.environment_variables.as_ref())
    }));
    let environment = &layers.config.environment;
    candidates.push((
        Provenance::UserDefault,
        (!environment.is_empty()).then(|| json!(environment)),
    ));
    let mut shown = view(RepoKey::EnvironmentVariables, candidates, None);
    if let Some(effective) = &mut shown.effective {
        let mut merged = serde_json::Map::new();
        for layer in shown.layers.iter().rev() {
            if let Value::Object(variables) = &layer.value {
                merged.extend(variables.clone());
            }
        }
        effective.value = Value::Object(merged);
    }
    shown
}

/// The Project's Permission mode (phase 6 Q2): the personal one, then
/// `config.json`'s rules, defaults and `security.permissionMode`.
fn permission_mode(inputs: &Inputs<'_>) -> RepoKeyView {
    let layers = &inputs.layers;
    let mode = |mode: Option<PermissionMode>| mode.and_then(|mode| serde_json::to_value(mode).ok());
    let mut candidates = vec![(Provenance::Personal, mode(layers.personal.permission_mode))];
    candidates.extend(user(layers, |layer| mode(layer.permission_mode)));
    candidates.push((Provenance::UserDefault, mode(layers.config.permission_mode)));
    view(
        RepoKey::PermissionMode,
        candidates,
        mode(Some(PermissionMode::default())),
    )
}

/// One of `[prompts]`: the personal text over the committed one, then
/// `config.json`'s `actionPreferences` (phase 15 Q8). In effect as
/// `ensemblr_core::layers::prompts::effective` says.
fn prompt(inputs: &Inputs<'_>, key: PromptKey) -> RepoKeyView {
    let layers = &inputs.layers;
    let said = |text: Option<&str>| text.filter(|text| !text.trim().is_empty()).map(Value::from);
    let mut candidates = vec![
        (Provenance::Personal, said(key.of(&layers.personal.prompts))),
        (
            Provenance::Committed,
            said(key.of(&layers.committed.prompts)),
        ),
    ];
    candidates.extend(user(layers, |layer| {
        said(key.of(&layer.action_preferences))
    }));
    let mut shown = view(RepoKey::Prompt(key), candidates, None);
    shown.effective = effective(layers, key).map(|(text, provenance)| LayerValue {
        provenance,
        value: Value::from(text),
    });
    shown
}

#[cfg(test)]
mod tests;

/// Returns the committed and personal `git.forge` layers from `inputs`,
/// with committed taking precedence and Auto as the built-in value.
fn forge(inputs: &Inputs<'_>) -> RepoKeyView {
    view(
        RepoKey::Forge,
        vec![
            (
                Provenance::Committed,
                inputs.layers.committed.git.forge.map(|value| json!(value)),
            ),
            (
                Provenance::Personal,
                inputs.layers.personal.forge.map(|value| json!(value)),
            ),
        ],
        Some(json!(ensemblr_core::forge::ForgeSetting::Auto)),
    )
}
