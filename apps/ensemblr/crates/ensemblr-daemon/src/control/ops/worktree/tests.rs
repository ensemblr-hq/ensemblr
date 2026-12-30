//! The worktree ops' scope and words (ADR 0206): what each caller may name,
//! what `list_worktrees` shows, what each merge refusal tells an agent to
//! do. The git work behind merge and discard is `workspaces::children`'s,
//! tested there.

use ensemblr_control::{Code, Envelope, Op, OpArgs, Origin};
use ensemblr_core::WorktreeId;
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_protocol::Failure;
use serde_json::{Value, json};

use super::{failure_envelope, named, route};
use crate::control::ops::workspace::tests::fixture::Fixture;

fn manager() -> Lineage {
    Lineage {
        depth: 1,
        delegation: Delegation::Ensemblr,
        spawn: Some(SpawnKind::Child),
        ..Lineage::ROOT
    }
}

async fn call(
    fixture: &Fixture,
    origin: &Origin,
    op: Op,
    arguments: Value,
) -> Result<Value, Envelope> {
    let OpArgs::Workspace(args) = ensemblr_control::args::parse(op, arguments)? else {
        panic!("{op:?} isn't a Workspace op");
    };
    route(&fixture.shared, origin, &args)
        .await
        .expect("a worktree op")
}

fn code(reply: &Result<Value, Envelope>) -> Option<Code> {
    reply.as_ref().err().map(|envelope| envelope.code)
}

#[tokio::test]
async fn list_worktrees_shows_each_child_in_every_state() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let root = fixture.root(SessionModes::default());

    let reply = call(&fixture, &root, Op::ListWorktrees, json!({}))
        .await
        .unwrap();

    let listed = reply["worktrees"].as_array().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["worktreeId"], parser.to_string());
    assert_eq!(listed[0]["name"], "parser");
    assert_eq!(listed[0]["branch"], "control-tests--parser");
    assert_eq!(listed[0]["state"], "live");
    assert_eq!(listed[0]["sessions"], 0);
}

#[tokio::test]
async fn a_worktree_id_is_checked_before_anything_runs() {
    let fixture = Fixture::new().await;
    let root = fixture.root(SessionModes::default());
    let unknown = WorktreeId::from_uuid(uuid::Uuid::now_v7());

    let malformed = call(
        &fixture,
        &root,
        Op::MergeWorktree,
        json!({"worktreeId": "nope"}),
    )
    .await;
    let missing = call(
        &fixture,
        &root,
        Op::DiscardWorktree,
        json!({"worktreeId": unknown.to_string()}),
    )
    .await;

    assert_eq!(code(&malformed), Some(Code::InvalidArgs));
    assert_eq!(code(&missing), Some(Code::NotFound));
}

#[tokio::test]
async fn a_sub_agent_names_no_worktree_but_its_own() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let docs = fixture.child("docs");
    let session = fixture.session_in(manager(), SessionModes::default(), Some(parser));
    let origin = fixture.origin(session, manager());

    let own = named(&fixture.shared, &origin, &parser.to_string());
    let other = named(&fixture.shared, &origin, &docs.to_string());

    assert_eq!(own.unwrap().1, parser);
    assert_eq!(other.unwrap_err().code, Code::DeniedScope);
}

#[tokio::test]
async fn a_root_names_any_child_of_its_workspace() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let docs = fixture.child("docs");
    let root = fixture.root(SessionModes::default());

    for id in [parser, docs] {
        let found = named(&fixture.shared, &root, &id.to_string()).unwrap();
        assert_eq!(found, (fixture.workspace, id));
    }
}

#[tokio::test]
async fn the_callers_worktree_is_its_sessions_record() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let inside = fixture.session_in(Lineage::ROOT, SessionModes::default(), Some(parser));
    let outside = fixture.session(Lineage::ROOT, SessionModes::default());

    let found = |session| {
        let origin = fixture.origin(session, Lineage::ROOT);
        super::callers_worktree(&fixture.shared, &origin)
    };

    assert_eq!(found(inside), Some(parser));
    assert_eq!(found(outside), None);
    assert_eq!(
        super::callers_worktree(&fixture.shared, &fixture.terminal()),
        None
    );
}

/// What a Bridge caller, which spells the tools bare, is told of `refusal`.
/// Returns that envelope.
fn refusal(refusal: MergeRefusal) -> Envelope {
    let origin = Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: ensemblr_control::OriginKind::Bridge,
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: ensemblr_policy::Spelling::Bare,
    };
    failure_envelope(&origin, &Failure::MergeRefused { refusal }).unwrap()
}

#[test]
fn a_conflict_tells_the_orchestrator_to_have_the_child_merge_the_root_branch() {
    let envelope = refusal(MergeRefusal::Conflicts {
        files: vec!["src/a.rs".to_owned(), "src/b.rs".to_owned()],
    });

    assert_eq!(envelope.code, Code::Conflict);
    assert!(
        envelope.error.contains("src/a.rs, src/b.rs"),
        "{}",
        envelope.error
    );
    assert!(
        envelope
            .error
            .contains("merge the root branch into its own branch and resolve these files"),
        "{}",
        envelope.error
    );
    assert!(
        envelope.error.contains("`ensemblr_send_follow_up`"),
        "{}",
        envelope.error
    );
    assert!(
        envelope.error.contains("then merge again"),
        "{}",
        envelope.error
    );
    assert_eq!(
        envelope.refusal,
        Some(json!({"code": "conflicts", "files": ["src/a.rs", "src/b.rs"]}))
    );
}

#[test]
fn every_other_refusal_says_what_to_do_next() {
    let cases = [
        (MergeRefusal::GitTooOld, Code::Conflict, "git 2.38"),
        (MergeRefusal::RootDetached, Code::Conflict, "detached"),
        (
            MergeRefusal::ChildBusy {
                sessions: Vec::new(),
            },
            Code::Conflict,
            "`ensemblr_wait_for_agents`",
        ),
        (
            MergeRefusal::ChildDirty {
                files: vec!["todo.txt".to_owned()],
            },
            Code::Conflict,
            "Ask the child's agent to commit them",
        ),
        (
            MergeRefusal::NothingToMerge,
            Code::Conflict,
            "nothing to merge",
        ),
        (
            MergeRefusal::RootDirty {
                files: vec!["lib.rs".to_owned()],
            },
            Code::Conflict,
            "Commit them on the root branch first",
        ),
        (
            MergeRefusal::NotLive,
            Code::NotFound,
            "already merged or discarded",
        ),
    ];

    for (case, expected, words) in cases {
        let data = serde_json::to_value(&case).unwrap();
        let envelope = refusal(case);

        assert_eq!(envelope.refusal, Some(data));
        assert_eq!(envelope.code, expected);
        assert!(envelope.error.contains(words), "{}", envelope.error);
    }
}

#[test]
fn a_cut_that_fails_or_a_gone_worktree_has_its_own_words() {
    let origin = Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: ensemblr_control::OriginKind::Bridge,
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: ensemblr_policy::Spelling::Bare,
    };

    let cut = failure_envelope(
        &origin,
        &Failure::WorktreeCutRefused {
            message: "the branch `x--y` exists".to_owned(),
        },
    )
    .unwrap();
    let gone = failure_envelope(&origin, &Failure::WorktreeNotFound).unwrap();

    assert_eq!(
        (cut.code, cut.error.as_str()),
        (Code::Conflict, "the branch `x--y` exists")
    );
    assert_eq!(gone.code, Code::NotFound);
    assert!(failure_envelope(&origin, &Failure::Internal).is_none());
}
