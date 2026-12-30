use std::sync::Arc;

use ensemblr_core::memory::{
    Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace, MemoryRow, SavedBy,
};
use ensemblr_core::{HarnessId, ProjectId, WorkspaceId};
use ensemblr_protocol::MemorySwitch;
use ensemblr_secrets::Secret;
use tempfile::TempDir;

use super::{
    Found, Refused, Replaces, delete, import, imported, marks, read, relocate, rows, save, switch,
    take_in,
};
use crate::control::ops::workspace::tests::open_harnessless;
use crate::shared::Shared;

/// A daemon with an empty memory, and the folder it lives in.
fn daemon() -> (Arc<Shared>, TempDir) {
    let top = tempfile::tempdir().unwrap();
    (open_harnessless(top.path()), top)
}

/// The place of a made-up repository.
fn repository() -> MemoryPlace {
    MemoryPlace::Repository {
        origin: "github.com/example/heron".to_owned(),
    }
}

/// A note named `name` that says `text`.
fn draft(name: &str, text: &str) -> MemoryDraft {
    MemoryDraft {
        name: name.to_owned(),
        kind: MemoryKind::Feedback,
        description: "Keep answers short".to_owned(),
        text: text.to_owned(),
    }
}

/// An agent on a made-up Machine, at `at`.
fn agent(at: i64) -> SavedBy {
    SavedBy::Agent {
        harness: HarnessId::ClaudeCode,
        at,
    }
}

/// Saves a note named `name` in `place` as an agent at `at`, with no check on
/// the name.
fn add(shared: &Arc<Shared>, place: MemoryPlace, name: &str, at: i64) -> Memory {
    let note = draft(name, &format!("Note {at}."));
    save(shared, place, note, &Replaces::User(None), agent(at)).unwrap()
}

/// The ids of every live memory, newest first.
fn ids(shared: &Shared) -> Vec<MemoryId> {
    read(shared, None)
        .unwrap()
        .into_iter()
        .map(|memory| memory.id)
        .collect()
}

#[tokio::test]
async fn a_used_name_is_refused_with_every_stored_text_until_the_ids_are_named() {
    let (shared, _top) = daemon();
    let first = add(&shared, repository(), "style", 1);
    let second = add(&shared, repository(), "style", 2);
    let again = |replaces: Vec<MemoryId>| {
        save(
            &shared,
            repository(),
            draft("style", "Both."),
            &Replaces::Agent(replaces),
            agent(3),
        )
    };

    let Err(Refused::InUse(stored)) = again(vec![first.id]) else {
        panic!("one of the two was named");
    };
    assert_eq!(stored, [second.clone(), first.clone()]);
    assert_eq!(ids(&shared), [second.id, first.id]);

    let saved = again(vec![first.id, second.id]).unwrap();
    assert_eq!(ids(&shared), [saved.id]);
}

#[tokio::test]
async fn an_id_from_another_place_is_refused_and_nothing_is_written() {
    let (shared, _top) = daemon();
    let everywhere = add(&shared, MemoryPlace::All, "style", 1);

    let refused = save(
        &shared,
        repository(),
        draft("style", "Here."),
        &Replaces::Agent(vec![everywhere.id]),
        agent(2),
    );

    assert!(matches!(refused, Err(Refused::NotHere(id)) if id == everywhere.id));
    let refused = delete(&shared, everywhere.id, Some(&repository()));
    assert!(matches!(refused, Err(Refused::NotHere(_))));
    assert_eq!(read(&shared, None).unwrap(), [everywhere]);
}

