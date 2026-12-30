//! The wire, pinned: each op's arguments and result as JSON, byte for byte
//! the names both daemons send and read.

use serde_json::{Value, json};

use super::{
    ACK_TIMEOUT_MS, APPROVE_SETTINGS, Ack, AnswerError, ApproveConciergeSettings, Approved,
    CONCIERGE_LEASE_MS, ConciergeMessage, EnsemblrProject, LIST_MEMORIES, LIST_PROJECTS,
    ListConciergeProjects, ListSharedMemories, MINT, MintConciergeToken, Minted, PROJECTS_MAX,
    Projects, RELEASE, RENEW, ReleaseConciergeToken, Released, RenewConciergeToken, Renewed,
    SETTINGS_PERMIT_MS, Sender, SharedMemories, TAKE, TITLE_MAX, TakeConciergeMessages, Taken,
    answer, fit_title, invoke_body,
};

const PROJECT: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71";
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn project(id: &str, name: &str) -> EnsemblrProject {
    EnsemblrProject {
        origin: None,
        project_id: id.to_owned(),
        name: name.to_owned(),
        checkout: None,
        workspaces: None,
    }
}

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn round_trip<T>(value: &T, wire: &Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_value(value).ok().as_ref(), Some(wire));
    assert_eq!(
        serde_json::from_value::<T>(wire.clone()).ok().as_ref(),
        Some(value)
    );
}

