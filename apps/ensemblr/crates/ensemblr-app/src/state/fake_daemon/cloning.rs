//! `BigTasty`, a Machine of the Fleet that has no clone of the repository yet,
//! for the tests of making a Workspace there (ADR 0263).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use ensemblr_client::{Client, ProjectInfo};
use ensemblr_core::EnvironmentId;
use gpui::TestAppContext;
use serde_json::json;

use super::{FakeDaemon, done};
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, workspace};
use crate::state::app::AppState;

/// `BigTasty`'s Environment, the third of `AppState::two_environments`' Fleet.
pub(crate) fn big_tasty_env() -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(3))
}

/// The Project `BigTasty`'s daemon registers when it clones the repository.
pub(crate) fn cloned_project() -> ProjectInfo {
    ProjectInfo {
        origin: Some("github.com/o/r".to_owned()),
        ..project(301, "r")
    }
}

/// How `BigTasty`'s daemon answers a clone.
#[derive(Default)]
pub(crate) struct Clones {
    /// How many of its first clones it refuses.
    pub(crate) refused: usize,
    /// Someone else's clone lands while a refused one runs, so the Project
    /// is there afterwards all the same.
    pub(crate) raced: bool,
    /// Every clone waits for a word on this before it answers.
    pub(crate) held: Option<Receiver<()>>,
}

/// `BigTasty`'s daemon: it holds no Project until it is asked to clone the
/// repository, answering as `clones` says, and makes each Workspace under the
/// id asked for.
pub(crate) fn big_tasty(clones: Clones) -> FakeDaemon {
    let registered = AtomicBool::new(false);
    let attempts = AtomicUsize::new(0);
    let held = Mutex::new(clones.held);
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("list_projects") => {
            let projects: Vec<ProjectInfo> = registered
                .load(Ordering::SeqCst)
                .then(cloned_project)
                .into_iter()
                .collect();
            json!({"ok": {"type": "projects", "projects": projects}})
        }
        Some("clone_project") => {
            if let Some(held) = held.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                let _released = held.recv();
            }
            if attempts.fetch_add(1, Ordering::SeqCst) < clones.refused {
                registered.fetch_or(clones.raced, Ordering::SeqCst);
                return json!({"err": {"code": "unsupported"}});
            }
            registered.store(true, Ordering::SeqCst);
            json!({"ok": {"type": "project", "project": cloned_project()}})
        }
        Some("create_workspace") => {
            let mut summary =
                serde_json::to_value(workspace(7, 301, "made")).expect("a Workspace serializes");
            summary["id"] = request["id"].clone();
            json!({"ok": {"type": "workspace", "summary": summary, "notices": []}})
        }
        Some("integrations") if request["integrations"] == "overview" => {
            crate::state::fake_daemon::overview(&[(9, "org-acme")], &[])
        }
        _ => done(),
    })
}

/// A held clone and the word that releases it.
pub(crate) fn held_clone() -> (Sender<()>, Clones) {
    let (release, held) = channel();
    let clones = Clones {
        held: Some(held),
        ..Clones::default()
    };
    (release, clones)
}

/// This Mac and Studio, which hold the repository, and `BigTasty`, connected
/// through `fake` with no Project, running on the runtime returned, which the
/// caller keeps alive.
pub(crate) fn with_big_tasty(
    state: AppState,
    fake: &FakeDaemon,
    cx: &TestAppContext,
) -> (AppState, tokio::runtime::Runtime) {
    FakeDaemon::allow(cx);
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "clone tests"))
        .expect("the fake answers");
    let state = state
        .with_ready_environment(big_tasty_env(), "BigTasty", Everything::default())
        .with_io(&io)
        .with_environment_client(big_tasty_env(), client);
    (state, runtime)
}
