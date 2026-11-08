//! A Session's title from the Text generation model (ADR 0147): the
//! setting's model titles the tab, a model that fails falls back to the
//! Session's own, a tool call is refused, and with no model to ask the
//! first line stays.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::Path;
use std::sync::Arc;

use ensemblr_fake_harness::{FakeConfig, Script};
use support::sessions::{World, fake};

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
