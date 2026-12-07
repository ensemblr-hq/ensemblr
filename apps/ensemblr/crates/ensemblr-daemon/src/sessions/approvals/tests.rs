use std::fs;

use ensemblr_harness::{PermissionRequest, PermissionRequestId, QuestionRequest};
use ensemblr_protocol::{Failure, QuestionReply, ReplyProblem};
use serde_json::json;

use ensemblr_core::permission::{ApprovalAnswer, AskReason};
use ensemblr_harness::{TOOL_GATE_HOLD, TOOL_GATE_TIMEOUT};
use ensemblr_protocol::PendingApproval;
use tokio::time::{Duration, Instant};

use super::{Kept, Pending, item, kept, next_deadline, problem, reply, resolve, take_expired};

/// An Ask first approval, held on the hook until `hook_deadline`.
fn approval(request: &str, hook_deadline: Option<Instant>) -> Pending {
    Pending::Approval {
        id: PermissionRequestId::new(request.to_owned()),
        request: Box::new(PermissionRequest {
            id: PermissionRequestId::new(request.to_owned()),
            tool_name: "mcp__notes__write".to_owned(),
            input: json!({}),
            tool_use_id: None,
            display_name: None,
            description: None,
            decision_reason: None,
            blocked_path: None,
            agent_id: None,
            extra: serde_json::Map::new(),
        }),
        agent: None,
        key: format!("ask-first:{request}"),
        shown: PendingApproval {
            request: request.to_owned(),
            tool: "mcp__notes__write".to_owned(),
            input: json!({}),
            reason: AskReason::ConnectorAskFirst,
            parent_call: None,
        },
        hook_deadline,
    }
}

#[tokio::test(start_paused = true)]
async fn a_call_held_on_the_hook_is_taken_at_its_deadline_before_the_hook_gives_up() {
    let start = Instant::now();
    let mut pending = vec![
        approval("asked-on-a-request", None),
        approval("held-on-the-hook", Some(start + TOOL_GATE_HOLD)),
    ];

    let due = next_deadline(&pending).unwrap();
    tokio::time::sleep_until(due - Duration::from_secs(1)).await;
    assert!(take_expired(&mut pending, Instant::now()).is_empty());
    tokio::time::sleep_until(due).await;
    let expired = take_expired(&mut pending, Instant::now());

    assert!(start.elapsed() < TOOL_GATE_TIMEOUT);
    assert_eq!(
        expired.iter().map(Pending::id).collect::<Vec<_>>(),
        ["held-on-the-hook"]
    );
    // A permission request's approval has no timeout to beat.
    assert_eq!(next_deadline(&pending), None);
    assert_eq!(pending.len(), 1);
}

#[test]
fn only_an_ask_first_allow_on_the_hook_is_kept_for_its_request() {
    let first = "ask-first:call-1";
    let read = "Read";

    assert_eq!(
        kept(first, true, ApprovalAnswer::Allow),
        Kept::UntilItsRequest
    );
    assert_eq!(
        kept(first, true, ApprovalAnswer::AllowForSession),
        Kept::UntilItsRequest
    );
    assert_eq!(kept(first, false, ApprovalAnswer::Allow), Kept::Nothing);
    assert_eq!(
        kept(first, false, ApprovalAnswer::AllowForSession),
        Kept::Nothing
    );
    assert_eq!(kept(first, true, ApprovalAnswer::Deny), Kept::Nothing);
    assert_eq!(
        kept(read, false, ApprovalAnswer::AllowForSession),
        Kept::ForTheSession
    );
    assert_eq!(kept(read, false, ApprovalAnswer::Allow), Kept::Nothing);
    assert_eq!(kept(read, false, ApprovalAnswer::Deny), Kept::Nothing);
}

fn asked() -> QuestionRequest {
    let input = json!({"questions": [{
        "question": "Which parser?",
        "header": "Parser",
        "multiSelect": false,
        "options": [{"label": "pest", "description": "PEG"}, {"label": "nom"}],
    }]});
    QuestionRequest::read(PermissionRequestId::new("q-1".to_owned()), &input, None).unwrap()
}

#[test]
fn a_question_shows_its_options_and_replies_that_dont_fit_are_codes() {
    let asked = asked();
    let shown = item(&asked.questions[0]);
    let answer = |replies: Vec<QuestionReply>| {
        let replies: Vec<_> = replies.into_iter().map(reply).collect();
        asked.answer(&replies).map_err(|error| problem(&error))
    };
    let picked = |labels: &[&str]| QuestionReply {
        picked: labels.iter().map(|label| (*label).to_owned()).collect(),
        ..QuestionReply::default()
    };

    assert_eq!((shown.header.as_str(), shown.options.len()), ("Parser", 2));
    assert_eq!(shown.options[1].description, "");
    assert_eq!(
        answer(vec![picked(&["pest"])]).unwrap().answers,
        [Some("pest".to_owned())]
    );
    for (replies, expected) in [
        (vec![], ReplyProblem::Count),
        (vec![picked(&["yacc"])], ReplyProblem::UnknownOption),
        (vec![picked(&["pest", "nom"])], ReplyProblem::OneAnswer),
    ] {
        assert_eq!(
            answer(replies).unwrap_err(),
            Failure::InvalidReply { problem: expected }
        );
    }
}

#[test]
fn a_path_resolves_under_the_cwd_and_through_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let worktree = root.join("ws");
    fs::create_dir_all(worktree.join("src")).unwrap();
    std::os::unix::fs::symlink(&root, worktree.join("out")).unwrap();

    assert_eq!(
        resolve("src/new.rs".as_ref(), &worktree),
        worktree.join("src/new.rs")
    );
    assert_eq!(
        resolve("a/../b/c".as_ref(), &worktree),
        worktree.join("b/c")
    );
    assert_eq!(resolve("../x".as_ref(), &worktree), root.join("x"));
    assert_eq!(resolve("out/y".as_ref(), &worktree), root.join("y"));
    // `..` climbs from where the link points, as the kernel does.
    fs::create_dir_all(root.join("a/b")).unwrap();
    std::os::unix::fs::symlink(root.join("a/b"), worktree.join("deep")).unwrap();
    assert_eq!(resolve("deep/../x".as_ref(), &worktree), root.join("a/x"));
    // A `..` past a missing directory still meets the link after it.
    assert_eq!(
        resolve("nope/../deep/authorized_keys".as_ref(), &worktree),
        root.join("a/b/authorized_keys")
    );
    // A create through a dangling link writes where it points.
    std::os::unix::fs::symlink(root.join("a/missing"), worktree.join("dangle")).unwrap();
    assert_eq!(
        resolve("dangle".as_ref(), &worktree),
        root.join("a/missing")
    );
    assert_eq!(
        resolve("/etc/hosts".as_ref(), &worktree),
        fs::canonicalize("/etc/hosts").unwrap_or_else(|_| "/etc/hosts".into())
    );
}