#[tokio::test]
async fn an_edit_buries_what_it_replaces_and_a_tombstone_holds_nothing() {
    let (shared, _top) = daemon();
    let old = add(&shared, MemoryPlace::All, "style", 1);

    let new = save(
        &shared,
        MemoryPlace::All,
        draft("style", "Shorter."),
        &Replaces::User(Some(old.id)),
        agent(2),
    )
    .unwrap();

    assert_eq!(ids(&shared), [new.id]);
    let held: i64 = shared
        .state
        .store()
        .read(|sql| {
            Ok(sql.query_row(
                "SELECT COUNT(*) FROM memories WHERE id = ?1 AND COALESCE(
                     scope, scope_id, name, kind, description, body, saved_by, saved_at
                 ) IS NULL",
                [old.id.to_string()],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(held, 1);
}

#[tokio::test]
async fn a_known_secret_and_a_token_are_refused_and_nothing_is_stored() {
    let (shared, _top) = daemon();
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
    let value = [(
        "API_KEY".to_owned(),
        Secret::from("made-up-value-7".to_owned()),
    )];
    shared.integrations.secrets.remember(workspace, &value);

    for text in [
        "Call it with made-up-value-7.".to_owned(),
        format!("Use glpat-{}.", "a1".repeat(12)),
    ] {
        let refused = save(
            &shared,
            MemoryPlace::All,
            draft("token", &text),
            &Replaces::Agent(Vec::new()),
            agent(1),
        );
        assert!(matches!(refused, Err(Refused::Secret)), "{text}");
    }

    assert_eq!(read(&shared, None).unwrap(), []);
}

/// What an import found in `source` whose bytes hash to `hash`.
fn found(source: &str, hash: &str, text: &str) -> Found {
    Found {
        source: source.to_owned(),
        hash: hash.to_owned(),
        place: MemoryPlace::All,
        draft: draft("prefers-short-answers", text),
    }
}

#[tokio::test]
async fn an_import_is_named_by_its_content_and_a_deleted_one_stays_gone() {
    let (shared, _top) = daemon();
    let text = "Answer in three lines or fewer.";
    assert!(!imported(&shared).unwrap());
    assert_eq!(import(&shared, Vec::new()).unwrap(), 0);
    assert!(imported(&shared).unwrap());

    assert_eq!(
        import(&shared, vec![found("a/one.md", "1", text)]).unwrap(),
        1
    );
    let id: MemoryId = "71d6b333-0e45-8533-bd3c-89f1f27f91f6".parse().unwrap();
    assert_eq!(ids(&shared), [id]);

    delete(&shared, id, None).unwrap();
    assert_eq!(
        import(&shared, vec![found("b/one.md", "2", text)]).unwrap(),
        0
    );
    assert_eq!(ids(&shared), []);
}

#[tokio::test]
async fn an_import_stores_a_token_redacted_and_reads_a_file_once() {
    let (shared, _top) = daemon();
    let text = format!("Push with glpat-{}.", "a1".repeat(12));

    assert_eq!(
        import(&shared, vec![found("a/one.md", "1", &text)]).unwrap(),
        1
    );
    assert_eq!(
        import(&shared, vec![found("a/one.md", "1", "Changed.")]).unwrap(),
        0
    );

    let memories = read(&shared, None).unwrap();
    assert_eq!(memories[0].draft.text, "Push with [redacted].");
    assert_eq!(memories.len(), 1);
}

/// Every id of `shared`'s memory as another Machine is sent it.
fn sent(shared: &Shared) -> Vec<MemoryRow> {
    let (marks, more) = marks(shared, None).unwrap();
    assert!(!more);
    let ids: Vec<MemoryId> = marks.into_iter().map(|(id, _)| id).collect();
    rows(shared, &ids).unwrap()
}

#[tokio::test]
async fn another_machines_rows_come_out_the_same_in_any_order_and_twice() {
    let (first, _first_top) = daemon();
    let gone = add(&first, MemoryPlace::All, "gone", 1);
    let kept = add(&first, repository(), "kept", 2);
    let live = sent(&first);
    delete(&first, gone.id, None).unwrap();
    let after = sent(&first);

    let (second, _second_top) = daemon();
    assert!(take_in(&second, live.clone()).unwrap());
    assert!(take_in(&second, after.clone()).unwrap());
    let (third, _third_top) = daemon();
    assert!(take_in(&third, after.clone()).unwrap());
    assert!(!take_in(&third, live).unwrap());

    assert!(!take_in(&second, after).unwrap());
    assert_eq!(read(&second, None).unwrap(), std::slice::from_ref(&kept));
    assert_eq!(read(&third, None).unwrap(), std::slice::from_ref(&kept));
    assert_eq!(sent(&second), sent(&third));
    assert_eq!(marks(&third, Some(gone.id)).unwrap().0, [(kept.id, true)]);
}

#[tokio::test]
async fn a_projects_own_memory_never_leaves_and_isnt_taken_in() {
    let (shared, _top) = daemon();
    let project = MemoryPlace::Project {
        project: ProjectId::from_uuid(uuid::Uuid::from_u128(2)),
    };
    let own = add(&shared, project, "local", 1);

    assert_eq!(marks(&shared, None).unwrap().0, []);
    assert_eq!(rows(&shared, &[own.id]).unwrap(), []);
    let row = MemoryRow {
        id: own.id,
        memory: Some(own),
    };
    let (other, _other_top) = daemon();
    assert!(!take_in(&other, vec![row]).unwrap());
    assert_eq!(read(&other, None).unwrap(), []);
}

#[tokio::test]
async fn a_move_keeps_who_saved_it_and_buries_the_old_row() {
    let (shared, _top) = daemon();
    let old = add(&shared, MemoryPlace::All, "style", 1);

    relocate(&shared, &[old.id, old.id], &repository()).unwrap();

    let moved = read(&shared, None).unwrap();
    assert_eq!(moved.len(), 1);
    assert_ne!(moved[0].id, old.id);
    assert_eq!(moved[0].place, repository());
    assert_eq!(moved[0].by, old.by);
    assert_eq!(marks(&shared, None).unwrap().0[0], (old.id, false));

    relocate(&shared, &[moved[0].id], &repository()).unwrap();
    assert_eq!(read(&shared, None).unwrap(), moved);
}

#[tokio::test]
async fn a_users_save_changes_the_text_and_the_place_in_one_step_or_not_at_all() {
    let (shared, _top) = daemon();
    let old = add(&shared, MemoryPlace::All, "style", 1);
    let edit = |text: &str| {
        save(
            &shared,
            repository(),
            draft("style", text),
            &Replaces::User(Some(old.id)),
            agent(2),
        )
    };

    assert!(matches!(edit(""), Err(Refused::Invalid(_))));
    assert_eq!(read(&shared, None).unwrap(), std::slice::from_ref(&old));

    let new = edit("Shorter.").unwrap();
    assert_eq!(read(&shared, None).unwrap(), std::slice::from_ref(&new));
    assert_eq!((new.place, new.by), (repository(), agent(2)));
}

#[tokio::test]
async fn a_users_save_of_the_place_alone_keeps_who_saved_it_and_nothing_new_writes_nothing() {
    let (shared, _top) = daemon();
    let old = add(&shared, MemoryPlace::All, "style", 1);
    let keep = |place: MemoryPlace, id: MemoryId| {
        save(
            &shared,
            place,
            old.draft.clone(),
            &Replaces::User(Some(id)),
            agent(2),
        )
        .unwrap()
    };

    assert_eq!(keep(MemoryPlace::All, old.id), old);
    assert_eq!(marks(&shared, None).unwrap().0, [(old.id, true)]);

    let moved = keep(repository(), old.id);
    assert_ne!(moved.id, old.id);
    assert_eq!((&moved.place, &moved.by), (&repository(), &old.by));
    assert_eq!(read(&shared, None).unwrap(), [moved]);
}

/// The count of a switch taken from another Machine is on disk with its value.
#[tokio::test]
async fn a_received_switch_keeps_its_count_across_a_restart() {
    let (shared, top) = daemon();
    let theirs = MemorySwitch {
        revision: 7,
        on: false,
    };
    switch::adopt(&shared, theirs).unwrap();
    drop(shared);

    let shared = open_harnessless(top.path());

    assert_eq!(switch::current(&shared).unwrap(), theirs);
}
