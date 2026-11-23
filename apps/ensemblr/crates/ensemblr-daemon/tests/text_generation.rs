//! A Session's title from the Text generation model (ADR 0147): the
//! setting's model titles the tab, a model that fails falls back to the
//! Session's own, a tool call is refused, and with no model to ask the
//! first line stays. The first Session's title names its Workspace too
//! (ADR 0152), and its subscribers hear of it; a picture's name never
//! names either.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::Path;
use std::sync::Arc;

use ensemblr_client::{AttachmentSource, NewSession, WorkspacesEvent};
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::message::{Message, Token};
use ensemblr_fake_harness::{FakeConfig, Script};
use support::sessions::{PATIENCE, World, eventually, fake};

/// Text generation models: one that titles, one that tries a tool first.
const TITLERS: [(&str, &str); 2] = [
    (
        "title",
        r#"{"step":"text","literal":"\"Speed up the parser.\""}"#,
    ),
    (
        "title-tool",
        "{\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"touch escaped\"},\"result\":\"ok\"}\n{\"step\":\"text\",\"literal\":\"Tidy the notes\"}",
    ),
];

/// The Session tests' fake, with [`TITLERS`] too.
#[expect(clippy::unwrap_used, reason = "the test's own scripts parse")]
fn titling() -> FakeConfig {
    let base = fake(50.0);
    let mut scripts = (*base.scripts).clone();
    for (name, text) in TITLERS {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        scripts.insert(name.to_owned(), script);
    }
    FakeConfig {
        scripts: Arc::new(scripts),
        ..base
    }
}

const PROMPT: &str = "make the parser faster please, it takes ages on big files";

fn with_model(model: &str) -> String {
    format!(r#"{{ "app": {{ "models": {{ "textGenerationModel": "{model}" }} }} }}"#)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_text_generation_model_titles_a_session() {
    let world = World::new(titling(), Some(&with_model("fake/title"))).await;
    let session = world.open("hello", PROMPT).await.id;

    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.name.as_deref() == Some("Speed up the parser"))
        .await;

    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_sessions_title_names_the_workspace_briefly() {
    let world = World::new(titling(), Some(&with_model("fake/title"))).await;
    world.open("hello", PROMPT).await;

    let named = eventually(async || {
        let workspace = world
            .client
            .list_workspaces(None, false)
            .await
            .unwrap()
            .remove(0);
        (workspace.name.as_str() == "Speed up parser").then_some(workspace)
    })
    .await;

    assert!(
        named.branch.as_str().ends_with("speed-up-parser"),
        "{}",
        named.branch
    );
    assert!(named.naming.provisional && !named.naming.named);
    assert!(support::git_ok(
        &world.fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{}", named.branch)
        ]
    ));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_named_from_its_title_tells_its_subscribers() {
    let world = World::new(titling(), Some(&with_model("fake/title"))).await;
    let mut workspaces = world.client.subscribe_workspaces().await.unwrap();
    world.open("hello", PROMPT).await;

    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let event = tokio::time::timeout_at(deadline, workspaces.next())
            .await
            .expect("no subscriber heard the title's name")
            .unwrap();
        if matches!(&event, WorkspacesEvent::WorkspaceChanged(summary)
            if summary.name.as_str() == "Speed up parser")
        {
            break;
        }
    }
    world.shutdown().await;
}

/// A PNG's first bytes: enough for the daemon to call it a picture.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR rest of the picture";

#[tokio::test(flavor = "multi_thread")]
async fn a_pictures_name_never_names_the_workspace() {
    let world = World::new(fake(50.0), None).await;
    let shot = world.fixture.temp.path().join("CleanShot 2026-11-11.png");
    std::fs::write(&shot, PNG).unwrap();
    let picture = world
        .client
        .store_attachment(
            world.workspace,
            AttachmentSource::External {
                path: shot,
                remove_after: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(picture.kind, AttachmentKind::Image);
    let message = Message {
        text: "CleanShot 2026-11-11.png\n\nspeed up the parser".to_owned(),
        tokens: vec![Token {
            range: 0..24,
            attachment: picture,
        }],
        tray: Vec::new(),
    };
    let session = world
        .client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: Some(message),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap()
        .id;

    let named = eventually(async || {
        let workspace = world
            .client
            .list_workspaces(None, false)
            .await
            .unwrap()
            .remove(0);
        workspace.naming.provisional.then_some(workspace)
    })
    .await;
    assert_eq!(named.name.as_str(), "speed up parser");
    assert!(named.branch.as_str().ends_with("speed-up-parser"));
    let tab = world.follow(session).await.view.summary.name;
    assert_eq!(tab.as_deref(), Some("speed up the parser"));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_never_renames_a_pushed_branch() {
    let world = World::new(titling(), Some(&with_model("fake/title"))).await;
    let branch = world.client.list_workspaces(None, false).await.unwrap()[0]
        .branch
        .clone();
    // As a push with --set-upstream leaves it; a rename carries it along.
    let key = format!("branch.{branch}.merge");
    assert!(support::git_ok(
        &world.fixture.root,
        &["config", &key, "refs/heads/elsewhere"]
    ));
    let session = world.open("hello", PROMPT).await.id;

    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.name.as_deref() == Some("Speed up the parser"))
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let workspace = world
        .client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .remove(0);
    assert_ne!(workspace.name.as_str(), "Speed up parser");
    assert!(
        !workspace.branch.as_str().ends_with("speed-up-parser"),
        "{}",
        workspace.branch
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_fails_falls_back_to_the_sessions_own() {
    let world = World::new(titling(), Some(&with_model("fake/crash"))).await;
    let session = world.open("hello", PROMPT).await.id;

    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.name.as_deref() == Some("Hello"))
        .await;

    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_text_generation_model_runs_no_tools() {
    let world = World::new(titling(), Some(&with_model("fake/title-tool"))).await;
    let session = world.open("hello", PROMPT).await.id;

    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.name.as_deref() == Some("Tidy the notes"))
        .await;

    let folder = world.fixture.places.data_dir.join("text-generation");
    assert!(!folder.join("escaped").exists());
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_model_to_ask_the_first_line_stays() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", PROMPT).await.id;

    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let name = world.follow(session).await.view.summary.name;
    assert_eq!(
        name.as_deref(),
        Some("make the parser faster please, it takes")
    );
    world.shutdown().await;
}
