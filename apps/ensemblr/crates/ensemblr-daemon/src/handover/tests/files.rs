//! `.context/`, transcripts and timelines (plan §4.2 #7, §2.5.7).

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use ensemblr_core::sync::{ContextContent, ContextFile};
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{HarnessId, HarnessSessionId, RepoPath, SessionId};
use ensemblr_event::BlobHash;
use rusqlite::params;

use super::super::PartReason;
use super::super::history::place;
use super::{Machine, round, two};
use crate::sync::port::SyncPort as _;

#[tokio::test]
async fn a_context_file_that_cant_be_put_safely_is_left_and_the_rest_lands() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _two, workspace) = two(temp.path()).await;
    let worktree = one.worktree(workspace);
    let context = worktree.join(".context");
    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("target.md"), "precious\n").unwrap();
    symlink(&outside, context.join("linked")).unwrap();
    symlink(outside.join("target.md"), context.join("target.md")).unwrap();
    let source = temp.path().join("source.md");
    fs::write(&source, "carried\n").unwrap();
    let blob = one.port.upload(&[source.as_path()]).await.unwrap()[0];
    let logged: BTreeMap<RepoPath, ContextContent> =
        ["ok.md", "deep/ok.md", "linked/escape.md", "target.md"]
            .into_iter()
            .map(|path| {
                (
                    RepoPath::parse(path).unwrap(),
                    ContextContent::Stored { blob },
                )
            })
            .collect();

    super::super::context::bring_down(&one.shared, &one.port, (workspace, &worktree), &logged)
        .await
        .unwrap();

    assert_eq!(
        fs::read_to_string(context.join("ok.md")).unwrap(),
        "carried\n"
    );
    assert_eq!(
        fs::read_to_string(context.join("deep/ok.md")).unwrap(),
        "carried\n"
    );
    assert!(!outside.join("escape.md").exists());
    assert_eq!(
        fs::read_to_string(outside.join("target.md")).unwrap(),
        "precious\n"
    );
    for climbing in ["../x.md", "/etc/x.md", "a/../../x.md"] {
        let file = format!(r#"{{"path":"{climbing}","content":{{"kind":"removed"}}}}"#);
        assert!(
            serde_json::from_str::<ContextFile>(&file).is_err(),
            "{climbing}"
        );
    }
}

#[tokio::test]
async fn context_files_go_up_once_and_a_removal_comes_down() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let context = one.worktree(workspace).join(".context");
    fs::write(context.join("plan.md"), "plan\n").unwrap();
    fs::write(context.join("notes.md"), "notes\n").unwrap();
    one.store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();
    fs::remove_file(context.join("notes.md")).unwrap();
    fs::write(one.worktree(workspace).join("work.txt"), "work\n").unwrap();
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);

    two.apply(workspace).await.unwrap();

    let there = two.worktree(workspace).join(".context");
    let logged = one.sync(workspace).context;
    assert_eq!(fs::read_to_string(there.join("plan.md")).unwrap(), "plan\n");
    assert!(!there.join("notes.md").exists());
    assert!(matches!(
        logged.get(&RepoPath::parse("plan.md").unwrap()),
        Some(ContextContent::Stored { blob }) if blob.hash == BlobHash::of(b"plan\n")
    ));
    assert_eq!(
        logged.get(&RepoPath::parse("notes.md").unwrap()),
        Some(&ContextContent::Removed)
    );
    assert!(!logged.contains_key(&RepoPath::parse(".gitignore").unwrap()));
}

/// Writes `text` as the transcript `harness` keeps of `id` for a turn in
/// `worktree` on `machine`.
fn transcript(
    machine: &Machine,
    (harness, id): (HarnessId, HarnessSessionId),
    worktree: &Path,
    text: &str,
) {
    let at = place(&machine.homes, harness, id.to_base(), worktree).unwrap();
    fs::create_dir_all(at.path.parent().unwrap()).unwrap();
    fs::write(&at.path, text).unwrap();
}

