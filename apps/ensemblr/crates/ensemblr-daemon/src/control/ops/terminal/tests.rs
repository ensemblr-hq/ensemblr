//! The terminal ops' own rules: what a write submits, the heavy refusal's
//! words, the terminal service's failures as envelopes, and redaction of
//! the live tokens. The ops through the server are the daemon's
//! `tests/it/control_terminals.rs` and `tests/it/control_queue.rs`.

use ensemblr_control::Code;
use ensemblr_control::args::terminal::{StartKind, StartTerminal};
use ensemblr_control::origin::{Origin, OriginKind};
use ensemblr_core::control::Lineage;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{Failure, TerminalFailure};

mod worktree;

use super::{heavy_refusal, lines, may_type, redact, refused, submitted};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::control::ops::workspace::tests::open_harnessless as open;
use crate::control::server;

#[test]
fn a_newline_submits_and_whats_after_the_last_waits() {
    assert_eq!(submitted("ls\n"), "ls\r");
    assert_eq!(submitted("a\r\nb"), "a\rb");
    assert_eq!(
        lines("car", "go test\rls\rgit st"),
        (
            vec!["cargo test".to_owned(), "ls".to_owned()],
            "git st".to_owned()
        )
    );
    assert_eq!(lines("", "partial"), (Vec::new(), "partial".to_owned()));
    assert_eq!(lines("", "\r\r"), (Vec::new(), String::new()));
}

#[test]
fn a_line_continued_with_a_backslash_is_read_as_one() {
    let one = |line: &str| (vec![line.to_owned()], String::new());
    assert_eq!(lines("", "git push \\\r--force\r"), one("git push --force"));
    let (submitted, rest) = lines("", "git push \\\r");
    assert_eq!(submitted, Vec::<String>::new());
    assert_eq!(lines(&rest, "--force\r"), one("git push --force"));
    let (_, rest) = lines("", "git push \\");
    assert_eq!(lines(&rest, "\r--force\r"), one("git push --force"));
    assert_eq!(
        lines("", "echo \\\\\rls\r").0,
        vec!["echo \\\\".to_owned(), "ls".to_owned()]
    );
}

#[test]
fn what_ctrl_c_dropped_isnt_part_of_the_line_after_it() {
    let one = |line: &str| (vec![line.to_owned()], String::new());
    let (_, rest) = lines("", "\u{3}");
    assert_eq!(lines(&rest, "gh pr merge 1\r"), one("gh pr merge 1"));
    assert_eq!(lines("gh pr merge 1", "\u{3}ls\r"), one("ls"));
    assert_eq!(lines("gh pr merge 1", "\u{15}ls\r"), one("ls"));
    assert_eq!(lines("", "\u{4}ls\r"), one("ls"));
}

#[test]
fn a_heavy_line_is_refused_naming_run_queued_as_the_caller_spells_it() {
    let refusal = heavy_refusal("cargo test -p x ", "cargo test", Spelling::Mcp);
    assert_eq!(refusal.code, Code::DeniedScope);
    assert!(
        refusal
            .error
            .contains("mcp__ensemblr__ensemblr_run_queued(")
    );
    assert!(
        refusal.error.contains(r#"{"command": "cargo test -p x"}"#),
        "{}",
        refusal.error
    );
    let bare = heavy_refusal("make", "make", Spelling::Bare);
    assert!(bare.error.contains("ensemblr_run_queued("));
    assert!(!bare.error.contains("mcp__"));
}

#[test]
fn the_terminal_services_failures_become_envelopes() {
    let holder = TerminalId::from_uuid(uuid::Uuid::from_u128(5));
    let conflict = refused(
        &Failure::Terminal(TerminalFailure::Conflict { holder }),
        Spelling::Bare,
    );
    assert_eq!(conflict.code, Code::Conflict);
    assert!(conflict.error.contains(&holder.to_string()));
    assert!(conflict.error.contains("ensemblr_stop_terminal"));
    // A second agent is steered to the one already running (ADR 0177).
    assert!(conflict.error.contains("ensemblr_read_terminal_output"));
    let unknown = refused(
        &Failure::Terminal(TerminalFailure::UnknownTerminal { terminal: holder }),
        Spelling::Mcp,
    );
    assert_eq!(unknown.code, Code::NotFound);
    assert_eq!(
        refused(&Failure::Internal, Spelling::Bare).code,
        Code::Internal
    );
}

#[tokio::test]
async fn live_tokens_are_redacted_and_released_ones_arent_known() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
    let session = SessionId::from_uuid(uuid::Uuid::from_u128(2));
    let token = server::registry(&shared)
        .mint(Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session,
                harness: HarnessId::Fake,
            },
            workspace: Some(workspace),
            lineage: Lineage::ROOT,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        })
        .unwrap();
    let text = format!("token={} done", token.hex());

    let (redacted, changed) = redact(&shared, Some(workspace), &text);

    assert!(changed);
    assert_eq!(redacted, "token=[redacted:ENSEMBLR_CONTROL_TOKEN] done");
    let other = WorkspaceId::from_uuid(uuid::Uuid::from_u128(3));
    assert_eq!(redact(&shared, Some(other), &text), (text.clone(), false));
    assert!(redact(&shared, None, &text).1);
    shared.close();
}

