//! "@" through `concierge-client` when Concierge's data directory is in the
//! home directory under a name that isn't hidden, as `XDG_DATA_HOME` can
//! put it: Home and Full access list the home directory, but never the
//! daemon's own files or another Task's Scratch (ADR 0026).

use std::fs;

use concierge_client::Client;
use concierge_core::{AccessLevel, ApprovalMode};
use concierge_daemon::{Config, Daemon, LoginSource, PowerSource, Triggers};
use concierge_sandbox::Sandbox;
use tokio::sync::broadcast;

#[tokio::test(flavor = "multi_thread")]
async fn at_never_lists_the_daemons_files_or_another_tasks_scratch_in_the_home_directory() {
    let directory = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(directory.path()).unwrap();
    let home = root.join("home");
    let data = home.join("data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(home.join("Documents")).unwrap();
    fs::write(home.join("Documents/notes.md"), "").unwrap();
    let socket = root.join("run").join("daemon.sock");
    let config = Config::new(&socket, &data, &home, None)
        .with_triggers(Triggers {
            login: LoginSource::Fixed("boot-1/1".to_owned()),
            power: PowerSource::Events(broadcast::channel(8).0),
            webhook: false,
            ..Triggers::default()
        })
        // Home access needs a sandbox to exist; "@" never starts it.
        .with_sandbox(Ok(Sandbox::new(
            "/nowhere/bwrap".into(),
            "/nowhere/init".into(),
        )));
    let daemon = Daemon::start(config).unwrap();
    let client = Client::connect(&socket, "concierge-daemon tests")
        .await
        .unwrap();
    let other = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let other_scratch = data.join("scratch").join(other.id.to_string());
    fs::create_dir_all(&other_scratch).unwrap();
    fs::write(other_scratch.join("other-notes.md"), "").unwrap();
    fs::write(data.join("daemon-notes.md"), "").unwrap();

    for level in [AccessLevel::HomeAccess, AccessLevel::FullAccess] {
        let task = client
            .create_task_at(level, ApprovalMode::Ask, None, Vec::new())
            .await
            .unwrap();
        let scratch = data.join("scratch").join(task.id.to_string());
        fs::create_dir_all(&scratch).unwrap();
        fs::write(scratch.join("own-notes.md"), "").unwrap();

        let found = client.find_files(task.id, "notes", 50).await.unwrap();

        let mut paths: Vec<_> = found.into_iter().map(|found| found.path).collect();
        paths.sort();
        let mut expected = vec![
            home.join("Documents/notes.md"),
            scratch.join("own-notes.md"),
        ];
        expected.sort();
        assert_eq!(paths, expected, "{level}");
    }
    daemon.shutdown().await;
}
