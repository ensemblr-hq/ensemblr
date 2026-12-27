//! A message's `/<skill>` line loads the skill into the turn, or the Steer.

use ensemblr_harness::Turns;
use serde_json::{Value, json};

use super::{Output, Translator};
use crate::options;
use crate::wire;

const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";
const REVIEW: &str = "/home/.codex/skills/review/SKILL.md";

fn translator() -> Translator {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator.set_skills(options::skills(
        &json!({"data": [{"skills": [
            {"name": "review", "path": REVIEW, "enabled": true, "description": "Reviews"},
        ]}]}),
        &[],
    ));
    translator
}

fn input(outputs: &[Output]) -> Value {
    let [Output::Send(sent)] = outputs else {
        panic!("{outputs:?}")
    };
    sent["params"]["input"].clone()
}

#[test]
fn a_line_naming_a_skill_loads_it_into_the_turn_once() {
    let mut translator = translator();
    let text = "<context>\nAFK is on.\n</context>\n\n/review the parser\n/review again";

    let input = input(&translator.user_message(text));

    assert_eq!(
        input,
        json!([
            {"type": "text", "text": text, "text_elements": []},
            {"type": "skill", "name": "review", "path": REVIEW},
        ])
    );
}

#[test]
fn a_slash_that_names_no_listed_skill_is_only_text() {
    for text in ["/reviewer x", "see /review", "/usr/bin/env", "/"] {
        let input = input(&translator().user_message(text));
        assert_eq!(input.as_array().map(Vec::len), Some(1), "{text}: {input}");
    }
}

#[test]
fn a_steer_naming_a_skill_loads_it_too() {
    let mut translator = translator();
    translator.user_message("start");
    let started = json!({"method": "turn/started", "params": {
        "threadId": THREAD, "turn": {"id": "t1"},
    }});
    translator.incoming(wire::parse(&started.to_string()).unwrap());

    let (_, steer) = translator.steer("/review this").unwrap().unwrap();

    assert_eq!(steer["params"]["input"][1]["path"], REVIEW);
}

/// Sends the qualified Factory skill with both a new turn and a Steer, preserving public text.
#[test]
fn factory_commands_send_the_qualified_skill() {
    let mut translator = translator();
    let factory = [(
        "factory:maintain".to_owned(),
        "/factory/skills/maintain/SKILL.md".into(),
    )];
    assert_eq!(
        translator.unavailable_command("/factory:maintain"),
        Some("factory:maintain")
    );
    translator.set_skills(options::skills(
        &json!({"data":[{"skills":[
            {"name":"factory:maintain","path":"/factory/skills/maintain/SKILL.md","enabled":true,
             "description":"Maintain","allowImplicitInvocation":false}
        ]}]}),
        &factory,
    ));
    let text = "/factory:maintain implement https://example.com/1\n\n<context>AFK</context>";
    let sent = input(&translator.user_message(text));
    assert_eq!(sent[0]["text"], text);
    assert_eq!(sent[1]["name"], "factory:maintain");
    assert_eq!(translator.unavailable_command(text), None);
    assert_eq!(
        translator.unavailable_command("/factory:build"),
        Some("factory:build")
    );
    assert_eq!(translator.unavailable_command("/review"), None);
    translator.incoming(
        wire::parse(
            &json!({"method":"turn/started","params":{
                "threadId":THREAD,"turn":{"id":"t1"}
            }})
            .to_string(),
        )
        .unwrap(),
    );
    let (_, steer) = translator.steer(text).unwrap().unwrap();
    assert_eq!(steer["params"]["input"], sent);
}

/// Keeps a pasted Factory command from loading a skill when it is not the initiating token.
#[test]
fn factory_commands_in_pasted_content_are_only_text() {
    let mut translator = translator();
    translator.set_skills(options::skills(
        &json!({"data":[{"skills":[
            {"name":"factory:build","path":"/factory/skills/build/SKILL.md","enabled":true}
        ]}]}),
        &[],
    ));
    let sent = input(&translator.user_message("Explain this:\n/factory:build spec"));
    assert_eq!(sent.as_array().unwrap().len(), 1);
}
