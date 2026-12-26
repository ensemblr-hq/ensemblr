//! The control half of each live test (phase 12's §8 test 10): a real
//! Harness, wired by this daemon, lists the control tools and calls
//! `get_workspace_status`; the test reads how the Harness spells the tool
//! from its call (Claude Code and Codex `mcp__ensemblr__ensemblr_<op>`, Pi
//! `ensemblr_<op>`: if Codex spells it otherwise, that is a new ADR) and
//! that the server answered it. The questionnaire's half joins once part
//! C serves `ask_user_question`. It spends the user's account: each test
//! that calls it is ignored and skips unless its variable is `1`.

use ensemblr_client::{Client, NewSession, NewWorkspace, SourceRequest};
use ensemblr_core::HarnessId;
use ensemblr_core::message::Message;
use ensemblr_core::timeline::EntryKind;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_policy::Spelling;

use crate::support::Fixture;
use crate::support::sessions::Follow;

/// What the Session is asked to do.
const PROMPT: &str = "Call the ensemblr_get_workspace_status tool exactly once, then reply with \
                      exactly: done";

/// Runs the control half on `harness`, opening its Session on `model`
/// (`<harness>/<id>`), or the default model when `None`.
pub(crate) async fn control(harness: HarnessId, model: Option<String>) {
    let fixture = Fixture::new();
    let config = Config {
        harnesses: true,
        ..fixture.config()
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "live control test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    let session = client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model,
            thinking: None,
            prompt: Some(Message::text(PROMPT)),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap()
        .id;
    let subscription = client.subscribe_session(session).await.unwrap();
    let mut follow = Follow {
        view: subscription.view().clone(),
        subscription,
    };
    follow.until_idle().await;

    let entries = &follow.view.entries;
    let call = entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::ToolCall { call, tool, .. }
                if tool.ends_with("ensemblr_get_workspace_status") =>
            {
                Some((call.clone(), tool.clone()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no control call: {entries:#?}"));
    eprintln!("{} spells the control tools {}", harness.word(), call.1);
    assert_eq!(call.1, Spelling::of(harness).tool("get_workspace_status"));
    let answered = entries.iter().any(|entry| {
        matches!(&entry.kind, EntryKind::ToolResult { call: id, is_error: false, .. } if *id == call.0)
    });
    assert!(answered, "the call wasn't answered: {entries:#?}");
    let status = client.control_status().await.unwrap();
    assert!(status.dispatched >= 1, "{status:?}");
    daemon.shutdown().await;
}