#[test]
fn mint_carries_the_task_its_title_and_its_projects_and_answers_a_token() {
    let mint = MintConciergeToken::new(
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70",
        " Weekly\ntriage ",
        vec![PROJECT.to_owned()],
    );
    round_trip(
        &mint,
        &json!({"task": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70", "title": "Weekly triage", "projects": [PROJECT]}),
    );
    assert_eq!(mint.check(), Ok(()));
    assert_eq!(
        invoke_body(MINT, &mint),
        json!({"op": "mintConciergeToken", "args": {"task": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70", "title": "Weekly triage", "projects": [PROJECT]}})
    );
    let minted = Minted {
        token: TOKEN.to_owned(),
        projects: vec![project(PROJECT, "api")],
    };
    round_trip(
        &minted,
        &json!({"token": TOKEN, "projects": [{"projectId": PROJECT, "name": "api"}]}),
    );
    assert!(!format!("{minted:?}").contains(TOKEN));
}

/// Verifies a minted project names its checkout and its workspaces directory.
#[test]
fn a_minted_project_names_its_checkout_and_its_workspaces_directory() {
    let minted = Minted {
        token: TOKEN.to_owned(),
        projects: vec![EnsemblrProject {
            origin: None,
            checkout: Some("/home/u/Ensemblr/repos/api".into()),
            workspaces: Some("/home/u/Ensemblr/workspaces/api".into()),
            ..project(PROJECT, "api")
        }],
    };
    round_trip(
        &minted,
        &json!({"token": TOKEN, "projects": [{
            "projectId": PROJECT,
            "name": "api",
            "checkout": "/home/u/Ensemblr/repos/api",
            "workspaces": "/home/u/Ensemblr/workspaces/api",
        }]}),
    );
}

#[test]
fn a_mint_names_one_to_sixty_four_projects_by_their_ids() {
    let mint = |projects: Vec<String>| MintConciergeToken::new("t", "x", projects);
    assert!(mint(vec![PROJECT.to_owned()]).check().is_ok());
    let most = (0..PROJECTS_MAX)
        .map(|index| format!("p-{index}"))
        .collect();
    assert!(mint(most).check().is_ok());
    assert!(mint(Vec::new()).check().is_err());
    let too_many = (0..=PROJECTS_MAX)
        .map(|index| format!("p-{index}"))
        .collect();
    assert!(mint(too_many).check().is_err());
    for id in ["", "a b", "a/b", &"a".repeat(65)] {
        assert!(mint(vec![id.to_owned()]).check().is_err(), "{id}");
    }
    let missing = serde_json::from_value::<MintConciergeToken>(json!({"task": "a", "title": ""}));
    assert!(missing.is_err(), "a mint names its projects");
}

#[test]
fn list_projects_takes_nothing_and_answers_ids_and_names() {
    assert_eq!(LIST_PROJECTS, "listConciergeProjects");
    round_trip(&ListConciergeProjects {}, &json!({}));
    assert!(serde_json::from_value::<ListConciergeProjects>(json!({"all": true})).is_err());
    assert_eq!(
        invoke_body(LIST_PROJECTS, &ListConciergeProjects {}),
        json!({"op": "listConciergeProjects", "args": {}})
    );
    round_trip(
        &Projects {
            projects: vec![project(PROJECT, "api")],
        },
        &json!({"projects": [{"projectId": PROJECT, "name": "api"}]}),
    );
}

#[test]
fn a_mint_outside_the_limits_is_refused() {
    let mint = |task: &str, title: &str| MintConciergeToken {
        task: task.to_owned(),
        title: title.to_owned(),
        projects: vec![PROJECT.to_owned()],
    };
    assert!(mint("a", "").check().is_ok());
    assert!(mint(&"a".repeat(64), "").check().is_ok());
    for task in ["", "a b", "a/b", "ä", &"a".repeat(65)] {
        assert!(mint(task, "x").check().is_err(), "{task}");
    }
    for title in [" x", "x\ny", &"x".repeat(TITLE_MAX + 1)] {
        assert!(mint("a", title).check().is_err(), "{title}");
    }
    let refused = serde_json::from_value::<MintConciergeToken>(
        json!({"task": "a", "title": "", "projects": [PROJECT], "model": "x"}),
    );
    assert!(refused.is_err());
}

#[test]
fn release_carries_the_token_and_answers_whether_it_was_live() {
    let release = ReleaseConciergeToken {
        token: TOKEN.to_owned(),
    };
    round_trip(&release, &json!({"token": TOKEN}));
    assert_eq!(release.check(), Ok(()));
    assert!(!format!("{release:?}").contains(TOKEN));
    let short = ReleaseConciergeToken {
        token: "abc".to_owned(),
    };
    assert!(short.check().is_err());
    assert_eq!(RELEASE, "releaseConciergeToken");
    round_trip(&Released { released: false }, &json!({"released": false}));
}

#[test]
fn approval_and_renewal_carry_a_redacted_task_token() {
    let input = json!({"general": {"desktopNotifications": false}});
    let approve = ApproveConciergeSettings {
        token: TOKEN.to_owned(),
        input: input.clone(),
    };
    round_trip(&approve, &json!({"token": TOKEN, "input": input}));
    assert_eq!(approve.check(), Ok(()));
    assert_eq!(
        invoke_body(APPROVE_SETTINGS, &approve),
        json!({"op": "approveConciergeSettings", "args": {"token": TOKEN, "input": {"general": {"desktopNotifications": false}}}})
    );
    assert!(!format!("{approve:?}").contains(TOKEN));
    assert!(
        ApproveConciergeSettings {
            token: TOKEN.to_owned(),
            input: json!(null),
        }
        .check()
        .is_err()
    );
    round_trip(&Approved { approved: true }, &json!({"approved": true}));

    let renew = RenewConciergeToken {
        token: TOKEN.to_owned(),
    };
    round_trip(&renew, &json!({"token": TOKEN}));
    assert_eq!(renew.check(), Ok(()));
    assert_eq!(
        invoke_body(RENEW, &renew),
        json!({"op": "renewConciergeToken", "args": {"token": TOKEN}})
    );
    assert!(!format!("{renew:?}").contains(TOKEN));
    round_trip(&Renewed { renewed: true }, &json!({"renewed": true}));
    assert_eq!(CONCIERGE_LEASE_MS, 120_000);
    assert_eq!(SETTINGS_PERMIT_MS, 120_000);
    const { assert!(SETTINGS_PERMIT_MS >= ACK_TIMEOUT_MS) };
}

#[test]
fn take_waits_acknowledges_and_answers_messages_with_their_sender() {
    let take = TakeConciergeMessages {
        wait_ms: Some(25_000),
        acks: vec![
            Ack {
                id: "m1".to_owned(),
                delivered: true,
                reason: None,
            },
            Ack {
                id: "m2".to_owned(),
                delivered: false,
                reason: Some("The Task is archived.".to_owned()),
            },
        ],
    };
    round_trip(
        &take,
        &json!({"waitMs": 25000, "acks": [
            {"id": "m1", "delivered": true},
            {"id": "m2", "delivered": false, "reason": "The Task is archived."}
        ]}),
    );
    assert_eq!(take.check(), Ok(()));
    assert_eq!(TAKE, "takeConciergeMessages");
    round_trip(&TakeConciergeMessages::default(), &json!({}));
    assert_eq!(TakeConciergeMessages::default().wait_ms(), 25_000);

    let taken = Taken {
        messages: vec![ConciergeMessage {
            id: "m3".to_owned(),
            task: Some("t-1".to_owned()),
            task_only: false,
            automatic: false,
            reason: "blocked".to_owned(),
            message: "The rate limiter needs a decision.".to_owned(),
            sender: Sender {
                workspace_id: "w".to_owned(),
                workspace_name: "Rate limit headers".to_owned(),
                project_id: "p".to_owned(),
                project_name: "api".to_owned(),
                session_id: Some("s".to_owned()),
                session_title: Some("Retry budget".to_owned()),
            },
        }],
        confirming_tasks: Vec::new(),
    };
    round_trip(
        &taken,
        &json!({"messages": [{
            "id": "m3",
            "task": "t-1",
            "reason": "blocked",
            "message": "The rate limiter needs a decision.",
            "sender": {
                "workspaceId": "w",
                "workspaceName": "Rate limit headers",
                "projectId": "p",
                "projectName": "api",
                "sessionId": "s",
                "sessionTitle": "Retry budget"
            }
        }]}),
    );
}

#[test]
fn a_message_from_no_concierge_task_names_none() {
    let wire = json!({
        "id": "m4",
        "reason": "done",
        "message": "Merged.",
        "sender": {"workspaceId": "w", "workspaceName": "n", "projectId": "p", "projectName": "api"}
    });
    let message = serde_json::from_value::<ConciergeMessage>(wire.clone());
    assert!(message.as_ref().is_ok_and(|message| message.task.is_none()));
    assert_eq!(
        message.ok().and_then(|m| serde_json::to_value(m).ok()),
        Some(wire)
    );
}

#[test]
fn a_take_outside_the_limits_is_refused() {
    let take = |wait_ms, acks: usize, reason: usize| TakeConciergeMessages {
        wait_ms: Some(wait_ms),
        acks: (0..acks)
            .map(|index| Ack {
                id: index.to_string(),
                delivered: false,
                reason: Some("r".repeat(reason)),
            })
            .collect(),
    };
    assert!(take(1_000, 32, 500).check().is_ok());
    assert!(take(60_000, 0, 0).check().is_ok());
    assert!(take(999, 0, 0).check().is_err());
    assert!(take(60_001, 0, 0).check().is_err());
    assert!(take(1_000, 33, 0).check().is_err());
    assert!(take(1_000, 1, 501).check().is_err());
}

#[test]
fn results_are_read_tolerantly() {
    let later = json!({"messages": [], "more": 1});
    assert_eq!(
        serde_json::from_value::<Taken>(later).ok(),
        Some(Taken::default())
    );
}

#[test]
fn a_title_is_fitted_to_one_trimmed_line() {
    assert_eq!(fit_title("  Weekly\r\n\ttriage  "), "Weekly   triage");
    assert_eq!(fit_title(""), "");
    let long = format!("{} tail", "é".repeat(TITLE_MAX));
    assert_eq!(fit_title(&long).chars().count(), TITLE_MAX);
}

#[test]
fn an_answer_is_its_result_or_its_refusal() {
    let ok = br#"{"ok": true, "result": {"released": true}}"#;
    assert_eq!(answer::<Released>(ok), Ok(Released { released: true }));
    let refused = br#"{"ok": false, "code": "denied-quota", "error": "64 live."}"#;
    assert_eq!(
        answer::<Released>(refused),
        Err(AnswerError::Refused {
            code: "denied-quota".to_owned(),
            error: "64 live.".to_owned()
        })
    );
    assert_eq!(answer::<Released>(b"<html>"), Err(AnswerError::Malformed));
    let wrong = br#"{"ok": true, "result": {"token": 1}}"#;
    assert_eq!(answer::<Released>(wrong), Err(AnswerError::Malformed));
}

/// Origins survive the Bridge wire, and older answers remain readable.
#[test]
fn a_project_origin_is_optional_and_round_trips() {
    let older = json!({"projectId": "a", "name": "Website"});
    let read: EnsemblrProject = serde_json::from_value(older.clone()).unwrap();
    assert_eq!(read.origin, None);
    let with_origin = EnsemblrProject {
        origin: Some("github.com/owner/repo".to_owned()),
        ..read
    };
    assert_eq!(
        serde_json::from_value::<EnsemblrProject>(serde_json::to_value(&with_origin).unwrap())
            .unwrap(),
        with_origin
    );
    assert_eq!(
        serde_json::to_value(project("a", "Website")).unwrap(),
        older
    );
}

/// A message of no Task with no new field set, as the last release writes it.
fn plain_message() -> Value {
    json!({
        "id": "m4",
        "reason": "done",
        "message": "Merged.",
        "sender": {"workspaceId": "w", "workspaceName": "n", "projectId": "p", "projectName": "api"}
    })
}

#[test]
fn a_message_without_the_new_fields_reads_as_an_agents() {
    let message = serde_json::from_value::<ConciergeMessage>(plain_message());
    assert!(
        message
            .as_ref()
            .is_ok_and(|message| !message.task_only && !message.automatic),
        "{message:?}"
    );
}

#[test]
fn new_fields_are_left_out_when_false() {
    let message = serde_json::from_value::<ConciergeMessage>(plain_message());
    assert_eq!(
        message.ok().and_then(|m| serde_json::to_value(m).ok()),
        Some(plain_message())
    );
    assert_eq!(
        serde_json::to_value(Taken::default()).ok(),
        Some(json!({"messages": []}))
    );
}

#[test]
fn set_message_flags_cross_the_wire() {
    let mut wire = plain_message();
    wire["taskOnly"] = json!(true);
    wire["automatic"] = json!(true);
    let message = serde_json::from_value::<ConciergeMessage>(wire.clone());
    assert!(
        message
            .as_ref()
            .is_ok_and(|message| message.task_only && message.automatic),
        "{message:?}"
    );
    assert_eq!(
        message.ok().and_then(|m| serde_json::to_value(m).ok()),
        Some(wire)
    );
}

#[test]
fn confirming_tasks_cross_the_wire() {
    round_trip(
        &Taken {
            messages: Vec::new(),
            confirming_tasks: vec!["t-1".to_owned()],
        },
        &json!({"messages": [], "confirmingTasks": ["t-1"]}),
    );
}

#[test]
fn the_shared_memory_request_is_strict_and_its_answer_is_read_tolerantly() {
    assert_eq!(LIST_MEMORIES, "listSharedMemories");
    assert!(serde_json::from_value::<ListSharedMemories>(json!({ "all": true })).is_err());
    let read: SharedMemories = serde_json::from_value(json!({
        "memories": [{ "name": "tabs", "kind": "user", "description": "Tabs", "extra": 1 }],
        "extra": 1
    }))
    .unwrap();
    assert_eq!(read.memories[0].text, None);
    let none: SharedMemories = serde_json::from_value(json!({})).unwrap();
    assert_eq!(none.memories, []);
}
