use serde_json::{Value, json};

use super::{DECLINED, QuestionRequest, Reply, ReplyError};
use crate::permission::{PermissionDecision, PermissionRequestId};

fn input() -> Value {
    json!({
        "questions": [
            {
                "question": "How should I format the output?",
                "header": "Format",
                "multiSelect": false,
                "options": [
                    {"label": "Summary (Recommended)", "description": "Brief overview", "preview": "# Summary\n- one"},
                    {"label": "Detailed", "description": "Full explanation"}
                ]
            },
            {
                "question": "Which sections should I include?",
                "header": "Sections",
                "multiSelect": true,
                "options": [
                    {"label": "Introduction", "description": "Opening context"},
                    {"label": "Conclusion", "description": "Final summary"}
                ]
            }
        ],
        "metadata": {"source": "test"}
    })
}

fn request() -> QuestionRequest {
    QuestionRequest::read(
        PermissionRequestId::new("perm-1".to_owned()),
        &input(),
        Some("toolu_1".to_owned()),
    )
    .unwrap()
}

fn picked(labels: &[&str]) -> Reply {
    Reply {
        picked: labels.iter().map(|label| (*label).to_owned()).collect(),
        ..Reply::default()
    }
}

fn updated_input(decision: PermissionDecision) -> Value {
    match decision {
        PermissionDecision::Allow {
            updated_input: Some(input),
        } => input,
        other => panic!("expected an allow with input, got {other:?}"),
    }
}

#[test]
fn an_ask_user_question_call_is_read_into_its_questions() {
    let request = request();
    assert_eq!(request.questions.len(), 2);
    let first = &request.questions[0];
    assert_eq!(first.header, "Format");
    assert!(!first.multi_select);
    assert_eq!(first.options[0].label, "Summary (Recommended)");
    assert_eq!(
        first.options[0].preview.as_deref(),
        Some("# Summary\n- one")
    );
    assert_eq!(first.options[1].preview, None);
    assert!(request.questions[1].multi_select);
    assert_eq!(request.tool_use_id.as_deref(), Some("toolu_1"));
}

#[test]
fn a_call_without_readable_questions_is_not_a_question() {
    let id = || PermissionRequestId::new("perm-1".to_owned());
    for input in [
        json!({}),
        json!({"questions": []}),
        json!({"questions": "which?"}),
        json!({"questions": [{"header": "No text"}]}),
        json!("not an object"),
    ] {
        assert_eq!(QuestionRequest::read(id(), &input, None), None, "{input}");
    }
}

#[test]
fn answers_repeat_the_input_and_add_the_labels_keyed_by_question() {
    let answers = request()
        .answer(&[
            picked(&["Summary (Recommended)"]),
            picked(&["Conclusion", "Introduction"]),
        ])
        .unwrap();
    assert_eq!(
        answers.answers,
        [
            Some("Summary (Recommended)".to_owned()),
            Some("Introduction, Conclusion".to_owned()),
        ]
    );
    let mut expected = input();
    expected["answers"] = json!({
        "How should I format the output?": "Summary (Recommended)",
        "Which sections should I include?": "Introduction, Conclusion",
    });
    expected["annotations"] = json!({
        "How should I format the output?": {"preview": "# Summary\n- one"},
    });
    assert_eq!(updated_input(answers.decision), expected);
}

#[test]
fn text_under_other_is_the_answer_and_joins_picked_labels_in_a_multi_select() {
    let answers = request()
        .answer(&[
            Reply {
                other: Some("  A table  ".to_owned()),
                ..Reply::default()
            },
            Reply {
                picked: vec!["Introduction".to_owned()],
                other: Some("Appendix".to_owned()),
                notes: None,
            },
        ])
        .unwrap();
    let input = updated_input(answers.decision);
    assert_eq!(
        input["answers"],
        json!({
            "How should I format the output?": "A table",
            "Which sections should I include?": "Introduction, Appendix",
        })
    );
    assert_eq!(input.get("annotations"), None);
}

#[test]
fn notes_go_into_the_annotations_and_an_empty_reply_leaves_its_question_out() {
    let answers = request()
        .answer(&[
            Reply {
                notes: Some("Keep it short".to_owned()),
                ..Reply::default()
            },
            Reply {
                picked: Vec::new(),
                other: Some("   ".to_owned()),
                notes: Some(" ".to_owned()),
            },
        ])
        .unwrap();
    assert_eq!(answers.answers, [None, None]);
    let input = updated_input(answers.decision);
    assert_eq!(input["answers"], json!({}));
    assert_eq!(
        input["annotations"],
        json!({"How should I format the output?": {"notes": "Keep it short"}})
    );
}

#[test]
fn replies_that_dont_fit_their_questions_are_refused() {
    let request = request();
    assert_eq!(
        request.answer(&[picked(&["Summary (Recommended)"])]),
        Err(ReplyError::Count {
            expected: 2,
            given: 1
        })
    );
    assert_eq!(
        request.answer(&[picked(&["Short"]), Reply::default()]),
        Err(ReplyError::UnknownOption {
            question: "How should I format the output?".to_owned(),
            label: "Short".to_owned(),
        })
    );
    let both = Reply {
        picked: vec!["Detailed".to_owned()],
        other: Some("Mine".to_owned()),
        notes: None,
    };
    assert_eq!(
        request.answer(&[both, Reply::default()]),
        Err(ReplyError::OneAnswer {
            question: "How should I format the output?".to_owned(),
        })
    );
    assert!(matches!(
        request.answer(&[
            picked(&["Summary (Recommended)", "Detailed"]),
            Reply::default()
        ]),
        Err(ReplyError::OneAnswer { .. })
    ));
}

#[test]
fn declining_denies_the_call_with_a_clear_message_and_lets_the_turn_go_on() {
    assert_eq!(
        request().decline(),
        PermissionDecision::Deny {
            message: DECLINED.to_owned(),
            interrupt: false,
        }
    );
}
