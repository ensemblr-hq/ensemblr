use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ensemblr_core::memory::{Memory, MemoryKind, MemoryPlace};
use ensemblr_core::paths::Places;
use ensemblr_fake_harness::{FakeConfig, FakeJournal, Script};
use ensemblr_protocol::{MemorySwitch, NewSession, Request, Response};
use ensemblr_sandbox::claude_projects_name;
use tempfile::TempDir;

use super::{claude_home, run, start};
use crate::PATIENCE;
use crate::config::Config;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::memory::switch;
use crate::memory::{delete, read, relocate, settled};
use crate::shared::Shared;

/// A daemon with an empty memory and a made-up home.
struct World {
    /// The daemon.
    shared: Arc<Shared>,
    /// The temp folder all of it lives in, links resolved.
    top: PathBuf,
    /// Keeps the folder.
    _dir: TempDir,
}

impl World {
    /// A new one, with Shared memory on, as it starts.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let top = fs::canonicalize(dir.path()).unwrap();
        let mut config = Config::new(Places::under(&top.join("dirs")))
            .without_file_watching()
            .with_login_environment(Vec::new());
        config.harness_homes.home = top.join("home");
        config.import_memories = true;
        let shared = Shared::open(config).unwrap();
        Self {
            shared,
            top,
            _dir: dir,
        }
    }

    /// A repository at `path` under the temp folder, with the `origin` of
    /// `name`. Returns where it is.
    fn repository(&self, path: &str, name: &str) -> PathBuf {
        let at = self.top.join(path);
        fs::create_dir_all(&at).unwrap();
        for args in [
            vec!["init", "--quiet"],
            vec![
                "remote",
                "add",
                "origin",
                &format!("https://example.com/acme/{name}.git"),
            ],
        ] {
            let done = Command::new("git").arg("-C").arg(&at).args(args).status();
            assert!(done.unwrap().success());
        }
        at
    }

    /// Writes `text` as the memory `file` of the folder Claude Code keeps for
    /// `directory`. Returns the file.
    fn memory(&self, directory: &Path, file: &str, text: &str) -> PathBuf {
        let folder = self
            .top
            .join("home/.claude/projects")
            .join(claude_projects_name(directory))
            .join("memory");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(file);
        fs::write(&path, text).unwrap();
        path
    }

    /// Runs one import and returns the live memories.
    async fn import(&self) -> Vec<Memory> {
        run(Arc::clone(&self.shared)).await;
        read(&self.shared, None).unwrap()
    }
}

/// The repository place of the made-up `name`.
fn filed(name: &str) -> MemoryPlace {
    MemoryPlace::Repository {
        origin: format!("example.com/acme/{name}"),
    }
}

/// The memory named `name`.
fn named<'a>(memories: &'a [Memory], name: &str) -> &'a Memory {
    memories
        .iter()
        .find(|memory| memory.draft.name == name)
        .unwrap()
}

/// Every file and folder under `at`, with each file's bytes.
fn tree(at: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() && !path.is_symlink() {
            all.extend(tree(&path));
        }
        all.push((path.clone(), fs::read(&path).ok()));
    }
    all.sort();
    all
}

#[tokio::test]
async fn a_folder_that_fits_one_repository_is_filed_there_with_either_front_matter() {
    let world = World::new();
    let heron = world.repository("work/heron.app", "heron");
    world.memory(
        &heron,
        "tone.md",
        "---\nname: How to answer\ndescription: Keep it short\ntype: feedback\n---\n\nShort.\n",
    );
    world.memory(
        &heron,
        "deploy.md",
        "---\nmetadata:\n  type: reference\n---\n# Deploys run on Mondays\nMore.\n",
    );
    world.memory(&heron, "MEMORY.md", "- [tone](tone.md)\n");
    world.memory(&heron, "notes.txt", "not a memory");
    let gone = world.top.join("work/gone");
    world.memory(&gone, "old.md", "Kept.\n");

    let memories = world.import().await;

    assert_eq!(memories.len(), 3);
    let tone = named(&memories, "How to answer");
    assert_eq!(tone.place, filed("heron"));
    assert_eq!(tone.draft.kind.as_str(), "feedback");
    assert_eq!(tone.draft.description, "Keep it short");
    assert_eq!(tone.draft.text, "Short.");
    let deploy = named(&memories, "deploy");
    assert_eq!(deploy.draft.kind.as_str(), "reference");
    assert_eq!(deploy.draft.description, "Deploys run on Mondays");
    assert_eq!(
        named(&memories, "old").place,
        MemoryPlace::Unfiled {
            folder: claude_projects_name(&gone)
        }
    );
}

