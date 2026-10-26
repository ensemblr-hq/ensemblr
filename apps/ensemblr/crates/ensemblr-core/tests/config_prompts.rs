//! `[prompts]`' layers (phase 15 Q8, plan §5 A12): your own text for a
//! Project beats the committed text, for you only, and clearing it falls
//! back to the shared one; then `config.json`'s `actionPreferences`, a
//! matching rule's over `repositoryDefaults`'. Aliases resolve as the file
//! is read, without a diagnostic.
#![expect(
    clippy::unwrap_used,
    reason = "a fixture that doesn't parse fails the test"
)]

use std::path::Path;

use ensemblr_core::config::{self, UserConfig};
use ensemblr_core::layers::prompts::{PromptKey, effective, resolved};
use ensemblr_core::layers::{Layers, PersonalSetting, PersonalSettings, Provenance};
use ensemblr_core::settings::{self, RepoSettings};

const PROJECT: &str = "/root/repos/api";

/// The committed file: the concierge repository's, with `[prompts]` added
/// in the aliases 0.2 still reads.
fn committed() -> RepoSettings {
    let text = format!(
        "{}\n[prompts]\nreview = \"Check the migrations.\"\nbranchNaming = \"Short names.\"\n",
        include_str!("fixtures/concierge.settings.toml")
    );
    let parsed = settings::parse(&text);
    assert_eq!(parsed.diagnostics, []);
    parsed.settings
}

fn user() -> UserConfig {
    config::parse(
        r#"{
            "repositoryDefaults": { "actionPreferences": { "createPr": "Add a test plan.", "general": "Default." } },
            "repositoryRules": [
                { "match": { "path": "api" }, "settings": { "actionPreferences": { "general": "Rule." } } },
                { "match": { "path": "web" }, "settings": { "actionPreferences": { "fixErrors": "Not ours." } } }
            ]
        }"#,
    )
    .unwrap()
    .config
}

fn layers<'a>(
    committed: &'a RepoSettings,
    personal: &'a PersonalSettings,
    config: &'a UserConfig,
) -> Layers<'a> {
    Layers {
        committed,
        personal,
        config,
        project_path: Path::new(PROJECT),
    }
}

fn text(layers: &Layers<'_>, key: PromptKey) -> Option<(String, Provenance)> {
    effective(layers, key)
}

#[test]
fn personal_prompt_wins_and_clearing_falls_back() {
    let committed = committed();
    let config = user();
    let mine = PersonalSettings::default().with(PersonalSetting::PromptCodeReview(Some(
        "Only the API.".to_owned(),
    )));
    let cleared = mine.with(PersonalSetting::PromptCodeReview(None));
    let blank = mine.with(PersonalSetting::PromptCodeReview(Some("  ".to_owned())));

    assert_eq!(
        text(&layers(&committed, &mine, &config), PromptKey::CodeReview),
        Some(("Only the API.".to_owned(), Provenance::Personal))
    );
    for personal in [&cleared, &blank] {
        assert_eq!(
            text(
                &layers(&committed, personal, &config),
                PromptKey::CodeReview
            ),
            Some(("Check the migrations.".to_owned(), Provenance::Committed))
        );
    }
}

#[test]
fn under_the_committed_text_come_the_users_rules_then_defaults() {
    let committed = committed();
    let nobody = PersonalSettings::default();
    let config = user();
    let all = layers(&committed, &nobody, &config);

    assert_eq!(
        text(&all, PromptKey::General),
        Some(("Rule.".to_owned(), Provenance::UserRule))
    );
    assert_eq!(
        text(&all, PromptKey::CreatePr),
        Some(("Add a test plan.".to_owned(), Provenance::UserDefault))
    );
    assert_eq!(
        text(&all, PromptKey::FixErrors),
        None,
        "the web rule doesn't match"
    );
    assert_eq!(text(&all, PromptKey::ResolveConflicts), None);
}

#[test]
fn aliases_resolve_without_warning() {
    let committed = committed();
    let nobody = PersonalSettings::default();
    let empty = UserConfig::default();
    let all = layers(&committed, &nobody, &empty);

    assert_eq!(
        text(&all, PromptKey::BranchRename),
        Some(("Short names.".to_owned(), Provenance::Committed))
    );
    assert_eq!(
        text(&all, PromptKey::CodeReview),
        Some(("Check the migrations.".to_owned(), Provenance::Committed))
    );
}

#[test]
fn the_action_prompts_get_every_keys_effective_text() {
    let committed = committed();
    let config = user();
    let mine = PersonalSettings::default().with(PersonalSetting::PromptCodeReview(Some(
        "Only the API.".to_owned(),
    )));
    let prompts = resolved(&layers(&committed, &mine, &config));

    assert_eq!(prompts.code_review.as_deref(), Some("Only the API."));
    assert_eq!(prompts.branch_rename.as_deref(), Some("Short names."));
    assert_eq!(prompts.general.as_deref(), Some("Rule."));
    assert_eq!(prompts.create_pr.as_deref(), Some("Add a test plan."));
    assert_eq!(prompts.fix_errors, None);
}
