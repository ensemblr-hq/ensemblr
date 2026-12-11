use std::path::Path;

use ensemblr_core::config::resolve::resolve_raw;
use ensemblr_core::config::{self, UserConfig};
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::layers::{Layers, PersonalSetting, PersonalSettings, Provenance};
use ensemblr_core::settings::{self, RepoSettings};
use ensemblr_protocol::settings::{LayerValue, RepoKey, RepoKeyView};
use serde_json::{Value, json};

use super::{Inputs, keys};

const CONCIERGE: &str =
    include_str!("../../../../ensemblr-core/tests/fixtures/concierge.settings.toml");

fn committed() -> RepoSettings {
    let text = format!(
        "{CONCIERGE}\n[git]\nbranch_prefix = \"team/\"\n\n[prompts]\ncode_review = \"Check the migrations.\"\n"
    );
    settings::parse(&text).settings
}

fn table(
    committed: &RepoSettings,
    personal: &PersonalSettings,
    raw: &str,
    include: Option<&str>,
) -> Vec<RepoKeyView> {
    let config: UserConfig = config::parse(raw).unwrap().config;
    let app = resolve_raw(&serde_json::from_str(raw).unwrap());
    keys(&Inputs {
        layers: Layers {
            committed,
            personal,
            config: &config,
            project_path: Path::new("/root/repos/concierge"),
        },
        include,
        gh_login: Some("octocat"),
        app: &app,
    })
}

fn find(table: &[RepoKeyView], key: RepoKey) -> &RepoKeyView {
    table.iter().find(|view| view.key == key).unwrap()
}

fn layer(provenance: Provenance, value: Value) -> LayerValue {
    LayerValue { provenance, value }
}

#[test]
fn every_key_is_there_once_in_order() {
    let shown = table(
        &RepoSettings::default(),
        &PersonalSettings::default(),
        "{}",
        None,
    );
    let keys: Vec<RepoKey> = shown.iter().map(|view| view.key).collect();

    assert_eq!(keys.len(), 16 + PromptKey::ALL.len());
    assert_eq!(keys[0], RepoKey::BranchFrom);
    assert_eq!(keys[14], RepoKey::PermissionMode);
    assert_eq!(keys.last(), Some(&RepoKey::Forge));
    assert_eq!(
        keys[15..keys.len() - 1],
        PromptKey::ALL.map(RepoKey::Prompt)
    );
}

#[test]
fn a_personal_value_under_a_committed_one_is_listed_but_shadowed() {
    let personal = PersonalSettings::default()
        .with(PersonalSetting::BranchPrefix(Some("me/".to_owned())))
        .with(PersonalSetting::RemoteOrigin(Some("upstream".to_owned())));
    let shown = table(&committed(), &personal, "{}", None);

    let prefix = find(&shown, RepoKey::BranchPrefix);
    assert_eq!(
        prefix.effective,
        Some(layer(Provenance::Committed, json!("team/")))
    );
    assert_eq!(
        prefix.layers,
        [
            layer(Provenance::Committed, json!("team/")),
            layer(Provenance::Personal, json!("me/")),
        ]
    );
    let remote = find(&shown, RepoKey::RemoteOrigin);
    assert_eq!(
        remote.effective,
        Some(layer(Provenance::Personal, json!("upstream")))
    );
}

#[test]
fn with_no_layer_the_built_in_applies_and_app_git_counts_only_when_set() {
    let none = RepoSettings::default();
    let nobody = PersonalSettings::default();
    let defaults = table(&none, &nobody, "{}", None);
    let set = table(
        &none,
        &nobody,
        r#"{ "app": { "git": { "archiveAfterMerge": true } } }"#,
        None,
    );

    assert_eq!(
        find(&defaults, RepoKey::RemoteOrigin).effective,
        Some(layer(Provenance::BuiltIn, json!("origin")))
    );
    assert_eq!(
        find(&defaults, RepoKey::BranchPrefix).effective,
        Some(layer(Provenance::BuiltIn, json!("octocat/")))
    );
    assert_eq!(find(&defaults, RepoKey::BranchFrom).effective, None);
    assert_eq!(find(&defaults, RepoKey::SetupScript).effective, None);
    assert_eq!(
        find(&defaults, RepoKey::ArchiveAfterMerge).effective,
        Some(layer(Provenance::BuiltIn, json!(false)))
    );
    assert_eq!(
        find(&set, RepoKey::ArchiveAfterMerge).effective,
        Some(layer(Provenance::UserDefault, json!(true)))
    );
    assert_eq!(
        find(&defaults, RepoKey::PermissionMode).effective,
        Some(layer(Provenance::BuiltIn, json!("workspace-trusted")))
    );
}

#[test]
fn a_worktreeinclude_outranks_every_files_to_copy_layer() {
    let shown = table(
        &RepoSettings::default(),
        &PersonalSettings::default(),
        r#"{ "repositoryDefaults": { "filesToCopy": [".npmrc"] } }"#,
        Some("# copied\n.env.local\n"),
    );
    let files = find(&shown, RepoKey::FilesToCopy);

    assert_eq!(
        files.effective,
        Some(layer(Provenance::WorktreeInclude, json!([".env.local"])))
    );
    assert_eq!(files.layers.len(), 2);
}

#[test]
fn the_scripts_are_the_committed_files() {
    let shown = table(&committed(), &PersonalSettings::default(), "{}", None);

    assert_eq!(
        find(&shown, RepoKey::SetupScript).effective,
        Some(layer(
            Provenance::Committed,
            json!("nix develop -c just setup")
        ))
    );
    assert_eq!(
        find(&shown, RepoKey::RunMode).effective,
        Some(layer(Provenance::BuiltIn, json!("concurrent")))
    );
}

#[test]
fn variables_merge_by_name_the_higher_layer_winning() {
    let personal = PersonalSettings::default().with(PersonalSetting::EnvironmentVariables(Some(
        [("A".to_owned(), "personal".to_owned())].into(),
    )));
    let shown = table(
        &RepoSettings::default(),
        &personal,
        r#"{ "environment": { "A": "mine", "B": "mine" } }"#,
        None,
    );
    let variables = find(&shown, RepoKey::EnvironmentVariables);

    assert_eq!(
        variables.effective,
        Some(layer(
            Provenance::Personal,
            json!({ "A": "personal", "B": "mine" })
        ))
    );
    assert_eq!(variables.layers.len(), 2);
}

#[test]
fn a_personal_prompt_wins_over_the_committed_one() {
    let personal = PersonalSettings::default().with(PersonalSetting::PromptCodeReview(Some(
        "Only the API.".to_owned(),
    )));
    let shown = table(&committed(), &personal, "{}", None);
    let review = find(&shown, RepoKey::Prompt(PromptKey::CodeReview));

    assert_eq!(
        review.effective,
        Some(layer(Provenance::Personal, json!("Only the API.")))
    );
    assert_eq!(
        review.layers,
        [
            layer(Provenance::Personal, json!("Only the API.")),
            layer(Provenance::Committed, json!("Check the migrations.")),
        ]
    );
}
