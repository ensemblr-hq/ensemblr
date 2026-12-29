use ensemblr_core::automation::state::AutomationState;

use super::*;
use crate::model::automations::testing::{command, declared, list, name, pickup, view};

#[test]
fn a_goal_command_is_a_problem_of_its_own() {
    let problem = |prompt: &str| {
        let draft = Draft {
            prompt: prompt.to_owned(),
            ..Draft::new(Kind::Pickup)
        };
        draft.problem(Field::Prompt, &BTreeSet::new())
    };

    assert_eq!(problem("/goal ship it"), Some(Problem::Goal));
    assert_eq!(problem("  "), Some(Problem::Prompt));
    assert_eq!(problem("/goals"), None);
}

#[test]
fn only_a_change_of_what_is_on_turns_it_off() {
    let block = pickup("Ready", "/go", "15m");
    let on = declared("build", &block, AutomationState::On);
    let off = declared("build", &block, AutomationState::Off);
    let draft = |marker: &str, prompt: &str, every: &str| Draft {
        marker: marker.to_owned(),
        prompt: prompt.to_owned(),
        every: every.to_owned(),
        ..Draft::of(name("build"), &block)
    };

    assert!(turns_off(&draft("Ready", "/go fast", "15m"), Some(&on)));
    assert!(!turns_off(&draft(" Ready ", "/go", "1h"), Some(&on)));
    assert!(!turns_off(&draft("Ready", "/go fast", "15m"), Some(&off)));
    assert!(!turns_off(&draft("Ready", "/go fast", "15m"), None));
}

#[test]
fn a_changed_command_turns_off_and_a_changed_interval_does_not() {
    let block = command("just audit", "24h");
    let on = declared("audit", &block, AutomationState::On);
    let draft = |text: &str, every: &str| Draft {
        command: text.to_owned(),
        every: every.to_owned(),
        ..Draft::of(name("audit"), &block)
    };

    assert!(turns_off(&draft("just audit -v", "24h"), Some(&on)));
    assert!(!turns_off(&draft(" just audit ", "1h"), Some(&on)));
}

#[test]
fn the_form_and_the_parser_refuse_the_same_pickup_texts() {
    let taken = BTreeSet::new();
    let cases: &[(&str, &str, &str, &str, &str)] = &[
        ("build", "Ready", "/go", "15m", ""),
        ("build", "  ", "/go", "15m", ""),
        ("build", "Ready", "\n", "15m", ""),
        ("build", "Ready", "/go", "59s", ""),
        ("build", "Ready", "/go", "0m", ""),
        ("build", "Ready", "/go", "1d", ""),
        ("build", "Ready", "/go", "15m", "0"),
        ("build", "Ready", "/go", "15m", "11"),
        ("build", "Ready", "/go", "15m", "10"),
        ("-bad name-", "Ready", "/go", "15m", ""),
    ];
    for (text, marker, prompt, every, at_most) in cases {
        let draft = Draft {
            name: (*text).to_owned(),
            marker: (*marker).to_owned(),
            prompt: (*prompt).to_owned(),
            every: (*every).to_owned(),
            at_most: (*at_most).to_owned(),
            ..Draft::new(Kind::Pickup)
        };
        let limit = if at_most.is_empty() {
            String::new()
        } else {
            format!("max_active = {at_most}\n")
        };
        let toml = format!(
            "[automations.\"{text}\"]\nissues = {marker:?}\nprompt = {prompt:?}\nevery = \"{every}\"\n{limit}"
        );
        assert_eq!(draft.built(&taken).is_some(), kept(&toml), "{toml}");
    }
}

#[test]
fn the_form_and_the_parser_refuse_the_same_command_texts() {
    let taken = BTreeSet::new();
    let cases: &[(&str, &str, &str)] = &[
        ("just audit", "24h", "10m"),
        ("  ", "24h", "10m"),
        ("just audit", "59s", "10m"),
        ("just audit", "24h", "soon"),
    ];
    for (text, every, timeout) in cases {
        let draft = Draft {
            name: "audit".to_owned(),
            command: (*text).to_owned(),
            every: (*every).to_owned(),
            timeout: (*timeout).to_owned(),
            ..Draft::new(Kind::Command)
        };
        let toml = format!(
            "[automations.\"audit\"]\ncommand = {text:?}\nevery = \"{every}\"\ntimeout = \"{timeout}\"\n"
        );
        assert_eq!(draft.built(&taken).is_some(), kept(&toml), "{toml}");
    }
}

