use concierge_client::{HarnessModels, ModelOption};
use concierge_core::{Harness, ThinkingLevel};

use super::{Facts, picker_data};
use crate::model::harness::ModelLists;

fn model(value: &str, name: &str, levels: Option<&[ThinkingLevel]>) -> ModelOption {
    ModelOption {
        value: value.to_owned(),
        display_name: name.to_owned(),
        description: String::new(),
        thinking_levels: levels.map(<[ThinkingLevel]>::to_vec),
        is_default: false,
        default_level: levels.and(Some(ThinkingLevel::High)),
    }
}

const LADDER: &[ThinkingLevel] = &[ThinkingLevel::Low, ThinkingLevel::High, ThinkingLevel::Max];

fn lists() -> ModelLists {
    ModelLists {
        starred: vec!["codex/gpt-6".to_owned()],
        harnesses: vec![
            HarnessModels {
                harness: Harness::ClaudeCode,
                models: vec![model("opus", "Opus 5.5", Some(LADDER))],
            },
            HarnessModels {
                harness: Harness::Codex,
                models: vec![model("gpt-6", "GPT-6", Some(LADDER))],
            },
            HarnessModels {
                harness: Harness::Pi,
                models: vec![model("google/gemini-3-pro", "Gemini 3 Pro", None)],
            },
        ],
    }
}

fn facts<'a>(offered: &'a [ModelOption], lists: &'a ModelLists, can_change: bool) -> Facts<'a> {
    Facts {
        harness: Harness::ClaudeCode,
        can_change,
        offered,
        model: Some("sonnet"),
        level: Some(ThinkingLevel::Max),
        lists,
        footer: Vec::new(),
    }
}

#[test]
fn the_tasks_own_harness_lists_what_its_claude_offered() {
    let offered = vec![
        model("opus", "Opus 5.5", Some(LADDER)),
        model("sonnet", "Sonnet 5.5", Some(LADDER)),
    ];
    let lists = lists();
    let (data, choices) = picker_data(&facts(&offered, &lists, true));

    let names: Vec<&str> = data
        .models
        .iter()
        .map(|model| model.name.as_ref())
        .collect();
    assert_eq!(names, ["Opus 5.5", "Sonnet 5.5", "GPT-6", "Gemini 3 Pro"]);
    assert_eq!(choices[2].harness, Harness::Codex);
    assert_eq!(data.current, Some(1));
    assert_eq!(data.current_level, Some(2), "Max, the Task's level");
    assert_eq!(data.models[0].key.as_ref(), "claude-code/opus");
    assert_eq!(data.models[3].detail.as_deref(), Some("google"));
    assert!(data.models[1].levels[1].default, "High is the default");
    assert_eq!(data.starred, ["codex/gpt-6"]);
}

#[test]
fn after_the_first_message_other_harnesses_are_held_with_the_reason() {
    let lists = lists();
    let (data, _) = picker_data(&facts(&[], &lists, false));

    assert!(data.harnesses[0].held.is_none());
    assert_eq!(
        data.harnesses[1].held.as_deref(),
        Some("Start a new Task to use Codex")
    );
}

#[test]
fn before_the_daemon_lists_harnesses_the_tasks_own_is_shown() {
    let empty = ModelLists::default();
    let (data, choices) = picker_data(&facts(&[], &empty, true));

    assert_eq!(data.harnesses.len(), 1);
    assert_eq!(data.harnesses[0].name.as_ref(), "Claude Code");
    assert_eq!(choices, []);
    assert_eq!(
        data.empty.as_deref(),
        Some("The models show up once Claude has started.")
    );
}

#[test]
fn every_harness_has_a_mark_the_app_bundles() {
    use gpui::AssetSource as _;

    for harness in concierge_core::Harness::ALL {
        let path = mark(harness).path();
        assert!(
            crate::ui::assets::Assets.load(path).unwrap().is_some(),
            "{path}"
        );
    }
}
