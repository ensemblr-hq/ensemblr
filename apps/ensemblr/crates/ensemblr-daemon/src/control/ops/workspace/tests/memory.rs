use std::path::Path;

use ensemblr_control::{Code, Op, Origin, Reply};
use ensemblr_core::memory::MemoryPlace;
use ensemblr_core::modes::SessionModes;
use serde_json::{Value, json};

use super::fixture::Fixture;
use super::run;

/// Points the Project's clone at `origin`, so its memories are a
/// repository's.
fn set_origin(worktree: &Path, origin: &str) {
    let status = std::process::Command::new("git")
        .args(["config", "remote.origin.url", origin])
        .current_dir(worktree)
        .status()
        .unwrap();
    assert!(status.success());
}

/// A save of `name` for `place` that says `text`, replacing `replaces`.
fn note(name: &str, place: &str, text: &str, replaces: &[&Value]) -> Value {
    json!({
        "name": name,
        "type": "feedback",
        "description": "How answers are written",
        "text": text,
        "place": place,
        "replaces": replaces,
    })
}

/// A root Session's origin in a repository cloned from a made-up address.
async fn repository() -> (Fixture, Origin) {
    let fixture = Fixture::new().await;
    set_origin(&fixture.worktree, "https://github.com/example/heron.git");
    let origin = fixture.root(SessionModes::OFF);
    (fixture, origin)
}

async fn call(fixture: &Fixture, origin: &Origin, op: Op, arguments: Value) -> Reply {
    run(&fixture.shared, origin, op, arguments).await
}

#[tokio::test]
async fn a_name_in_use_is_answered_with_what_is_stored_until_its_id_is_named() {
    let (fixture, origin) = repository().await;
    let first = note("style", "repository", "Short.", &[]);
    let saved = call(&fixture, &origin, Op::SaveMemory, first)
        .await
        .unwrap();
    assert_eq!(saved["saved"], true, "{saved}");

    let again = note("style", "repository", "Shorter.", &[]);
    let answered = call(&fixture, &origin, Op::SaveMemory, again)
        .await
        .unwrap();
    assert_eq!(answered["saved"], false, "{answered}");
    assert_eq!(answered["memories"][0]["text"], "Short.");

    let replacing = note("style", "repository", "Shorter.", &[&saved["id"]]);
    let replaced = call(&fixture, &origin, Op::SaveMemory, replacing)
        .await
        .unwrap();
    assert_eq!(replaced["replaced"], json!([saved["id"]]));

    let recalled = call(
        &fixture,
        &origin,
        Op::RecallMemory,
        json!({"names": ["style"]}),
    )
    .await
    .unwrap();
    assert_eq!(recalled["memories"].as_array().unwrap().len(), 1);
    assert_eq!(recalled["memories"][0]["text"], "Shorter.");
    assert_eq!(recalled["memories"][0]["place"], "repository");
    assert_eq!(recalled["note"], ensemblr_base::memory::BACKGROUND);
}

#[tokio::test]
async fn a_recall_matches_every_word_and_without_arguments_answers_the_index() {
    let (fixture, origin) = repository().await;
    let notes = [
        note("style", "repository", "Answer in British spelling.", &[]),
        note("units", "all", "Durations are in milliseconds.", &[]),
    ];
    for arguments in notes {
        call(&fixture, &origin, Op::SaveMemory, arguments)
            .await
            .unwrap();
    }

    let asked = json!({"query": "BRITISH answer"});
    let found = call(&fixture, &origin, Op::RecallMemory, asked)
        .await
        .unwrap();
    assert_eq!(found["memories"][0]["name"], "style");
    assert_eq!(found["memories"].as_array().unwrap().len(), 1);

    let index = call(&fixture, &origin, Op::RecallMemory, json!({}))
        .await
        .unwrap();
    assert_eq!(
        index["memories"][0]["name"], "units",
        "all repositories first"
    );
    assert_eq!(index["memories"][1]["name"], "style");
    assert_eq!(index["memories"][0].get("text"), None);
    assert_eq!(index["more"], 0);

    let gone = json!({"id": index["memories"][1]["id"], "place": "all"});
    let refused = call(&fixture, &origin, Op::DeleteMemory, gone).await;
    assert_eq!(refused.map_err(|no| no.code).err(), Some(Code::NotFound));
}

#[tokio::test]
async fn a_clone_that_cant_be_read_is_refused_a_save_and_never_filed_under_its_project() {
    let (fixture, origin) = repository().await;
    set_origin(
        &fixture.worktree,
        "https://github.com/example/heron.git?x=1",
    );

    let arguments = note("style", "repository", "Short.", &[]);
    let refused = call(&fixture, &origin, Op::SaveMemory, arguments).await;
    assert_eq!(refused.map_err(|no| no.code).err(), Some(Code::Conflict));
    assert_eq!(crate::memory::read(&fixture.shared, None).unwrap(), []);

    let recalled = call(&fixture, &origin, Op::RecallMemory, json!({}))
        .await
        .unwrap();
    let said = recalled["note"].as_str().unwrap();
    assert!(said.contains("couldn't be read"), "{said}");
}

#[tokio::test]
async fn a_clone_without_an_origin_keeps_its_memories_under_its_project() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);

    let arguments = note("style", "repository", "Short.", &[]);
    call(&fixture, &origin, Op::SaveMemory, arguments)
        .await
        .unwrap();

    let memories = crate::memory::read(&fixture.shared, None).unwrap();
    assert!(
        matches!(memories[0].place, MemoryPlace::Project { .. }),
        "{memories:?}"
    );
}
