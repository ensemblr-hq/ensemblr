use super::{INSTRUCTIONS_MAX, MESSAGE_MAX, default_model, instructions, title, title_prompt};
use crate::ThinkingLevel;
use crate::catalogue::{Catalogue, ModelEntry};
use crate::session::HarnessId;

/// Returns a bare [`ModelEntry`] of `harness` and `provider` under `id`,
/// shown as `name`.
pub(crate) fn entry(id: &str, harness: HarnessId, provider: &str, name: &str) -> ModelEntry {
    ModelEntry {
        id: id.to_owned(),
        harness,
        provider: provider.to_owned(),
        display_name: name.to_owned(),
        levels: Vec::new(),
        default_level: None,
        is_default: false,
        context_window: None,
    }
}

fn claude() -> Vec<ModelEntry> {
    vec![
        entry("opus", HarnessId::ClaudeCode, "anthropic", "Opus"),
        entry("sonnet", HarnessId::ClaudeCode, "anthropic", "Sonnet"),
        entry("haiku", HarnessId::ClaudeCode, "anthropic", "Haiku"),
    ]
}

fn codex() -> Vec<ModelEntry> {
    vec![
        entry("gpt-6.1-sol", HarnessId::Codex, "openai", "GPT-6.1 Sol"),
        ModelEntry {
            levels: vec![ThinkingLevel::Low, ThinkingLevel::Medium],
            ..entry("gpt-6-luna", HarnessId::Codex, "openai", "GPT-6 Luna")
        },
    ]
}

fn pi() -> Vec<ModelEntry> {
    vec![
        entry(
            "mistral/devstral-medium",
            HarnessId::Pi,
            "mistral",
            "Devstral Medium",
        ),
        entry(
            "google/gemini-3-flash",
            HarnessId::Pi,
            "google",
            "Gemini 3 Flash",
        ),
    ]
}

fn picked(models: Vec<ModelEntry>) -> Option<String> {
    default_model(&Catalogue::of(models)).map(|entry| entry.id.clone())
}

#[test]
fn claude_code_gives_its_haiku_whatever_else_runs() {
    let all = [claude(), codex(), pi()].concat();

    assert_eq!(picked(all).as_deref(), Some("haiku"));
    assert_eq!(picked([claude(), pi()].concat()).as_deref(), Some("haiku"));
    assert_eq!(picked(claude()).as_deref(), Some("haiku"));
}

#[test]
fn without_claude_code_codex_gives_its_small_model() {
    assert_eq!(
        picked([codex(), pi()].concat()).as_deref(),
        Some("gpt-6-luna")
    );
    assert_eq!(picked(codex()).as_deref(), Some("gpt-6-luna"));
}

#[test]
fn with_only_pi_a_small_pi_model_is_the_default() {
    assert_eq!(picked(pi()).as_deref(), Some("google/gemini-3-flash"));
}

#[test]
fn with_only_muse_code_its_small_model_is_the_default() {
    let muse = vec![
        entry("muse/muse-spark-1.3", HarnessId::Muse, "meta", "Muse Spark"),
        entry("muse/muse-ember-1.0", HarnessId::Muse, "meta", "Muse Ember"),
    ];

    assert_eq!(picked(muse).as_deref(), Some("muse/muse-ember-1.0"));
}

#[test]
fn no_small_model_anywhere_means_no_default() {
    let big = vec![
        entry("opus", HarnessId::ClaudeCode, "anthropic", "Opus"),
        entry("gpt-6.1-sol", HarnessId::Codex, "openai", "GPT-6.1 Sol"),
        entry(
            "mistral/devstral-medium",
            HarnessId::Pi,
            "mistral",
            "Devstral Medium",
        ),
    ];

    assert_eq!(picked(big), None);
    assert_eq!(picked(Vec::new()), None);
}

#[test]
fn a_small_name_must_be_a_whole_word() {
    // `gemini` holds `mini`, and is no smaller for it.
    let pro = vec![entry(
        "google/gemini-3-pro",
        HarnessId::Pi,
        "google",
        "Gemini 3 Pro",
    )];

    assert_eq!(picked(pro), None);
}

#[test]
fn a_newer_small_model_is_found_by_its_family() {
    let newer = vec![
        entry("gpt-7-sol", HarnessId::Codex, "openai", "GPT-7 Sol"),
        entry("gpt-7-luna", HarnessId::Codex, "openai", "GPT-7 Luna"),
    ];

    assert_eq!(picked(newer).as_deref(), Some("gpt-7-luna"));
}

#[test]
fn the_fake_is_never_a_default() {
    let fake = vec![entry("fake/mini", HarnessId::Fake, "fake", "mini")];

    assert_eq!(picked(fake), None);
}

#[test]
fn the_prompt_holds_the_message_and_its_rules() {
    let prompt = title_prompt("Fix the parser so it reads every line", "");

    assert!(prompt.contains("Fix the parser so it reads every line"));
    assert!(prompt.contains("Reply with the title only"));
}

#[test]
fn empty_instructions_change_nothing() {
    let bare = title_prompt("Fix the parser", "");

    assert_eq!(title_prompt("Fix the parser", "   \n "), bare);
    assert!(!bare.contains("<preferences>"));
}

#[test]
fn the_users_instructions_reach_the_prompt_after_its_rules() {
    let prompt = title_prompt("Fix the parser", "  Lead with the main subject.  ");

    let rules = prompt.find("Reply with the title only").unwrap();
    let theirs = prompt.find("<preferences>\nLead with the main subject.\n</preferences>");
    assert!(theirs.is_some_and(|at| at > rules), "{prompt}");
}

#[test]
fn instructions_are_trimmed_and_capped() {
    assert_eq!(instructions("  keep it short \n"), "keep it short");
    let long = "é".repeat(INSTRUCTIONS_MAX + 20);

    assert_eq!(instructions(&long).chars().count(), INSTRUCTIONS_MAX);
}

#[test]
fn a_long_message_is_cut_before_it_is_sent() {
    let long = "word ".repeat(MESSAGE_MAX);

    let prompt = title_prompt(&long, "");

    assert!(prompt.len() < long.len());
}

#[test]
fn an_answer_becomes_a_tidy_title() {
    assert_eq!(
        title("\"Fix the parser.\"\n").as_deref(),
        Some("Fix the parser")
    );
    assert_eq!(
        title("\"Fix the parser\".").as_deref(),
        Some("Fix the parser")
    );
    assert_eq!(
        title("Title: Sort receipts").as_deref(),
        Some("Sort receipts")
    );
    assert_eq!(
        title("`Speed up the bench`").as_deref(),
        Some("Speed up the bench")
    );
    assert_eq!(title("  \n"), None);
}

#[test]
fn a_rambling_answer_is_cut_at_a_word() {
    let answer = "Rewrite the session manager so that every Harness resumes the same way";

    let cut = title(answer).unwrap();

    assert_eq!(cut, "Rewrite the session manager so that");
}