#[tokio::test]
async fn a_folder_that_two_repositories_fit_is_unfiled() {
    let world = World::new();
    let nested = world.repository("work/a/b", "nested");
    world.repository("work/a-b", "dashed");
    world.memory(&nested, "note.md", "Which one?\n");

    let memories = world.import().await;

    assert!(matches!(memories[0].place, MemoryPlace::Unfiled { .. }));
}

#[tokio::test]
async fn a_file_is_taken_once_and_a_changed_one_adds_its_text() {
    let world = World::new();
    let heron = world.repository("heron", "heron");
    let file = world.memory(&heron, "note.md", "First.\n");
    let first = world.import().await;
    assert_eq!(world.import().await, first);

    fs::write(&file, "Second.\n").unwrap();
    let mut texts: Vec<String> = world
        .import()
        .await
        .into_iter()
        .map(|memory| memory.draft.text)
        .collect();
    texts.sort();

    assert_eq!(texts, ["First.", "Second."]);
}

#[tokio::test]
async fn a_memory_moved_or_deleted_stays_so_once_its_folder_fits_a_repository() {
    let world = World::new();
    let later = world.top.join("later");
    world.memory(&later, "moved.md", "Move me.\n");
    world.memory(&later, "deleted.md", "Delete me.\n");
    let memories = world.import().await;
    delete(&world.shared, named(&memories, "deleted").id, None).unwrap();
    relocate(
        &world.shared,
        &[named(&memories, "moved").id],
        &MemoryPlace::All,
    )
    .unwrap();

    world.repository("later", "later");
    let after = world.import().await;

    assert_eq!(after.len(), 1);
    assert_eq!(after[0].place, MemoryPlace::All);
}

#[tokio::test]
async fn a_user_memory_is_for_all_repositories_in_the_first_run_only() {
    let world = World::new();
    let heron = world.repository("heron", "heron");
    world.memory(&heron, "early.md", "---\ntype: user\n---\nEarly.\n");
    world.import().await;
    world.memory(&heron, "late.md", "---\ntype: user\n---\nLate.\n");

    let memories = world.import().await;

    assert_eq!(named(&memories, "early").place, MemoryPlace::All);
    assert_eq!(named(&memories, "late").place, filed("heron"));
}

#[tokio::test]
async fn a_secret_is_redacted_a_link_not_followed_and_nothing_under_claude_written() {
    let world = World::new();
    let heron = world.repository("heron", "heron");
    let token = format!("ghp_{}", "A".repeat(36));
    let file = world.memory(&heron, "key.md", &format!("The token is {token}.\n"));
    world.memory(&heron, "long.md", &"x".repeat(16_385));
    let outside = world.top.join("outside.md");
    fs::write(&outside, "Behind a link.\n").unwrap();
    symlink(&outside, file.with_file_name("linked.md")).unwrap();
    let elsewhere = world.top.join("elsewhere/memory");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("far.md"), "Far.\n").unwrap();
    let claude = world.top.join("home/.claude");
    symlink(world.top.join("elsewhere"), claude.join("projects/-linked")).unwrap();
    let before = tree(&claude);

    let memories = world.import().await;

    assert_eq!(memories.len(), 1);
    assert_eq!(memories[0].draft.text, "The token is [redacted].");
    assert_eq!(tree(&claude), before);
}