#[tokio::test]
async fn each_harnesss_transcript_arrives_where_that_harness_looks_on_the_other_machine() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);
    let pi_header = "{\"type\":\"session\",\"timestamp\":\"2026-10-26T09:15:00.123Z\"}\n";
    let mut moved = Vec::new();
    for (harness, text) in [
        (HarnessId::ClaudeCode, "{\"claude\":1}\n"),
        (HarnessId::Codex, "{\"codex\":1}\n"),
        (HarnessId::Pi, pi_header),
    ] {
        let id = HarnessSessionId::from_uuid(uuid::Uuid::now_v7());
        one.open_session(workspace, harness, id);
        transcript(&one, (harness, id), &here, text);
        moved.push((harness, id, text));
    }
    one.store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();
    transcript(
        &one,
        (HarnessId::ClaudeCode, moved[0].1),
        &here,
        "{\"claude\":1}\n{\"claude\":2}\npartial",
    );
    fs::write(here.join("work.txt"), "work\n").unwrap();
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);

    two.apply(workspace).await.unwrap();

    let there = two.worktree(workspace);
    for (index, (harness, id, text)) in moved.iter().enumerate() {
        let at = place(&two.homes, *harness, id.to_base(), &there).unwrap();
        let expected = if index == 0 {
            "{\"claude\":1}\n{\"claude\":2}\n"
        } else {
            *text
        };
        assert_eq!(
            fs::read_to_string(&at.path).unwrap(),
            expected,
            "{harness:?}"
        );
        assert!(
            at.path.starts_with(two.top.join("home")),
            "{}",
            at.path.display()
        );
    }
    let claude = place(
        &two.homes,
        HarnessId::ClaudeCode,
        moved[0].1.to_base(),
        &there,
    )
    .unwrap();
    let claude_here = place(
        &one.homes,
        HarnessId::ClaudeCode,
        moved[0].1.to_base(),
        &here,
    )
    .unwrap();
    assert_ne!(claude.root.file_name(), claude_here.root.file_name());
    let pi = place(&two.homes, HarnessId::Pi, moved[2].1.to_base(), &there).unwrap();
    assert!(
        pi.path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("2026-10-26T09-15-00-123Z_"),
        "{}",
        pi.path.display()
    );
    let parts = one.sync(workspace).transcripts;
    let claude_parts = &parts[&parts.keys().copied().min().unwrap()];
    assert_eq!(
        claude_parts
            .iter()
            .map(|part| part.part)
            .collect::<Vec<_>>(),
        [0, 1]
    );
}

/// Appends entries `range` to `session`'s timeline on `machine`.
fn entries(machine: &Machine, session: SessionId, range: std::ops::RangeInclusive<u64>) {
    machine
        .shared
        .state
        .store()
        .local(|sql| {
            for seq in range {
                let entry = TimelineEntry {
                    seq: TimelineSeq(seq),
                    turn: 1,
                    at: 1_000,
                    parent_call: None,
                    kind: EntryKind::Text {
                        text: format!("entry {seq}"),
                        incomplete: false,
                    },
                };
                sql.execute(
                    "INSERT INTO timeline (session, seq, turn, kind, parent_call, body, at) \
                     VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6)",
                    params![
                        session.to_string(),
                        i64::try_from(seq).unwrap(),
                        entry.turn,
                        entry.kind.code(),
                        serde_json::to_string(&entry).unwrap(),
                        entry.at
                    ],
                )?;
            }
            Ok(())
        })
        .unwrap();
}

/// `session`'s timeline bodies on `machine`, in order.
fn timeline(machine: &Machine, session: SessionId) -> Vec<String> {
    machine
        .shared
        .state
        .store()
        .read(|sql| {
            let mut statement =
                sql.prepare("SELECT body FROM timeline WHERE session = ?1 ORDER BY seq")?;
            let bodies = statement
                .query_map([session.to_string()], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(bodies)
        })
        .unwrap()
}

#[tokio::test]
async fn a_sessions_timeline_arrives_in_ranges_and_isnt_sent_back() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let session = one.open_session(
        workspace,
        HarnessId::Fake,
        HarnessSessionId::from_uuid(uuid::Uuid::now_v7()),
    );
    entries(&one, session, 1..=3);
    one.store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();
    entries(&one, session, 4..=5);
    fs::write(one.worktree(workspace).join("work.txt"), "work\n").unwrap();
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);

    two.apply(workspace).await.unwrap();
    fs::write(two.worktree(workspace).join("more.txt"), "more\n").unwrap();
    two.store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(timeline(&two, session), timeline(&one, session));
    assert_eq!(timeline(&two, session).len(), 5);
    let ranges: Vec<_> = two.sync(workspace).timelines[&session]
        .iter()
        .map(|range| (range.from.0, range.through.0))
        .collect();
    assert_eq!(ranges, [(1, 3), (4, 5)]);
}
