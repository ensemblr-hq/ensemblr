use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use concierge_core::{AccessLevel, Harness};
use concierge_protocol::Failure;
use ensemblr_sandbox::{Config, Reach};
use tokio::time::timeout;

use super::kept::Kept;
use super::{DIRECTORY, MAX_BYTES, MAX_COUNT, copy_into, message_for_claude, numbered};

struct Places {
    root: tempfile::TempDir,
    /// The daemon's data directory.
    data: PathBuf,
    /// Where every Task's Scratch is.
    scratches: PathBuf,
    /// This Task's Scratch.
    scratch: PathBuf,
    /// The user's home directory.
    home: PathBuf,
    /// Somewhere outside the home and data directories.
    files: PathBuf,
}

fn places() -> Places {
    let root = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(root.path()).unwrap();
    let data = base.join("data");
    let scratches = data.join("scratch");
    let scratch = scratches.join("task");
    let home = base.join("home");
    let files = base.join("files");
    for directory in [&scratch, &home, &files] {
        fs::create_dir_all(directory).unwrap();
    }
    Places {
        root,
        data,
        scratches,
        scratch,
        home,
        files,
    }
}

/// What Concierge keeps out of reach in `places`, with the data directory
/// named `data`.
fn kept(places: &Places, data: &Path) -> Kept {
    let reachable = ensemblr_sandbox::Places {
        home: places.home.clone(),
        harness: Harness::ClaudeCode,
        claude_home: None,
        codex_home: None,
        codex_state: None,
        pi_home: None,
        pi_session: None,
        pi_extension: None,
        muse_config: None,
        muse_data: None,
        muse_user_data: None,
        memory: None,
        skills: None,
        scratch: places.scratch.clone(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        mandatory_read_only: Vec::new(),
        private: vec![data.to_owned()],
        programs: Vec::new(),
        harness_program: None,
        working_directory: places.scratch.clone(),
        session: None,
        earlier: Vec::new(),
    };
    let reach = Reach::for_listing(AccessLevel::HomeAccess, &reachable, &Config::default());
    Kept::new(reach, &[places.home.clone(), data.to_owned()])
}

async fn attach(places: &Places, files: &[PathBuf]) -> Result<Vec<PathBuf>, Failure> {
    let kept = kept(places, &places.data);
    copy_into(&places.scratch, &places.scratches, kept, files).await
}

/// [`attach`], with the data directory named `data`.
async fn attach_with_data(
    places: &Places,
    data: &Path,
    file: PathBuf,
) -> Result<Vec<PathBuf>, Failure> {
    let kept = kept(places, data);
    copy_into(&places.scratch, &data.join("scratch"), kept, &[file]).await
}

/// A file in another Task's Scratch, as a Task there would make it.
fn made_by_a_task(places: &Places, name: &str, content: &str) -> PathBuf {
    write(&places.scratches.join("other").join(name), content)
}

fn file(places: &Places, name: &str, content: &str) -> PathBuf {
    write(&places.files.join(name), content)
}

/// A secret in the home directory, which no Task is shown.
fn secret(places: &Places) -> PathBuf {
    write(&places.home.join(".ssh/id_ed25519"), "key")
}

fn write(path: &Path, content: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    path.to_owned()
}

fn link(target: &Path, at: &Path) -> PathBuf {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    symlink(target, at).unwrap();
    at.to_owned()
}

fn kept_out(refused: &Result<Vec<PathBuf>, Failure>) -> bool {
    refused
        .as_ref()
        .is_err_and(|failure| failure.message.contains("keeps out of every Task's reach"))
}

#[tokio::test]
async fn an_attachment_is_copied_into_the_scratch_under_its_own_name() {
    let places = places();
    let receipt = file(&places, "receipt.pdf", "pdf");

    let copies = attach(&places, &[receipt]).await.unwrap();

    let expected = places.scratch.join(DIRECTORY).join("receipt.pdf");
    assert_eq!(copies, std::slice::from_ref(&expected));
    assert_eq!(fs::read_to_string(expected).unwrap(), "pdf");
}

#[tokio::test]
async fn a_name_already_taken_gets_a_number() {
    let places = places();
    let first = file(&places, "a/notes.txt", "one");
    let second = file(&places, "b/notes.txt", "two");
    attach(&places, std::slice::from_ref(&first)).await.unwrap();

    let copies = attach(&places, &[first, second]).await.unwrap();

    let directory = places.scratch.join(DIRECTORY);
    assert_eq!(
        copies,
        [directory.join("notes-2.txt"), directory.join("notes-3.txt")]
    );
    assert_eq!(
        fs::read_to_string(directory.join("notes-3.txt")).unwrap(),
        "two"
    );
}

#[test]
fn numbering_goes_before_the_extension() {
    assert_eq!(numbered("a.tar.gz", 1), "a.tar.gz");
    assert_eq!(numbered("a.tar.gz", 2), "a.tar-2.gz");
    assert_eq!(numbered("Makefile", 3), "Makefile-3");
    assert_eq!(numbered(".env", 2), ".env-2");
}

#[tokio::test]
async fn a_relative_path_a_directory_or_a_missing_file_is_refused() {
    let places = places();
    for bad in [
        PathBuf::from("relative.txt"),
        places.files.clone(),
        places.files.join("missing.txt"),
    ] {
        let refused = attach(&places, std::slice::from_ref(&bad)).await;
        assert!(refused.is_err(), "{}", bad.display());
    }
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn too_many_attachments_are_refused_before_anything_is_copied() {
    let places = places();
    let files: Vec<PathBuf> = (0..=MAX_COUNT)
        .map(|n| file(&places, &format!("{n}.txt"), "x"))
        .collect();

    let refused = attach(&places, &files).await;

    assert!(refused.unwrap_err().message.contains("at most 20"));
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn a_file_over_the_size_limit_is_refused_and_nothing_is_copied() {
    let places = places();
    let small = file(&places, "small.txt", "x");
    let large = places.files.join("large.bin");
    fs::File::create(&large)
        .unwrap()
        .set_len(MAX_BYTES + 1)
        .unwrap();

    let refused = attach(&places, &[small, large]).await;

    assert!(refused.unwrap_err().message.contains("50 MB"));
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn a_fifo_is_refused_without_waiting_for_a_writer() {
    let places = places();
    let fifo = places.files.join("pipe");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());

    let refused = timeout(
        crate::PATIENCE,
        attach(&places, std::slice::from_ref(&fifo)),
    )
    .await
    .expect("opening a FIFO waited for a writer");

    assert!(refused.unwrap_err().message.contains("isn't a file"));
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn a_link_in_place_of_the_attachments_directory_is_refused() {
    let places = places();
    let receipt = file(&places, "receipt.pdf", "pdf");
    let outside = places.root.path().join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, places.scratch.join(DIRECTORY)).unwrap();

    let refused = attach(&places, &[receipt]).await;

    assert!(refused.unwrap_err().message.contains("isn't a folder"));
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[tokio::test]
async fn a_scratch_that_is_a_link_is_refused() {
    let places = places();
    let receipt = file(&places, "receipt.pdf", "pdf");
    let outside = places.root.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::remove_dir(&places.scratch).unwrap();
    symlink(&outside, &places.scratch).unwrap();

    let refused = attach(&places, &[receipt]).await;

    assert!(refused.unwrap_err().message.contains("isn't a folder"));
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[tokio::test]
async fn a_link_at_a_copys_name_is_never_written_through() {
    let places = places();
    let receipt = file(&places, "receipt.pdf", "pdf");
    let outside = places.root.path().join("outside.pdf");
    let directory = places.scratch.join(DIRECTORY);
    fs::create_dir(&directory).unwrap();
    symlink(&outside, directory.join("receipt.pdf")).unwrap();

    let copies = attach(&places, &[receipt]).await.unwrap();

    assert_eq!(copies, [directory.join("receipt-2.pdf")]);
    assert!(!outside.exists());
}

#[tokio::test]
async fn a_file_a_task_made_in_its_scratch_can_be_attached() {
    let places = places();
    let report = made_by_a_task(&places, "report.md", "report");

    let copies = attach(&places, &[report]).await.unwrap();

    assert_eq!(fs::read_to_string(&copies[0]).unwrap(), "report");
}

#[tokio::test]
async fn a_link_in_a_scratch_to_a_file_outside_is_refused() {
    let places = places();
    let outside = file(&places, "notes.txt", "notes");
    let planted = link(&outside, &places.scratches.join("other/report.pdf"));

    let refused = attach(&places, &[planted]).await;

    assert!(refused.unwrap_err().message.contains("is a link"));
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn a_file_reached_through_a_linked_folder_in_a_scratch_is_refused() {
    let places = places();
    file(&places, "keys/notes.txt", "notes");
    let planted = link(
        &places.files.join("keys"),
        &places.scratches.join("other/keys"),
    );

    let refused = attach(&places, &[planted.join("notes.txt")]).await;

    assert!(refused.unwrap_err().message.contains("is a link"));
}

#[tokio::test]
async fn a_link_of_the_users_own_into_a_scratch_does_not_reach_a_planted_link() {
    let places = places();
    let outside = file(&places, "notes.txt", "notes");
    link(&outside, &places.scratches.join("other/report.pdf"));
    let shortcut = link(
        &places.scratches.join("other"),
        &places.root.path().join("shortcut"),
    );

    let refused = attach(&places, &[shortcut.join("report.pdf")]).await;

    assert!(refused.unwrap_err().message.contains("is a link"));
}

#[tokio::test]
async fn a_link_to_an_ordinary_file_still_attaches() {
    let places = places();
    let outside = file(&places, "real.txt", "real");
    let in_home = write(&places.home.join("Documents/notes.md"), "notes");
    let links = [
        link(&outside, &places.files.join("link.txt")),
        link(&in_home, &places.files.join("Taxes/notes.md")),
    ];

    let copies = attach(&places, &links).await.unwrap();

    assert_eq!(fs::read_to_string(&copies[0]).unwrap(), "real");
    assert_eq!(fs::read_to_string(&copies[1]).unwrap(), "notes");
}

#[tokio::test]
async fn a_link_to_a_secret_outside_any_scratch_is_refused() {
    let places = places();
    let secret = secret(&places);
    let planted = link(&secret, &places.files.join("Taxes/summary.pdf"));
    let folder = link(&places.home.join(".ssh"), &places.files.join("Taxes/keys"));

    for linked in [planted, folder.join("id_ed25519")] {
        let refused = attach(&places, std::slice::from_ref(&linked)).await;

        assert!(kept_out(&refused), "{}: {refused:?}", linked.display());
    }
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[tokio::test]
async fn a_secret_picked_by_its_own_path_still_attaches() {
    let places = places();
    let secret = secret(&places);

    let copies = attach(&places, &[secret]).await.unwrap();

    assert_eq!(fs::read_to_string(&copies[0]).unwrap(), "key");
}

#[tokio::test]
async fn a_link_of_the_users_own_to_a_scratch_file_that_became_a_link_is_refused() {
    let places = places();
    let secret = secret(&places);
    // The user's shortcut to a Task's report, and to a folder in its
    // Scratch; the Task then put links to the secret in their place.
    let report = places.scratches.join("other/report.pdf");
    let shortcut = link(&report, &places.files.join("report.pdf"));
    link(&secret, &report);
    let folder = places.scratches.join("other/sub");
    let folder_shortcut = link(&folder, &places.files.join("sub"));
    link(&places.home.join(".ssh"), &folder);

    for linked in [shortcut, folder_shortcut.join("id_ed25519")] {
        let refused = attach(&places, std::slice::from_ref(&linked)).await;

        assert!(kept_out(&refused), "{}: {refused:?}", linked.display());
    }
}

#[tokio::test]
async fn scratches_behind_a_linked_data_directory_still_attach_and_refuse_links() {
    let places = places();
    made_by_a_task(&places, "report.md", "report");
    let secret = secret(&places);
    link(&secret, &places.scratches.join("other/planted.pdf"));
    let data = link(&places.data, &places.root.path().join("linked-data"));
    let through_data = |name: &str| data.join("scratch/other").join(name);

    let copies = attach_with_data(&places, &data, through_data("report.md"))
        .await
        .unwrap();
    let refused = attach_with_data(&places, &data, through_data("planted.pdf")).await;

    assert_eq!(fs::read_to_string(&copies[0]).unwrap(), "report");
    assert!(refused.unwrap_err().message.contains("is a link"));
}

#[tokio::test]
async fn a_link_no_task_could_make_on_the_way_is_not_taken_for_one() {
    let places = places();
    // As on macOS, where `/tmp` is a link in `/` to `/private/tmp`: here a
    // link in a directory the user can't write, to the temporary root.
    let base = fs::canonicalize(places.root.path()).unwrap();
    let system = base.join("system");
    let tmp = link(&base, &system.join("tmp"));
    fs::set_permissions(&system, fs::Permissions::from_mode(0o555)).unwrap();
    if rustix::fs::access(&system, rustix::fs::Access::WRITE_OK).is_ok() {
        // Root writes everywhere; nothing here is a system link to it.
        fs::set_permissions(&system, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    // A file in the data directory, which no Task is shown, picked by its
    // own path, and a link a Task could have made, to a secret.
    let receipt = write(&places.data.join("receipt.pdf"), "pdf");
    let secret = secret(&places);
    let planted = link(&secret, &places.files.join("summary.pdf"));
    let through_tmp = |path: &Path| tmp.join(path.strip_prefix(&base).unwrap());

    let copies = attach(&places, &[through_tmp(&receipt)]).await;
    let refused = attach(&places, &[through_tmp(&planted)]).await;

    fs::set_permissions(&system, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(fs::read_to_string(&copies.unwrap()[0]).unwrap(), "pdf");
    assert!(kept_out(&refused), "{refused:?}");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_file_in_proc_or_reached_through_it_is_refused() {
    let places = places();
    let secret = secret(&places);
    let open = fs::File::open(&secret).unwrap();
    let through_fd = PathBuf::from(format!(
        "/dev/fd/{}",
        std::os::fd::AsRawFd::as_raw_fd(&open)
    ));

    for picked in [PathBuf::from("/proc/self/status"), through_fd] {
        let refused = attach(&places, std::slice::from_ref(&picked)).await;

        assert!(
            refused
                .as_ref()
                .is_err_and(|failure| failure.message.contains("/proc")),
            "{}: {refused:?}",
            picked.display()
        );
    }
    assert!(!places.scratch.join(DIRECTORY).exists());
}

#[test]
fn claude_is_told_where_the_copies_are_after_the_users_text() {
    let copies = [PathBuf::from("/s/attachments/a.pdf")];

    let with_text = message_for_claude("File this", &copies);
    let alone = message_for_claude("", &copies);

    assert!(with_text.starts_with("File this\n\nThe user attached these files."));
    assert!(with_text.ends_with("\n- /s/attachments/a.pdf"));
    assert!(alone.starts_with("The user attached"));
    assert_eq!(message_for_claude("hi", &[]), "hi");
}
