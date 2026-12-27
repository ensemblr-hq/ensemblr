//! Reading a pickup block and the scope it needs (ADR 0275).

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::settings;
use ensemblr_core::{DiagnosticCode, ValueKind};

use super::{at, automation, found, wrong};

/// A pickup block `a` of `every`, then `rest`.
fn pickup_block(rest: &str) -> String {
    format!("[automations.a]\nevery = \"5m\"\n{rest}")
}

/// What [`found`] holds for the block `a` when it lacks `key`.
fn missing(key: &str) -> (String, DiagnosticCode) {
    at(
        "$.automations.a",
        DiagnosticCode::MissingRequired {
            key: key.to_owned(),
        },
    )
}

#[test]
fn a_pickup_block_is_read_with_its_marker_prompt_and_limit() {
    let text = pickup_block("issues = \" Ready for agent \"\nprompt = \"/maintain\\n\"\n");

    assert_eq!(found(&text), []);
    assert_eq!(
        automation(&text, "a").unwrap().action,
        Action::Pickup {
            issues: "Ready for agent".to_owned(),
            prompt: "/maintain".to_owned(),
            max_active: PickupLimit::DEFAULT,
            batch: false,
        }
    );
}

#[test]
fn a_pickup_limit_is_from_one_to_ten_or_the_block_is_dropped() {
    let block = |max: &str| {
        pickup_block(&format!(
            "issues = \"r\"\nprompt = \"p\"\nmax_active = {max}\n"
        ))
    };
    for limit in [1, 10] {
        let text = block(&limit.to_string());
        assert!(matches!(
            automation(&text, "a").unwrap().action,
            Action::Pickup { max_active, .. } if max_active.get() == limit
        ));
    }
    for limit in ["0", "11", "-1", "300"] {
        let text = block(limit);
        assert_eq!(
            found(&text),
            [at(
                "$.automations.a.max_active",
                DiagnosticCode::OutOfRange {
                    min: 1.into(),
                    max: 10.into()
                }
            )],
            "{limit}"
        );
        assert!(automation(&text, "a").is_none(), "{limit}");
    }
    let text = block("\"2\"");
    assert_eq!(
        found(&text),
        [wrong("$.automations.a.max_active", ValueKind::Number)]
    );
    assert!(automation(&text, "a").is_none());
}

#[test]
fn a_pickup_batches_only_when_told_and_is_dropped_for_anything_but_a_boolean() {
    let block = |batch: &str| {
        pickup_block(&format!(
            "issues = \"r\"\nprompt = \"p\"\nbatch = {batch}\n"
        ))
    };
    for told in [true, false] {
        let text = block(&told.to_string());
        assert_eq!(found(&text), []);
        assert!(matches!(
            automation(&text, "a").unwrap().action,
            Action::Pickup { batch, .. } if batch == told
        ));
    }
    for wrongly in ["1", "\"true\"", "[true]"] {
        let text = block(wrongly);
        assert_eq!(
            found(&text),
            [wrong("$.automations.a.batch", ValueKind::Boolean)],
            "{wrongly}"
        );
        assert!(automation(&text, "a").is_none(), "{wrongly}");
    }
}

#[test]
fn a_block_of_both_kinds_is_an_error_and_is_dropped() {
    for rest in [
        "command = \"x\"\nissues = \"r\"\nprompt = \"p\"\n",
        "command = \"x\"\nmax_active = 2\n",
        "command = \"x\"\nbatch = true\n",
        "issues = \"r\"\nprompt = \"p\"\ntimeout = \"5m\"\n",
    ] {
        let text = pickup_block(rest);
        assert_eq!(
            found(&text),
            [at("$.automations.a", DiagnosticCode::InvalidValue)],
            "{rest}"
        );
        assert!(automation(&text, "a").is_none(), "{rest}");
    }
}

#[test]
fn a_pickup_needs_both_its_marker_and_its_prompt_and_neither_blank() {
    let both = vec![missing("issues"), missing("prompt")];
    for (rest, expected) in [
        ("issues = \"r\"\n", vec![missing("prompt")]),
        ("prompt = \"p\"\n", vec![missing("issues")]),
        ("max_active = 2\n", both.clone()),
        (
            "max_active = 0\n",
            [
                vec![at(
                    "$.automations.a.max_active",
                    DiagnosticCode::OutOfRange {
                        min: 1.into(),
                        max: 10.into(),
                    },
                )],
                both,
            ]
            .concat(),
        ),
        (
            "issues = \"  \"\nprompt = \"p\"\n",
            vec![at("$.automations.a.issues", DiagnosticCode::EmptyValue)],
        ),
        (
            "issues = \"r\"\nprompt = \"\"\n",
            vec![at("$.automations.a.prompt", DiagnosticCode::EmptyValue)],
        ),
    ] {
        let text = pickup_block(rest);
        assert_eq!(found(&text), expected, "{rest}");
        assert!(automation(&text, "a").is_none(), "{rest}");
    }
    let text = "[automations.a]\nmax_active = 2\n";
    assert_eq!(
        found(text),
        [missing("issues"), missing("prompt"), missing("every")]
    );
}

#[test]
fn a_goal_command_is_no_pickup_prompt() {
    let block = |marker: &str, prompt: &str| {
        pickup_block(&format!("issues = \"{marker}\"\nprompt = \"{prompt}\"\n"))
    };
    for prompt in ["/goal", "/goal fix it", "  /goal\\t", "/goal\\nfix it"] {
        let text = block("r", prompt);
        assert_eq!(
            found(&text),
            [at("$.automations.a.prompt", DiagnosticCode::InvalidValue)],
            "{prompt:?}"
        );
        assert!(automation(&text, "a").is_none(), "{prompt:?}");
    }
    for (marker, prompt) in [("r", "/goals fix"), ("r", "say /goal"), ("/goal", "/go")] {
        let text = block(marker, prompt);
        assert_eq!(found(&text), [], "{marker} {prompt}");
        assert!(automation(&text, "a").is_some(), "{marker} {prompt}");
    }
}

#[test]
fn linear_teams_and_projects_are_read_side_by_side() {
    let parsed = settings::parse("[linear]\nteams = [\"WEB\"]\nprojects = [\"Site\"]\n");

    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.settings.linear_teams, Some(vec!["WEB".to_owned()]));
    assert_eq!(
        parsed.settings.linear_projects,
        Some(vec!["Site".to_owned()])
    );
}