fn session_origin(session: u128, workspace: WorkspaceId, lineage: Lineage) -> Origin {
    Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: OriginKind::Session {
            session: SessionId::from_uuid(uuid::Uuid::from_u128(session)),
            harness: HarnessId::Fake,
        },
        workspace: Some(workspace),
        lineage,
        has_chat_tab: true,
        spelling: Spelling::Mcp,
    }
}

#[tokio::test]
async fn a_leaf_types_only_into_a_tokenless_shell_its_own_tree_started() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
    let root = session_origin(10, workspace, Lineage::ROOT);
    let leaf = session_origin(
        11,
        workspace,
        Lineage {
            root: Some(SessionId::from_uuid(uuid::Uuid::from_u128(10))),
            depth: 2,
            ..Lineage::ROOT
        },
    );
    let terminal = |n: u128| TerminalId::from_uuid(uuid::Uuid::from_u128(n));
    let (users, roots, leafs) = (terminal(1), terminal(2), terminal(3));
    // The user's shell isn't in the map: the control layer didn't start it.
    super::started(&shared, &root, workspace, roots, false);
    super::started(&shared, &leaf, workspace, leafs, true);

    let denied = may_type(&shared, &leaf, users).unwrap_err();
    assert_eq!(denied.code, Code::DeniedScope);
    // A shell the root started holds the Root's token.
    assert_eq!(
        may_type(&shared, &leaf, roots).unwrap_err().code,
        Code::DeniedScope
    );
    assert!(may_type(&shared, &leaf, leafs).is_ok());
    for any in [users, roots, leafs] {
        assert!(may_type(&shared, &root, any).is_ok());
    }
    shared.close();
}

#[tokio::test]
async fn a_command_too_long_for_a_queue_row_is_refused() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
    let root = session_origin(10, workspace, Lineage::ROOT);
    let args = ensemblr_control::args::terminal::RunQueued {
        command: "x".repeat(8_001),
        cwd: None,
        label: None,
        wait: Some(false),
        timeout_ms: None,
    };

    // Few characters, but six bytes each once the snapshot encodes them.
    let escaped = ensemblr_control::args::terminal::RunQueued {
        command: "\u{1}".repeat(2_000),
        ..args.clone()
    };

    let refused = super::queue::run_queued(&shared, &root, args).await;
    let escaped = super::queue::run_queued(&shared, &root, escaped).await;

    assert_eq!(refused.unwrap_err().code, Code::InvalidArgs);
    assert_eq!(escaped.unwrap_err().code, Code::InvalidArgs);
    shared.close();
}

#[tokio::test]
async fn a_start_while_an_update_installs_tells_the_agent_to_retry_after_it() {
    let fixture = Fixture::new().await;
    let root = fixture.root(SessionModes::default());
    fixture.shared.updates.set_installing_for_test(true);

    for (kind, restart) in [(StartKind::Spawn, None), (StartKind::Setup, Some(true))] {
        let args = StartTerminal {
            kind,
            script_name: None,
            restart,
            workspace_id: None,
        };
        let refused = super::start_terminal(&fixture.shared, &root, args)
            .await
            .unwrap_err();

        assert_eq!(refused.code, Code::Conflict);
        assert!(refused.error.contains("update"), "{}", refused.error);
    }
    fixture.shared.close();
}
