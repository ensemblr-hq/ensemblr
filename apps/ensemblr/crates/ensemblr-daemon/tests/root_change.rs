//! Changing the root directory (phase 15 §1.7, plan §5 A12): the verdict
//! refuses a folder with someone else's things in it and makes nothing
//! there; a change makes the managed folders, sends new Workspaces there,
//! lists the clones it finds without adopting them, keeps across a
//! restart, and moves and deletes nothing that was already somewhere.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_core::root::{ManagedDir, RootProblem, RootSource, RootVerdict};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{
    SettingsFailure, SettingsNotice, SettingsRequest, SettingsResponse,
};
use ensemblr_protocol::{Failure, Notice, Request, Response, SourceRequest, WorkState};
use support::{Fixture, add_project, create, git, list, new_workspace};

async fn settings(
    daemon: &InProcess,
    request: SettingsRequest,
) -> Result<SettingsResponse, Failure> {
    match daemon.request(Request::Settings(request)).await? {
        Response::Settings(response) => Ok(response),
        other => panic!("not a settings answer: {other:?}"),
    }
}

/// The worktree folders under `root`'s `workspaces/demo/`.
fn worktrees(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root.join("workspaces/demo"))
        .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_folder_with_other_things_in_it_is_refused_and_left_alone() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let crowded = fixture.temp.path().join("Documents");
    fs::create_dir_all(&crowded).unwrap();
    fs::write(crowded.join("taxes.pdf"), "paper").unwrap();

    let verdict = settings(
        &daemon,
        SettingsRequest::CheckRoot {
            path: crowded.clone(),
        },
    )
    .await;
    let refused = settings(
        &daemon,
        SettingsRequest::SetRoot {
            path: crowded.clone(),
        },
    )
    .await;
    let relative = settings(
        &daemon,
        SettingsRequest::CheckRoot {
            path: PathBuf::from("Work/root"),
        },
    )
    .await;

    let unmanaged = RootProblem::UnmanagedContent { entries: 1 };
    assert_eq!(
        verdict,
        Ok(SettingsResponse::RootVerdict {
            verdict: RootVerdict::Refused { problem: unmanaged }
        })
    );
    assert_eq!(
        refused,
        Err(Failure::Settings(SettingsFailure::RootRefused {
            problem: unmanaged
        }))
    );
    assert_eq!(
        relative,
        Ok(SettingsResponse::RootVerdict {
            verdict: RootVerdict::Refused {
                problem: RootProblem::Relative
            }
        })
    );
    let left: Vec<_> = fs::read_dir(&crowded)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["taxes.pdf"]);
    daemon.close();
}

#[tokio::test]
async fn changing_root_moves_nothing_and_deletes_nothing() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let (before, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let old_root = fixture.places.root.clone();
    let old_worktrees = worktrees(&old_root);
    let new_root = fixture.temp.path().join("Work/root");
    // A clone someone left in the new root's repos/: listed, not adopted.
    let stray = new_root.join("repos/stray");
    fs::create_dir_all(&stray).unwrap();
    git(&stray, &["init", "--quiet"]);

    let changed = settings(
        &daemon,
        SettingsRequest::SetRoot {
            path: new_root.clone(),
        },
    )
    .await
    .unwrap();
    let (after, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();

    let SettingsResponse::RootChanged {
        root,
        places,
        notices,
    } = changed
    else {
        panic!("{changed:?}");
    };
    assert_eq!(
        (root.path.clone(), root.source),
        (new_root.clone(), RootSource::Stored)
    );
    assert_eq!(places.root, new_root);
    assert_eq!(
        notices,
        [Notice::Settings(SettingsNotice::UnregisteredClonesFound {
            count: 1
        })]
    );
    for dir in ManagedDir::ALL {
        assert!(new_root.join(dir.name()).is_dir(), "{dir:?}");
    }
    assert_eq!(worktrees(&old_root), old_worktrees, "nothing moved or went");
    assert_eq!(
        worktrees(&new_root).len(),
        1,
        "the new Workspace is under the new root"
    );
    let states: Vec<(String, WorkState)> = list(&daemon, false)
        .await
        .into_iter()
        .map(|summary| (summary.branch.as_str().to_owned(), summary.state))
        .collect();
    assert!(states.contains(&(before.branch.as_str().to_owned(), WorkState::Ready)));
    assert!(states.contains(&(after.branch.as_str().to_owned(), WorkState::Ready)));
    assert!(stray.join(".git").is_dir());
    daemon.close();

    // The root the user chose holds at the next start.
    let daemon = fixture.open();
    let (third, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    assert_ne!(third.id, after.id);
    assert_eq!(worktrees(&new_root).len(), 2);
    daemon.close();
}