/// Whether the settings parser keeps the block `toml` declares.
fn kept(toml: &str) -> bool {
    let parsed = ensemblr_core::settings::parse(toml);
    !parsed.settings.automations.is_empty() && parsed.diagnostics.is_empty()
}

#[test]
fn each_field_says_its_own_problem() {
    let draft = Draft {
        every: "30s".to_owned(),
        at_most: "many".to_owned(),
        timeout: "later".to_owned(),
        ..Draft::new(Kind::Pickup)
    };
    let taken = BTreeSet::new();

    assert_eq!(draft.problem(Field::Name, &taken), Some(Problem::Name));
    assert_eq!(draft.problem(Field::Marker, &taken), Some(Problem::Marker));
    assert_eq!(draft.problem(Field::Prompt, &taken), Some(Problem::Prompt));
    assert_eq!(
        draft.problem(Field::Command, &taken),
        Some(Problem::Command)
    );
    assert_eq!(
        draft.problem(Field::Timeout, &taken),
        Some(Problem::Timeout)
    );
    assert_eq!(
        draft.problem(Field::Every, &taken),
        Some(Problem::EveryShort)
    );
    assert_eq!(draft.problem(Field::AtMost, &taken), Some(Problem::AtMost));
}

#[test]
fn a_name_taken_by_a_command_is_refused() {
    let held = list(
        vec![view("audit", "just audit", AutomationState::Off)],
        false,
    );
    let file = BTreeMap::from([(name("build"), pickup("Ready", "/go", "15m"))]);
    let taken = taken_names(
        Some(&held),
        &file,
        ["$.automations.broken.every", "$.scripts.run"],
        None,
    );
    let draft = |text: &str| Draft {
        name: text.to_owned(),
        ..Draft::new(Kind::Pickup)
    };

    for text in ["audit", "build", "broken"] {
        assert_eq!(
            draft(text).problem(Field::Name, &taken),
            Some(Problem::NameTaken),
            "{text}"
        );
    }
    assert_eq!(draft("fresh").problem(Field::Name, &taken), None);
    let editing = taken_names(Some(&held), &file, [], Some(name("build")));
    assert!(!editing.contains("build"));
}

#[test]
fn an_edit_form_round_trips_the_block_it_opened() {
    for block in [pickup("Ready", "/go", "1h"), command("just audit", "24h")] {
        let draft = Draft::of(name("build"), &block);

        assert_eq!(draft.at_most, "", "the default is an empty field");
        assert_eq!(draft.built(&BTreeSet::new()), Some((name("build"), block)));
    }
}

#[test]
fn a_change_applies_only_to_the_blocks_it_was_made_against() {
    let base = pickup("Ready", "/go", "15m");
    let newer = pickup("Ready", "/go fast", "15m");
    let file = BTreeMap::from([(name("build"), base.clone())]);
    let edit = |expected: Option<Automation>| Change {
        name: name("build"),
        block: Some(newer.clone()),
        expected,
    };

    let next = edit(Some(base.clone())).applied(&file);
    assert_eq!(next, Some(BTreeMap::from([(name("build"), newer.clone())])));
    assert_eq!(edit(None).applied(&file), None, "an Add of a taken name");
    let remove = Change {
        name: name("build"),
        block: None,
        expected: Some(base),
    };
    assert_eq!(remove.applied(&file), Some(BTreeMap::new()));
}

#[test]
fn a_text_nobody_touched_is_written_byte_for_byte() {
    let text = "cd web\r\njust audit\n";
    let block = command(text, "24h");
    let shown = |command: &str| Draft {
        command: command.to_owned(),
        ..Draft::of(name("audit"), &block)
    };
    let written = |draft: Draft| {
        let (_, built) = draft.built(&BTreeSet::new()).expect("a block");
        built
    };

    assert_eq!(written(shown("cd web\njust audit\n")), block);
    assert_eq!(
        written(shown("cd web\njust all\n")),
        command("cd web\njust all", "24h")
    );
    let on = declared("audit", &block, AutomationState::On);
    assert!(!turns_off(&shown("cd web\njust audit\n"), Some(&on)));
}