/// A folder whose only file is a `MEMORY.md` with notes of its own is one
/// memory; an index of links alone is none.
#[tokio::test]
async fn an_index_that_is_the_only_file_is_taken_when_it_holds_notes() {
    let world = World::new();
    let heron = world.repository("heron", "heron");
    let kite = world.repository("kite", "kite");
    world.memory(&heron, "MEMORY.md", "# Index\n\nDeploys run on Mondays.\n");
    world.memory(&kite, "MEMORY.md", "# Index\n\n- [tone](tone.md)\n");

    let memories = world.import().await;

    assert_eq!(memories.len(), 1);
    assert_eq!(memories[0].place, filed("heron"));
    assert_eq!(memories[0].draft.kind, MemoryKind::Project);
}

#[test]
fn claude_config_dir_moves_the_folder() {
    let home = Path::new("/home/ada");
    let set = |value: &str| vec![("CLAUDE_CONFIG_DIR".into(), value.into())];
    assert_eq!(claude_home(&[], home), home.join(".claude"));
    assert_eq!(
        claude_home(&set("/srv/claude"), home),
        Path::new("/srv/claude")
    );
    assert_eq!(claude_home(&set("relative"), home), home.join(".claude"));
}

#[tokio::test(start_paused = true)]
async fn a_launch_waits_for_the_first_import_and_not_forever() {
    let world = World::new();
    let started = tokio::time::Instant::now();
    settled(&world.shared).await;
    assert_eq!(started.elapsed(), std::time::Duration::from_secs(10));

    world.memory(&world.top.join("gone"), "note.md", "Note.\n");
    start(&world.shared);
    settled(&world.shared).await;

    assert!(*world.shared.memory_imported.borrow());
}

#[tokio::test]
async fn turning_it_on_from_either_side_starts_the_import() {
    let world = World::new();
    let gone = world.top.join("gone");
    let theirs = MemorySwitch {
        revision: 10,
        on: true,
    };

    switch::set(&world.shared, false).unwrap();
    world.memory(&gone, "here.md", "Turned on here.\n");
    switch::set(&world.shared, true).unwrap();
    imported(&world.shared, 1).await;

    switch::set(&world.shared, false).unwrap();
    world.memory(&gone, "there.md", "Turned on at another Machine.\n");
    switch::adopt(&world.shared, theirs).unwrap();
    imported(&world.shared, 2).await;
}

/// Waits until the memory of `shared` holds `count` memories.
async fn imported(shared: &Shared, count: usize) {
    tokio::time::timeout(PATIENCE, async {
        while read(shared, None).unwrap().len() < count {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the import ran");
}

#[tokio::test]
async fn a_sessions_launch_waits_for_the_first_import() {
    let home = tempfile::tempdir().unwrap();
    let journal = FakeJournal::default();
    let fixture = Fixture::with_config(|config| {
        *config = config.clone().with_login_environment(Vec::new());
        config.harness_homes.home = home.path().to_owned();
        config.import_memories = true;
        let script = PathBuf::from("hello.jsonl");
        let text = r#"{"step":"text","literal":"Hello."}"#;
        config.fake = Some(FakeConfig {
            journal: Some(journal.clone()),
            ..FakeConfig::new(BTreeMap::from([(
                "hello".to_owned(),
                Script::parse(&script, text).unwrap(),
            )]))
        });
    })
    .await;
    let shared = Arc::clone(&fixture.shared);
    let memory = home.path().join(".claude/projects/-gone/memory");
    fs::create_dir_all(&memory).unwrap();
    fs::write(memory.join("note.md"), "Note.\n").unwrap();
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: fixture.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };

    let launching = Arc::clone(&shared);
    let launch =
        tokio::spawn(
            async move { crate::ops::handle(&launching, Request::StartSession(new)).await },
        );
    tokio::time::timeout(PATIENCE, async {
        while shared.memory_imported.receiver_count() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!launch.is_finished());

    start(&shared);
    let started = tokio::time::timeout(PATIENCE, launch).await.unwrap();

    assert!(matches!(
        started.unwrap(),
        Ok(Response::SessionStarted { .. })
    ));
    assert_eq!(read(&shared, None).unwrap().len(), 1);
}
