//! Two Environments (phase 19, part B2a): two daemons, each with its own
//! places, Project and Workspace, and one client reaching the second through
//! a route that is no socket of its own: bytes copied through an in-memory
//! pipe, as an SSH stream would carry them. What crosses is what ADR 0193
//! says does: the Environment's id, the Project's `origin`, a Session's
//! turn, a picture's bytes in place of its path, and an uploaded file.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_client::{
    AttachmentSource, BlobFailure, BlobPlace, Client, ClientError, Dial, DialError, Dialing,
    Failure, FileRef, Reader, Writer,
};
use ensemblr_core::WorkspaceId;
use support::sessions::{Follow, World, fake};
use tokio::net::UnixStream;

/// A way to a daemon's socket that never hands the client the socket: the
/// bytes go through a `tokio::io::duplex` pair, like a forwarded port.
struct Forwarded {
    socket: PathBuf,
}

impl Dial for Forwarded {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            let stream =
                UnixStream::connect(&self.socket)
                    .await
                    .map_err(|source| DialError::Socket {
                        socket: self.socket.clone(),
                        source,
                    })?;
            let (mut socket_in, mut socket_out) = stream.into_split();
            let (near, far) = tokio::io::duplex(64 * 1024);
            let (mut far_in, mut far_out) = tokio::io::split(far);
            tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut far_in, &mut socket_out).await;
            });
            tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut socket_in, &mut far_out).await;
            });
            let (reader, writer) = tokio::io::split(near);
            Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
        })
    }

    fn describe(&self) -> String {
        format!("forwarded {}", self.socket.display())
    }
}

/// The one Workspace worktree of the fixture's Project.
fn worktree(world: &World) -> PathBuf {
    std::fs::read_dir(world.fixture.places.workspaces().join("demo"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.join(".git").exists())
        .expect("the Workspace's worktree")
}

/// Points the Project's `origin` at one address both Environments share, as
/// two clones of one GitHub repository do.
fn share_origin(world: &World) {
    support::git(
        &world.fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:Octocat/Demo.git",
        ],
    );
}

fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend((0..=255_u8).cycle().take(3_000));
    bytes
}

fn refused_blob(error: &ClientError) -> Option<BlobFailure> {
    match error {
        ClientError::Daemon(Failure::Blob(failure)) => Some(*failure),
        _ => None,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one scenario, read top to bottom, as the plan lays it out"
)]
#[tokio::test]
async fn two_environments_answer_for_themselves_and_bytes_cross_a_forwarded_route() {
    let first = World::new(fake(50.0), None).await;
    let second = World::new(fake(50.0), None).await;
    share_origin(&first);
    share_origin(&second);
    let forwarded = Client::dial(
        Arc::new(Forwarded {
            socket: second.daemon.as_ref().unwrap().socket().to_owned(),
        }),
        "two environments test",
    )
    .await
    .unwrap();

    // Each is an Environment of its own, and says what it is.
    let (one, two) = (
        first.client.status().await.unwrap(),
        forwarded.status().await.unwrap(),
    );
    assert_ne!(one.environment, two.environment);
    assert!(!two.home.as_os_str().is_empty());
    assert_ne!(two.machine, "");
    // The id is kept: another connection to the first reads the same one.
    assert_eq!(
        first.client.status().await.unwrap().environment,
        one.environment
    );

    // Each lists its own Project; both carry the same `origin`.
    let (mine, theirs) = (
        first.client.list_projects().await.unwrap(),
        forwarded.list_projects().await.unwrap(),
    );
    assert_eq!((mine.len(), theirs.len()), (1, 1));
    assert_ne!(mine[0].id, theirs[0].id);
    assert_eq!(mine[0].origin.as_deref(), Some("github.com/octocat/demo"));
    assert_eq!(mine[0].origin, theirs[0].origin);
    assert_eq!(
        theirs[0].origin_url.as_deref(),
        Some("git@github.com:Octocat/Demo.git")
    );

    // A turn on the second Environment, through the forwarded route.
    let started = forwarded
        .start_session(second.workspace, "fake/e2e".to_owned(), "go")
        .await
        .unwrap();
    let subscription = forwarded.subscribe_session(started.id).await.unwrap();
    let view = subscription.view().clone();
    Follow { subscription, view }.until_idle().await;

    // A picture's bytes, in chunks that join to the file, and refusals that
    // leave nothing readable outside it.
    let picture = png();
    std::fs::write(worktree(&second).join("picture.png"), &picture).unwrap();
    let place = |file: &str| BlobPlace::WorkspaceFile {
        workspace: second.workspace,
        file: FileRef::Workspace {
            path: ensemblr_core::RepoPath::parse(file).unwrap(),
        },
    };
    let (stat, bytes) = forwarded.read_blob_all(place("picture.png")).await.unwrap();
    assert_eq!(bytes, picture);
    assert_eq!(stat.size, u64::try_from(picture.len()).unwrap());
    assert_eq!(stat.media_type.as_deref(), Some("image/png"));
    let missing = forwarded.stat_blob(place("none.png")).await.unwrap_err();
    assert_eq!(refused_blob(&missing), Some(BlobFailure::NotFound));

    // A file the app uploads, attached from the upload: the store holds the
    // same bytes, and the upload is gone.
    let note = b"remember the milk\n".to_vec();
    let upload = forwarded
        .upload(second.workspace, "note.txt", &note)
        .await
        .unwrap();
    let attachment = forwarded
        .store_attachment(
            second.workspace,
            AttachmentSource::Uploaded {
                upload,
                name: "note.txt".to_owned(),
            },
        )
        .await
        .unwrap();
    assert_eq!(attachment.name, "note.txt");
    assert_eq!(
        std::fs::read(worktree(&second).join(&attachment.path)).unwrap(),
        note
    );
    let again = forwarded
        .store_attachment(
            second.workspace,
            AttachmentSource::Uploaded {
                upload,
                name: "note.txt".to_owned(),
            },
        )
        .await;
    assert!(again.is_err(), "an upload attaches once");
    let leftovers = std::fs::read_dir(second.fixture.places.data_dir.join("uploads"))
        .map_or(0, Iterator::count);
    assert_eq!(leftovers, 0);

    // The first Environment has none of the second's.
    let (theirs_here, mine_here): (Vec<WorkspaceId>, Vec<WorkspaceId>) = (
        first
            .client
            .list_workspaces(None, false)
            .await
            .unwrap()
            .iter()
            .map(|summary| summary.id)
            .collect(),
        forwarded
            .list_workspaces(None, false)
            .await
            .unwrap()
            .iter()
            .map(|summary| summary.id)
            .collect(),
    );
    assert!(!theirs_here.contains(&second.workspace));
    assert!(mine_here.contains(&second.workspace));
    assert!(Path::new(&worktree(&first)).exists());

    drop(forwarded);
    first.shutdown().await;
    second.shutdown().await;
}
