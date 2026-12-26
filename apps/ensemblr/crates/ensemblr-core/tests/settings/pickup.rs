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
fn a_block_of_both_kinds_is_an_error_and_is_dropped() {
    for rest in [
        "command = \"x\"\nissues = \"r\"\nprompt = \"p\"\n",
        "command = \"x\"\nmax_active = 2\n",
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
    for (rest, expected) in [
        ("issues = \"r\"\n", missing("prompt")),
        ("prompt = \"p\"\n", missing("issues")),
        ("max_active = 2\n", missing("command")),
        (
            "issues = \"  \"\nprompt = \"p\"\n",
            at("$.automations.a.issues", DiagnosticCode::EmptyValue),
        ),
        (
            "issues = \"r\"\nprompt = \"\"\n",
            at("$.automations.a.prompt", DiagnosticCode::EmptyValue),
        ),
    ] {
        let text = pickup_block(rest);
        assert_eq!(found(&text), [expected], "{rest}");
        assert!(automation(&text, "a").is_none(), "{rest}");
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
