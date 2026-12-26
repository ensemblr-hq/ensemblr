//! The pictures in a Task's answers through `concierge-client` (ADR 0132):
//! a file shows inside the Task's Folders and Scratch only, and *Load
//! images from the web* starts on and stops every fetch once off. No test
//! here reaches the network.
#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::fs;

use concierge_client::{BlockReason, Client, FolderTarget, Media, MediaProblem, MediaSettings};
use concierge_core::{AccessLevel, ApprovalMode};
use concierge_daemon::{Config, Daemon, LoginSource, PowerSource, Triggers};
use tokio::sync::broadcast;

/// A daemon with one Task in `Receipts`, a `Private` folder beside it,
/// and a picture in each and in the Task's Scratch.
struct Setup {
    _directory: tempfile::TempDir,
    daemon: Daemon,
    client: Client,
    task: concierge_core::TaskId,
    folder: std::path::PathBuf,
    elsewhere: std::path::PathBuf,
    scratch: std::path::PathBuf,
}

async fn setup() -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(directory.path()).unwrap();
    let (home, data) = (root.join("home"), root.join("data"));
    let (folder, elsewhere) = (home.join("Receipts"), home.join("Private"));
    for place in [&data, &folder, &elsewhere] {
        fs::create_dir_all(place).unwrap();
    }
    fs::write(folder.join("receipt.png"), b"png").unwrap();
    fs::write(elsewhere.join("secret.png"), b"png").unwrap();
    let socket = root.join("run").join("daemon.sock");
    let config = Config::new(&socket, &data, &home, None).with_triggers(Triggers {
        login: LoginSource::Fixed("boot-1/1".to_owned()),
        power: PowerSource::Events(broadcast::channel(8).0),
        webhook: false,
        ..Triggers::default()
    });
    let daemon = Daemon::start(config).unwrap();
    let client = Client::connect(&socket, "concierge-daemon tests")
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            None,
            vec![folder.clone()],
        )
        .await
        .unwrap();
    let scratch = data.join("scratch").join(task.id.to_string());
    fs::create_dir_all(&scratch).unwrap();
    fs::write(scratch.join("chart.png"), b"png").unwrap();
    Setup {
        _directory: directory,
        daemon,
        client,
        task: task.id,
        folder,
        elsewhere,
        scratch,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_shows_its_own_files_only() {
    let Setup {
        _directory,
        daemon,
        client,
        task,
        folder,
        elsewhere,
        scratch,
    } = setup().await;
    let resolve = |reference: String| client.resolve_media(task, reference, false);

    assert_eq!(
        resolve(folder.join("receipt.png").display().to_string())
            .await
            .unwrap(),
        Media::File {
            path: folder.join("receipt.png")
        }
    );
    assert_eq!(
        resolve(format!("file://{}", scratch.join("chart.png").display()))
            .await
            .unwrap(),
        Media::File {
            path: scratch.join("chart.png")
        }
    );
    assert_eq!(
        resolve(elsewhere.join("secret.png").display().to_string())
            .await
            .unwrap(),
        Media::Blocked {
            name: "secret.png".to_owned(),
            reason: BlockReason::OutsideFolders
        }
    );
    assert_eq!(
        resolve("data:image/png;base64,AAAA".to_owned())
            .await
            .unwrap(),
        Media::Blocked {
            name: "data:image/png;base64,AAAA".to_owned(),
            reason: BlockReason::Failed(MediaProblem::Missing)
        }
    );

    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_shows_where_this_machine_has_it_not_where_it_was_attached() {
    let Setup {
        _directory,
        daemon,
        client,
        task,
        folder,
        elsewhere,
        ..
    } = setup().await;
    client
        .map_folder(
            FolderTarget::Task { id: task },
            folder.clone(),
            Some(elsewhere.clone()),
        )
        .await
        .unwrap();
    let resolve =
        |path: std::path::PathBuf| client.resolve_media(task, path.display().to_string(), false);

    assert_eq!(
        resolve(elsewhere.join("secret.png")).await.unwrap(),
        Media::File {
            path: elsewhere.join("secret.png")
        }
    );
    assert_eq!(
        resolve(folder.join("receipt.png")).await.unwrap(),
        Media::Blocked {
            name: "receipt.png".to_owned(),
            reason: BlockReason::OutsideFolders
        }
    );

    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_web_is_reached_only_over_https_and_only_while_the_setting_is_on() {
    let Setup {
        _directory,
        daemon,
        client,
        task,
        ..
    } = setup().await;
    let resolve = |reference: String| client.resolve_media(task, reference, false);
    assert_eq!(
        client.media_settings().await.unwrap(),
        MediaSettings {
            load_from_web: true
        }
    );
    assert_eq!(
        resolve("http://example.invalid/a.png".to_owned())
            .await
            .unwrap(),
        Media::Blocked {
            name: "example.invalid".to_owned(),
            reason: BlockReason::NotHttps
        }
    );
    let off = MediaSettings {
        load_from_web: false,
    };
    assert_eq!(client.set_media_settings(off).await.unwrap(), off);
    assert_eq!(client.media_settings().await.unwrap(), off);
    assert_eq!(
        resolve("https://example.invalid/a.png".to_owned())
            .await
            .unwrap(),
        Media::Blocked {
            name: "example.invalid".to_owned(),
            reason: BlockReason::WebOff
        }
    );
    assert_eq!(
        client
            .resolve_media(task, "https://example.invalid/".to_owned(), true)
            .await
            .unwrap(),
        Media::Link
    );
    daemon.shutdown().await;
}
