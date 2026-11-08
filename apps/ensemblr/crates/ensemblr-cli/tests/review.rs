//! `ensemblr changes|diff|comment|pr` against a daemon in this process and
//! a fake `gh`: a merge without `--yes` prints the preview, merges nothing
//! and exits 2, and a comment on a path outside the worktree is a usage
//! error that sends nothing.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_client::{Client, NewWorkspace, SourceRequest};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tokio::process::Command;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(30);

const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// A `gh` that knows the repository, one pull request with a pending check,
/// and logs every call.
const FAKE_GH: &str = r#"#!/bin/sh
state="$(cd "$(dirname "$0")" && pwd)"
printf '%s\n' "$*" >> "$state/log"
case "$1 $2" in
"api user") echo octocat ;;
"repo view") echo '{"nameWithOwner":"octocat/demo","url":"https://github.com/octocat/demo","squashMergeAllowed":true}' ;;
"pr view") cat "$state/pr.json" ;;
"pr checks") echo '[{"name":"test","bucket":"pending","state":"IN_PROGRESS"}]'; exit 8 ;;
"api graphql") echo '{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[]}}}}}' ;;
*) echo "fake gh: $*" >&2; exit 2 ;;
esac
"#;

fn git(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new("git");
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

async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.as_encoded_bytes().starts_with(b"ENSEMBLR_"))
        .for_each(|name| {
            command.env_remove(name);
        });
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

#[tokio::test]
async fn a_merge_without_yes_prints_the_preview_and_exits_2() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let (origin, seed, root, bin) = (
        top.join("origin.git"),
        top.join("seed"),
        top.join("demo"),
        top.join("bin"),
    );
    fs::create_dir_all(&origin).unwrap();
    fs::create_dir_all(&bin).unwrap();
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
    git(&seed, &["commit", "--quiet", "--message", "first"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    git(
        top,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            root.to_str().unwrap(),
        ],
    );
    git(&root, &["checkout", "--quiet", "-b", "work"]);
    let gh = bin.join("gh");
    fs::write(&gh, FAKE_GH).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let config = Config {
        gh,
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs")))
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cli review test")
        .await
        .unwrap();
    let project = client.add_project(&root).await.unwrap();
    let summary = client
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
        .summary;
    fs::write(
        bin.join("pr.json"),
        format!(
            r#"{{"number":7,"url":"https://github.com/octocat/demo/pull/7","state":"OPEN","isDraft":false,"title":"Fix the login","headRefName":"{}","headRefOid":"5f1c0a3e9b2d4c6a8e0f1b3d5c7e9a1b3d5f7091","baseRefName":"main","mergeable":"MERGEABLE","mergeStateStatus":"UNSTABLE"}}"#,
            summary.branch
        ),
    )
    .unwrap();
    let name = summary.name.as_str();

    let output = ensemblr(daemon.socket(), &["pr", "merge", name]).await;

    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("#7 Fix the login\n"), "{stdout}");
    assert!(
        stdout.contains("blocked: ChecksPending { count: 1 }"),
        "{stdout}"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));
    let log = fs::read_to_string(bin.join("log")).unwrap();
    assert!(!log.contains("pr merge"), "{log}");

    let outside = ensemblr(
        daemon.socket(),
        &["comment", "add", name, "../elsewhere.rs:3", "x"],
    )
    .await;
    assert_eq!(outside.status.code(), Some(2));
    drop(client);
    daemon.shutdown().await;
}
