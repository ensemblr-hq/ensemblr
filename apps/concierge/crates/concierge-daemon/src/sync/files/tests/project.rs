//! A Project's Instructions and Memory merging three ways (ADR 0075).

use std::fs::{self, OpenOptions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use concierge_core::Project;
use concierge_event::{BlobHash, Event, FileContent, ProjectEvent};
use concierge_protocol::RequestId;
use ensemblr_socket::server::{ConnectionId, Outbox};

use super::support::{Machine, Server, project, sequence, write};
use crate::connection::Subscriber;
use crate::sync::files::project::{Memo, pass_remembering};
use crate::sync::files::{conflicts, project as pass_module};
use crate::sync::machine_name;

fn directory(machine: &Machine, project: &Project) -> PathBuf {
    machine.shared.layout.project_directory(project)
}

fn memory(machine: &Machine, project: &Project) -> PathBuf {
    machine.shared.layout.memory_directory(project.id())
}

async fn pass(machine: &Machine, project: &Project) {
    pass_module::pass(&machine.shared, &machine.server, project)
        .await
        .unwrap();
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn set_modified(path: &Path, time: SystemTime) {
    OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

/// Two Machines that hold `project`, a Project the first made.
async fn two_machines(n: u128) -> (Server, Machine, Machine, Project) {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let project = project(n);
    laptop
        .append(vec![Event::Project(ProjectEvent::Created(project.clone()))])
        .await;
    studio.take_from(&laptop).await;
    (server, laptop, studio, project)
}

async fn stored(machine: &Machine, project: &Project) -> Vec<(PathBuf, bool)> {
    let id = project.id();
    machine
        .shared
        .store
        .read(move |reader| reader.project_files(id))
        .await
        .unwrap()
        .into_iter()
        .map(|entry| {
            (
                entry.file.path,
                matches!(entry.content, FileContent::Stored(_)),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn instructions_and_memory_come_down_on_another_machine_and_an_empty_file_isnt_a_conflict() {
    let (_server, laptop, studio, project) = two_machines(10).await;
    write(
        &directory(&laptop, &project).join("CLAUDE.md"),
        "Be brief.\n",
    );
    write(
        &memory(&laptop, &project).join("MEMORY.md"),
        "- [a](topics/a.md)\n",
    );
    write(&memory(&laptop, &project).join("topics/a.md"), "about a\n");
    write(
        &directory(&laptop, &project).join("notes.txt"),
        "not an Instructions file",
    );
    // The Studio made its empty Instructions file before anything came down.
    write(&directory(&studio, &project).join("CLAUDE.md"), "");

    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    assert_eq!(
        text(&directory(&studio, &project).join("CLAUDE.md")).as_deref(),
        Some("Be brief.\n")
    );
    assert_eq!(
        text(&memory(&studio, &project).join("MEMORY.md")).as_deref(),
        Some("- [a](topics/a.md)\n")
    );
    assert_eq!(
        text(&memory(&studio, &project).join("topics/a.md")).as_deref(),
        Some("about a\n")
    );
    assert_eq!(text(&directory(&studio, &project).join("notes.txt")), None);
    assert_eq!(
        conflicts(&studio.shared, &project).await,
        Vec::<PathBuf>::new()
    );
    assert_eq!(stored(&laptop, &project).await.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pass_with_nothing_changed_records_nothing() {
    let (_server, laptop, _studio, project) = two_machines(11).await;
    write(&directory(&laptop, &project).join("CLAUDE.md"), "rules\n");
    pass(&laptop, &project).await;
    let before = sequence(&laptop).await;

    pass(&laptop, &project).await;

    let after = sequence(&laptop).await;
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread")]
async fn edits_to_different_lines_merge_into_one_file_that_goes_up() {
    let (_server, laptop, studio, project) = two_machines(12).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    write(&file(&laptop), "1\n2\n3\n4\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    assert_eq!(text(&file(&studio)).as_deref(), Some("1\n2\n3\n4\n"));

    write(&file(&laptop), "ONE\n2\n3\n4\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\n2\n3\nFOUR\n");
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    assert_eq!(text(&file(&studio)).as_deref(), Some("ONE\n2\n3\nFOUR\n"));
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;
    assert_eq!(text(&file(&laptop)).as_deref(), Some("ONE\n2\n3\nFOUR\n"));
    assert_eq!(
        conflicts(&studio.shared, &project).await,
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        conflicts(&laptop.shared, &project).await,
        Vec::<PathBuf>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_line_edited_on_both_sides_keeps_the_newer_and_the_older_beside_it() {
    let (_server, laptop, studio, project) = two_machines(13).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    write(&file(&laptop), "1\n2\n3\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    write(&file(&laptop), "1\nlaptop\n3\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\nstudio\n3\n");
    set_modified(
        &file(&studio),
        SystemTime::now() + Duration::from_secs(3600),
    );
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    // The file here is newer than the log's version: it wins.
    assert_eq!(text(&file(&studio)).as_deref(), Some("1\nstudio\n3\n"));
    let copy = directory(&studio, &project).join(format!(
        "CLAUDE.conflict-{}.md",
        machine_name(&studio.shared, laptop.id())
    ));
    assert_eq!(
        text(&copy).as_deref(),
        Some("1\nlaptop\n3\n"),
        "named for the Machine whose version lost"
    );
    assert_eq!(
        conflicts(&studio.shared, &project).await,
        vec![copy.clone()]
    );
    // Everything reaches the Laptop, the copy too, so its Project shows the badge.
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;
    assert_eq!(text(&file(&laptop)).as_deref(), Some("1\nstudio\n3\n"));
    let laptops_copy = directory(&laptop, &project).join(copy.file_name().unwrap());
    assert_eq!(text(&laptops_copy).as_deref(), Some("1\nlaptop\n3\n"));
    assert_eq!(
        conflicts(&laptop.shared, &project).await,
        vec![laptops_copy.clone()]
    );
    // Deleting the copy syncs like any other change, and the badge goes.
    fs::remove_file(&laptops_copy).unwrap();
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    assert!(!copy.exists());
    assert_eq!(
        conflicts(&studio.shared, &project).await,
        Vec::<PathBuf>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn when_the_log_is_the_newer_version_this_machines_is_the_one_kept_beside_the_file() {
    let (_server, laptop, studio, project) = two_machines(14).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    write(&file(&laptop), "1\n2\n3\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    write(&file(&laptop), "1\nlaptop\n3\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\nstudio\n3\n");
    set_modified(&file(&studio), UNIX_EPOCH + Duration::from_secs(1000));
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    assert_eq!(text(&file(&studio)).as_deref(), Some("1\nlaptop\n3\n"));
    let copy = directory(&studio, &project).join(format!(
        "CLAUDE.conflict-{}.md",
        machine_name(&studio.shared, studio.id())
    ));
    assert_eq!(text(&copy).as_deref(), Some("1\nstudio\n3\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_memory_file_in_conflict_keeps_its_copy_beside_it_in_the_memory_folder() {
    let (_server, laptop, studio, project) = two_machines(15).await;
    let file = |machine: &Machine| memory(machine, &project).join("topics/a.md");
    write(&file(&laptop), "x\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    write(&file(&laptop), "laptop\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "studio\n");
    set_modified(
        &file(&studio),
        SystemTime::now() + Duration::from_secs(3600),
    );
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    let copy = memory(&studio, &project).join(format!(
        "topics/a.conflict-{}.md",
        machine_name(&studio.shared, laptop.id())
    ));
    assert_eq!(text(&copy).as_deref(), Some("laptop\n"));
    assert_eq!(conflicts(&studio.shared, &project).await, vec![copy]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_wins_over_a_removal_on_either_side() {
    let (_server, laptop, studio, project) = two_machines(16).await;
    let file = |machine: &Machine, name: &str| directory(machine, &project).join(name);
    write(&file(&laptop, "CLAUDE.md"), "a\n");
    write(&file(&laptop, "CLAUDE.conflict-old.md"), "b\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    // The Laptop removes the first and changes the second; the Studio does
    // the opposite.
    fs::remove_file(file(&laptop, "CLAUDE.md")).unwrap();
    write(&file(&laptop, "CLAUDE.conflict-old.md"), "b, changed\n");
    pass(&laptop, &project).await;
    write(&file(&studio, "CLAUDE.md"), "a, changed\n");
    fs::remove_file(file(&studio, "CLAUDE.conflict-old.md")).unwrap();
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    assert_eq!(
        text(&file(&studio, "CLAUDE.md")).as_deref(),
        Some("a, changed\n")
    );
    assert_eq!(
        text(&file(&studio, "CLAUDE.conflict-old.md")).as_deref(),
        Some("b, changed\n")
    );
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;
    assert_eq!(
        text(&file(&laptop, "CLAUDE.md")).as_deref(),
        Some("a, changed\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_removed_on_one_machine_is_removed_on_the_other() {
    let (_server, laptop, studio, project) = two_machines(17).await;
    let file = |machine: &Machine| memory(machine, &project).join("old.md");
    write(&file(&laptop), "old\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    assert!(file(&studio).exists());

    fs::remove_file(file(&laptop)).unwrap();
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    assert!(!file(&studio).exists());
}

/// Makes both `laptop` and `studio` agree that `project`'s `CLAUDE.md` holds
/// `content`.
async fn agreed(laptop: &Machine, studio: &Machine, project: &Project, content: &str) {
    write(&directory(laptop, project).join("CLAUDE.md"), content);
    pass(laptop, project).await;
    studio.take_from(laptop).await;
    pass(studio, project).await;
    assert_eq!(
        text(&directory(studio, project).join("CLAUDE.md")).as_deref(),
        Some(content)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_sent_before_the_other_machine_heard_of_it_is_merged_when_it_arrives_late() {
    let (_server, laptop, studio, project) = two_machines(18).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n4\n").await;

    // Both edit while the other is out of reach, and the Studio's goes up
    // after the Laptop's, before the Laptop has heard of it.
    write(&file(&laptop), "ONE\n2\n3\n4\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\n2\n3\nFOUR\n");
    pass(&studio, &project).await;
    laptop.exchange(&studio).await;
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;

    for machine in [&laptop, &studio] {
        assert_eq!(text(&file(machine)).as_deref(), Some("ONE\n2\n3\nFOUR\n"));
        assert_eq!(
            conflicts(&machine.shared, &project).await,
            Vec::<PathBuf>::new()
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_edit_sent_late_is_kept_beside_the_file_instead_of_being_overwritten() {
    let (_server, laptop, studio, project) = two_machines(19).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n").await;

    write(&file(&laptop), "1\nlaptop\n3\n");
    pass(&laptop, &project).await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    write(&file(&studio), "1\nstudio\n3\n");
    pass(&studio, &project).await;
    laptop.exchange(&studio).await;
    pass(&laptop, &project).await;

    // The log's version is the later one; the Laptop's own is kept beside it.
    assert_eq!(text(&file(&laptop)).as_deref(), Some("1\nstudio\n3\n"));
    let copy = directory(&laptop, &project).join(format!(
        "CLAUDE.conflict-{}.md",
        machine_name(&laptop.shared, laptop.id())
    ));
    assert_eq!(text(&copy).as_deref(), Some("1\nlaptop\n3\n"));
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    assert_eq!(text(&file(&studio)).as_deref(), Some("1\nstudio\n3\n"));
    assert_eq!(conflicts(&studio.shared, &project).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_sent_late_doesnt_take_a_change_the_other_machine_made_before_it_heard() {
    let (_server, laptop, studio, project) = two_machines(20).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "a\n").await;

    write(&file(&studio), "a, changed\n");
    pass(&studio, &project).await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    fs::remove_file(file(&laptop)).unwrap();
    pass(&laptop, &project).await;
    laptop.exchange(&studio).await;
    pass(&studio, &project).await;
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;

    assert_eq!(text(&file(&studio)).as_deref(), Some("a, changed\n"));
    assert_eq!(text(&file(&laptop)).as_deref(), Some("a, changed\n"));
}

/// The Studio's file is made newer than the log's, so its version wins.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_copy_made_before_the_upload_failed_still_shows() {
    let (server, laptop, studio, project) = two_machines(30).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n").await;
    write(&file(&laptop), "1\nlaptop\n3\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\nstudio\n3\n");
    set_modified(&file(&studio), SystemTime::now() + Duration::from_secs(60));
    studio.take_from(&laptop).await;
    let failing = server
        .through_fault(&studio.server, |line| line.starts_with("PUT "))
        .await;
    let (frames, mut heard) = tokio::sync::mpsc::channel(64);
    studio.registry.subscribe_list(Subscriber::new(
        RequestId(1),
        Outbox::new(ConnectionId(1), frames),
    ));

    let outcome = pass_module::pass(&studio.shared, &failing, &project).await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(conflicts(&studio.shared, &project).await.len(), 1);
    let told: Vec<String> = std::iter::from_fn(|| heard.try_recv().ok())
        .map(|frame| format!("{frame:?}"))
        .collect();
    assert!(
        told.iter().any(|frame| frame.contains("ProjectsChanged")),
        "{told:?}"
    );
}

/// The name the server keeps the version `content` of a file of `project`
/// under, which `machine`'s log says.
async fn blob_name(machine: &Machine, project: &Project, content: &str) -> String {
    let (id, hash) = (project.id(), BlobHash::of(content.as_bytes()));
    let blob = machine
        .shared
        .store
        .read(move |reader| reader.project_blob(id, &hash))
        .await
        .unwrap()
        .unwrap();
    blob.seal.unwrap().name.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_base_the_server_doesnt_hold_is_merged_as_none() {
    let (server, laptop, studio, project) = two_machines(33).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n4\n").await;
    write(&file(&laptop), "ONE\n2\n3\n4\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\n2\n3\nFOUR\n");
    studio.take_from(&laptop).await;
    let base = blob_name(&studio, &project, "1\n2\n3\n4\n").await;
    server.lose_blob(&studio.server, &base);

    pass(&studio, &project).await;

    assert_eq!(conflicts(&studio.shared, &project).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_base_that_cant_be_fetched_now_is_merged_on_a_later_pass() {
    let (server, laptop, studio, project) = two_machines(31).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n4\n").await;
    write(&file(&laptop), "ONE\n2\n3\n4\n");
    pass(&laptop, &project).await;
    write(&file(&studio), "1\n2\n3\nFOUR\n");
    studio.take_from(&laptop).await;
    let name = blob_name(&studio, &project, "1\n2\n3\n4\n").await;
    let failing = server
        .through_fault(&studio.server, move |line| {
            line.starts_with("GET ") && line.contains(&name)
        })
        .await;

    let outcome = pass_module::pass(&studio.shared, &failing, &project).await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(
        conflicts(&studio.shared, &project).await,
        Vec::<PathBuf>::new()
    );
    assert_eq!(text(&file(&studio)).as_deref(), Some("1\n2\n3\nFOUR\n"));
    pass(&studio, &project).await;
    assert_eq!(text(&file(&studio)).as_deref(), Some("ONE\n2\n3\nFOUR\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_only_touched_is_remembered_with_its_new_time() {
    let (_server, laptop, _studio, project) = two_machines(32).await;
    let file = directory(&laptop, &project).join("CLAUDE.md");
    write(&file, "rules\n");
    pass(&laptop, &project).await;
    set_modified(&file, UNIX_EPOCH + Duration::from_secs(1000));

    pass(&laptop, &project).await;

    let root = directory(&laptop, &project);
    let remembered = laptop
        .shared
        .store
        .read(move |reader| reader.known_hashes_under(&root))
        .await
        .unwrap();
    assert_eq!(
        remembered
            .iter()
            .find(|known| known.path == file)
            .map(|known| known.mtime_nanos),
        Some(1_000_000_000_000)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_memory_folder_that_isnt_there_doesnt_remove_its_files_on_every_machine() {
    let (_server, laptop, studio, project) = two_machines(21).await;
    write(
        &memory(&laptop, &project).join("facts.md"),
        "Ada files in April.\n",
    );
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    let facts = memory(&studio, &project).join("facts.md");
    assert!(facts.exists());
    let before = sequence(&studio).await;

    // The whole folder is gone here, as when a volume isn't mounted.
    fs::remove_dir_all(memory(&studio, &project)).unwrap();
    pass(&studio, &project).await;

    assert_eq!(before, sequence(&studio).await, "nothing was said");
    assert_eq!(
        stored(&studio, &project).await,
        vec![(PathBuf::from("facts.md"), true)]
    );
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;
    assert!(memory(&laptop, &project).join("facts.md").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_memory_file_or_folder_that_cant_be_read_isnt_removed_on_every_machine() {
    let (_server, laptop, studio, project) = two_machines(23).await;
    write(&memory(&laptop, &project).join("secret.md"), "secret\n");
    write(&memory(&laptop, &project).join("closed/a.md"), "a\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    let (secret, closed) = (
        memory(&studio, &project).join("secret.md"),
        memory(&studio, &project).join("closed"),
    );
    assert!(secret.exists() && closed.join("a.md").exists());
    let before = sequence(&studio).await;
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let can_read = fs::read_dir(&closed).is_ok();

    let passed = pass_module::pass(&studio.shared, &studio.server, &project).await;

    // Let the temporary directory be removed.
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    passed.unwrap();
    if can_read {
        // Running as a user that nothing is closed to.
        return;
    }
    assert_eq!(before, sequence(&studio).await, "nothing was said");
    assert_eq!(stored(&studio, &project).await.len(), 2);
    assert!(
        stored(&studio, &project)
            .await
            .iter()
            .all(|(_, held)| *held)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_here_after_a_late_one_arrived_keeps_what_both_machines_added() {
    let (_server, laptop, studio, project) = two_machines(24).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "a\nm1\nm2\nb\n").await;

    // The Laptop sends A; the Studio, which hasn't heard, sends B made from
    // the same version; and then the Laptop adds a line before it has
    // merged what arrived. The log's newest version isn't built on the one
    // the Laptop sent, even though the Laptop's file isn't that one now.
    write(&file(&laptop), "A\nm1\nm2\nb\n");
    pass(&laptop, &project).await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    write(&file(&studio), "a\nm1\nm2\nB\n");
    pass(&studio, &project).await;
    laptop.exchange(&studio).await;
    write(&file(&laptop), "A\nm1\nc\nm2\nb\n");
    pass(&laptop, &project).await;

    assert_eq!(text(&file(&laptop)).as_deref(), Some("A\nm1\nc\nm2\nB\n"));
    assert_eq!(
        conflicts(&laptop.shared, &project).await,
        Vec::<PathBuf>::new()
    );
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    assert_eq!(text(&file(&studio)).as_deref(), Some("A\nm1\nc\nm2\nB\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cant_be_put_down_is_left_out_and_the_others_come_down() {
    let (_server, laptop, studio, project) = two_machines(25).await;
    write(&memory(&laptop, &project).join("a.md"), "from the laptop\n");
    write(&memory(&laptop, &project).join("b.md"), "b\n");
    pass(&laptop, &project).await;
    studio.take_from(&laptop).await;
    // Where the Studio is to put `a.md`, there is a link to a file outside.
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("mine"), "mine\n").unwrap();
    fs::create_dir_all(memory(&studio, &project)).unwrap();
    symlink(
        outside.path().join("mine"),
        memory(&studio, &project).join("a.md"),
    )
    .unwrap();

    pass(&studio, &project).await;

    assert_eq!(
        text(&memory(&studio, &project).join("b.md")).as_deref(),
        Some("b\n")
    );
    assert_eq!(
        fs::read_to_string(outside.path().join("mine")).unwrap(),
        "mine\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pass_that_found_nothing_to_do_isnt_repeated_until_something_changes() {
    let (_server, laptop, _studio, project) = two_machines(26).await;
    let file = directory(&laptop, &project).join("CLAUDE.md");
    write(&file, "rules\n");
    let mut memo = Memo::default();
    let mut looked = async |dirty: bool| {
        pass_remembering(&laptop.shared, &laptop.server, &project, &mut memo, dirty)
            .await
            .unwrap()
    };

    assert!(looked(true).await, "the first pass sends the file");
    assert!(
        looked(false).await,
        "and the next sees that nothing is left"
    );
    assert!(!looked(false).await, "then nothing has changed");
    assert!(looked(true).await, "unless an event named the files");
    write(&file, "rules, and more\n");
    assert!(looked(false).await, "or a file changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_left_unsent_is_looked_at_again_though_it_didnt_change() {
    let (_server, laptop, _studio, project) = two_machines(27).await;
    write(&directory(&laptop, &project).join("CLAUDE.md"), "rules\n");
    // Locked here, so the file can't go up, as when the Account is full.
    let shut = crate::sync::ServerSession {
        keys: None,
        ..laptop.server.clone()
    };
    let mut memo = Memo::default();
    let mut looked = async |dirty: bool| {
        pass_remembering(&laptop.shared, &shut, &project, &mut memo, dirty)
            .await
            .unwrap()
    };

    assert!(looked(true).await);
    assert!(
        looked(false).await,
        "the next pass sends what this one couldn't"
    );
}

/// Makes both `laptop` and `studio` agree that the index of `project`'s
/// Memory holds `content`.
async fn agreed_index(laptop: &Machine, studio: &Machine, project: &Project, content: &str) {
    write(&index(laptop, project), content);
    pass(laptop, project).await;
    studio.take_from(laptop).await;
    pass(studio, project).await;
    assert_eq!(text(&index(studio, project)).as_deref(), Some(content));
}

/// Where the index of `project`'s Memory is on `machine`.
fn index(machine: &Machine, project: &Project) -> PathBuf {
    memory(machine, project).join("MEMORY.md")
}

/// Checks that the index of `project`'s Memory is the same on each of
/// `machines` and holds `lines`, in any order, that the Project shows no
/// Conflict copy there, and that another pass records nothing.
async fn assert_index_settled(machines: &[&Machine], project: &Project, lines: &[&str]) {
    let settled = text(&index(machines[0], project)).unwrap();
    let mut held: Vec<&str> = settled.lines().collect();
    let mut wanted = lines.to_vec();
    held.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(held, wanted);
    for machine in machines {
        assert_eq!(
            text(&index(machine, project)).as_deref(),
            Some(settled.as_str())
        );
        assert_eq!(
            conflicts(&machine.shared, project).await,
            Vec::<PathBuf>::new()
        );
        let before = sequence(machine).await;
        pass(machine, project).await;
        assert_eq!(before, sequence(machine).await, "nothing was said");
    }
}

/// Lets `laptop` and `studio` hear each other and settle `project`'s files,
/// twice: the second time takes what the first one's merge sent.
async fn settle_both(laptop: &Machine, studio: &Machine, project: &Project) {
    for _ in 0..2 {
        laptop.exchange(studio).await;
        pass(laptop, project).await;
        pass(studio, project).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn memories_two_machines_saved_while_apart_are_both_in_the_index() {
    let (_server, laptop, studio, project) = two_machines(40).await;
    agreed_index(&laptop, &studio, &project, "- [Tone](tone.md)\n").await;

    write(
        &index(&laptop, &project),
        "- [Tone](tone.md)\n- [Units](units.md)\n",
    );
    pass(&laptop, &project).await;
    write(
        &index(&studio, &project),
        "- [Tone](tone.md)\n- [Dates](dates.md)\n",
    );
    studio.take_from(&laptop).await;
    pass(&studio, &project).await;
    laptop.take_from(&studio).await;
    pass(&laptop, &project).await;

    assert_index_settled(
        &[&laptop, &studio],
        &project,
        &[
            "- [Tone](tone.md)",
            "- [Units](units.md)",
            "- [Dates](dates.md)",
        ],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_first_indexes_become_one_with_the_lines_of_both() {
    let (_server, laptop, studio, project) = two_machines(41).await;
    write(&index(&laptop, &project), "- [Units](units.md)\n");
    write(&index(&studio, &project), "- [Dates](dates.md)\n");
    pass(&laptop, &project).await;
    pass(&studio, &project).await;

    settle_both(&laptop, &studio, &project).await;

    assert_index_settled(
        &[&laptop, &studio],
        &project,
        &["- [Units](units.md)", "- [Dates](dates.md)"],
    )
    .await;
}

/// The Studio sends two versions before it hears of the Laptop's edit, so
/// the log's newest one was made from a version the Laptop never had.
#[tokio::test(flavor = "multi_thread")]
async fn memories_saved_one_after_the_other_while_apart_all_stay_in_the_index() {
    let (_server, laptop, studio, project) = two_machines(44).await;
    agreed_index(&laptop, &studio, &project, "- [Tone](tone.md)\n").await;
    write(
        &index(&studio, &project),
        "- [Tone](tone.md)\n- [Dates](dates.md)\n",
    );
    pass(&studio, &project).await;
    write(
        &index(&studio, &project),
        "- [Tone](tone.md)\n- [Dates](dates.md)\n- [Names](names.md)\n",
    );
    pass(&studio, &project).await;
    write(
        &index(&laptop, &project),
        "- [Tone](tone.md)\n- [Units](units.md)\n",
    );

    settle_both(&laptop, &studio, &project).await;

    assert_index_settled(
        &[&laptop, &studio],
        &project,
        &[
            "- [Tone](tone.md)",
            "- [Dates](dates.md)",
            "- [Names](names.md)",
            "- [Units](units.md)",
        ],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_removed_from_an_index_both_machines_sent_alike_stays_removed() {
    let (_server, laptop, studio, project) = two_machines(46).await;
    for machine in [&laptop, &studio] {
        write(
            &index(machine, &project),
            "- [Tone](tone.md)\n- [Units](units.md)\n",
        );
        pass(machine, &project).await;
    }
    write(&index(&studio, &project), "- [Tone](tone.md)\n");
    pass(&studio, &project).await;
    write(
        &index(&studio, &project),
        "- [Tone](tone.md)\n- [Dates](dates.md)\n",
    );
    pass(&studio, &project).await;

    settle_both(&laptop, &studio, &project).await;

    assert_index_settled(
        &[&laptop, &studio],
        &project,
        &["- [Tone](tone.md)", "- [Dates](dates.md)"],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_edits_sent_one_after_the_other_both_stay_beside_one_made_here() {
    let (_server, laptop, studio, project) = two_machines(45).await;
    let file = |machine: &Machine| directory(machine, &project).join("CLAUDE.md");
    agreed(&laptop, &studio, &project, "1\n2\n3\n4\n5\n").await;
    write(&file(&studio), "ONE\n2\n3\n4\n5\n");
    pass(&studio, &project).await;
    write(&file(&studio), "ONE\n2\nTHREE\n4\n5\n");
    pass(&studio, &project).await;
    write(&file(&laptop), "1\n2\n3\n4\nFIVE\n");

    settle_both(&laptop, &studio, &project).await;

    for machine in [&laptop, &studio] {
        assert_eq!(
            text(&file(machine)).as_deref(),
            Some("ONE\n2\nTHREE\n4\nFIVE\n")
        );
        assert_eq!(
            conflicts(&machine.shared, &project).await,
            Vec::<PathBuf>::new()
        );
    }
}

/// The Desk's version reaches the two others before either sent its own, so
/// both merge it and neither knows of the other's merge.
#[tokio::test(flavor = "multi_thread")]
async fn an_index_both_machines_merged_at_once_ends_up_the_same_on_both() {
    let (server, laptop, studio, project) = two_machines(42).await;
    let desk = Machine::start(&server, "Desk").await;
    agreed_index(&laptop, &studio, &project, "- [Tone](tone.md)\n").await;
    desk.take_from(&laptop).await;
    pass(&desk, &project).await;
    for (machine, line) in [
        (&desk, "- [Desk](desk.md)"),
        (&laptop, "- [Laptop](laptop.md)"),
        (&studio, "- [Studio](studio.md)"),
    ] {
        write(
            &index(machine, &project),
            &format!("- [Tone](tone.md)\n{line}\n"),
        );
    }
    pass(&desk, &project).await;
    laptop.take_from(&desk).await;
    studio.take_from(&desk).await;
    pass(&laptop, &project).await;
    pass(&studio, &project).await;

    settle_both(&laptop, &studio, &project).await;

    assert_index_settled(
        &[&laptop, &studio],
        &project,
        &[
            "- [Tone](tone.md)",
            "- [Desk](desk.md)",
            "- [Laptop](laptop.md)",
            "- [Studio](studio.md)",
        ],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_index_that_isnt_text_still_gets_a_conflict_copy() {
    let (_server, laptop, studio, project) = two_machines(43).await;
    agreed_index(&laptop, &studio, &project, "- [Tone](tone.md)\n").await;
    write(&index(&laptop, &project), "- [Tone](tone.md) — brief\n");
    pass(&laptop, &project).await;
    fs::write(index(&studio, &project), [0xff, 0xfe]).unwrap();
    studio.take_from(&laptop).await;

    pass(&studio, &project).await;

    assert_eq!(conflicts(&studio.shared, &project).await.len(), 1);
}
