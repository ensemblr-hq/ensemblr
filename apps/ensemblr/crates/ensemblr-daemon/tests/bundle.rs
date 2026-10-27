//! Phase 16, B: a Project another Machine opened, through the daemon's
//! front door (`Request::Sync`): mapped to this Machine's clone of its
//! remote, refused for a clone of another, unknown when the log hasn't it.
//! The other Machine's events reach this one's log as the engine's ingest
//! puts them, through a connection of the test's own. Bundle parts'
//! round trips are the hand-over's unit tests (`src/handover/tests/`),
//! which reach its parts; everything here is in temporary directories.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use ensemblr_core::ProjectId;
use ensemblr_core::events;
use ensemblr_core::paths::Places;
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_log::{Continuity, Subjects, Table};
use ensemblr_protocol::{Failure, Request, Response, SyncFailure, SyncRequest, SyncResponse};

const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// What each clone's `origin` says it is.
const REMOTE_URL: &str = "https://github.com/octocat/demo.git";

/// `git <args>` in `dir`, without Ensemblr's variables.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let status = command
        .current_dir(dir)
        .args(args)
        .envs(GIT_ENV)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

/// A clone of `origin` at `path` whose `origin` names `url`, fetching from
/// the bare repository all the same.
fn clone_of(origin: &Path, path: &Path, url: &str) {
    git(
        path.parent().unwrap(),
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            path.to_str().unwrap(),
        ],
    );
    git(path, &["remote", "set-url", "origin", url]);
    let local = format!("url.{}.insteadOf", origin.display());
    git(path, &["config", &local, url]);
}

fn config(dir: &Path) -> Config {
    Config {
        gh: dir.join("no-gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(dir))
    }
}

/// Every event of `from`'s log into `to`'s that `to` lacks.
fn round(from: &Path, to: &Path) {
    let table = Table::new(Subjects::Tagged {
        known: &events::KINDS,
    });
    let source = rusqlite::Connection::open(Places::under(from).database()).unwrap();
    let mut recorded = Vec::new();
    for kind in events::KINDS {
        recorded.extend(table.kind_events(&source, kind, None, 100_000).unwrap());
    }
    let mut target = rusqlite::Connection::open(Places::under(to).database()).unwrap();
    target.busy_timeout(Duration::from_secs(5)).unwrap();
    let transaction = target.transaction().unwrap();
    let mut last = ensemblr_log::latest(&transaction).unwrap();
    for event in &recorded {
        table
            .insert_foreign(
                &transaction,
                &mut last,
                event.at.wall_millis(),
                event,
                Continuity::Gaps,
            )
            .unwrap();
    }
    transaction.commit().unwrap();
}

#[tokio::test]
async fn a_project_another_machine_opened_is_mapped_to_this_machines_clone_of_its_remote() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let (origin, seed) = (top.join("origin.git"), top.join("seed"));
    fs::create_dir_all(&origin).unwrap();
    git(
        &origin,
        &["init", "--quiet", "--bare", "--initial-branch", "main"],
    );
    git(
        top,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            seed.to_str().unwrap(),
        ],
    );
    git(&seed, &["checkout", "--quiet", "-b", "main"]);
    fs::write(seed.join("README.md"), "demo\n").unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "first"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    for (clone, url) in [
        ("one", REMOTE_URL),
        ("two", REMOTE_URL),
        ("other", "https://github.com/someone/else.git"),
    ] {
        clone_of(&origin, &top.join(clone), url);
    }
    let one = InProcess::open(config(&top.join("dirs-one"))).unwrap();
    let Ok(Response::Project { project }) = one
        .request(Request::AddProject {
            path: top.join("one"),
        })
        .await
    else {
        panic!("no Project");
    };
    one.close();
    let two = InProcess::open(config(&top.join("dirs-two"))).unwrap();
    round(&top.join("dirs-one"), &top.join("dirs-two"));
    let map = |path: &Path, id: ProjectId| {
        Request::Sync(SyncRequest::MapProject {
            project: id,
            path: path.to_owned(),
        })
    };

    let unknown = two
        .request(Request::Sync(SyncRequest::CloneProjectHere {
            project: ProjectId::from_uuid(uuid::Uuid::now_v7()),
        }))
        .await;
    let other = two.request(map(&top.join("other"), project.id)).await;
    let mapped = two.request(map(&top.join("two"), project.id)).await;
    let listed = two.request(Request::ListProjects).await;

    assert!(
        matches!(unknown, Err(Failure::Sync(SyncFailure::Unknown { .. }))),
        "{unknown:?}"
    );
    assert!(
        matches!(other, Err(Failure::InvalidRequest { .. })),
        "{other:?}"
    );
    assert!(
        matches!(mapped, Ok(Response::Sync(SyncResponse::ProjectHere { project: here })) if here == project.id),
        "{mapped:?}"
    );
    let Ok(Response::Projects { projects }) = listed else {
        panic!("{listed:?}");
    };
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].id, project.id);
    assert_eq!(projects[0].remote.as_deref(), Some("octocat/demo"));
    assert_eq!(projects[0].path, fs::canonicalize(top.join("two")).unwrap());
    two.close();
}
