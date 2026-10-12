//! "@" in the composer: the files a Task reaches whose path matches what
//! the user typed (ADR 0026).
//!
//! Where to look comes from `concierge-sandbox`'s [`Reach`], the one
//! description of what a level reaches: the places it reaches whole, and
//! which paths in them it shows, given the places the Task's sandbox gets
//! (`task::launch`). At Full access, which has no sandbox, the list shows
//! what Home access would, so secrets never appear in it.

mod search;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_core::{AccessLevel, TaskId};
use concierge_protocol::{Failure, FailureKind, FileMatch, Place};
use concierge_sandbox::{Config, Places, Reach, RootKind};

use crate::registry::{Registry, internal, unknown_task};
use crate::task::launch;
use crate::task::outputs::Roots;
use search::{Budget, Root, Search};

/// The most matches one request gets.
const MAX_MATCHES: u32 = 50;

/// How much one search may look at before it answers with what it found.
const BUDGET: Budget = Budget {
    entries: 20_000,
    time: Duration::from_millis(300),
};

/// The files `task` reaches that match `query`, at most `limit` of them
/// (capped at [`MAX_MATCHES`]), best first.
pub(crate) async fn find(
    registry: &Registry,
    task: TaskId,
    query: &str,
    limit: u32,
) -> Result<Vec<FileMatch>, Failure> {
    let shared = &registry.shared;
    let (summary, project, outputs) = shared
        .store
        .read(move |reader| {
            let Some(summary) = reader.task(task)? else {
                return Ok(None);
            };
            let project = match summary.task.project() {
                Some(project) => reader.project(project)?,
                None => None,
            };
            Ok(Some((summary, project, reader.outputs(task)?)))
        })
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| unknown_task(task))?;
    let task = summary.task;
    let places = launch::reachable_places(shared, &task, project.as_ref())
        .map_err(|message| Failure::new(FailureKind::InvalidRequest, message))?;
    let config = match &shared.sandboxing.settings {
        Some(path) => Config::load(path, &places.home)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read the sandbox settings; searching with the defaults");
                Config::default()
            }),
        None => Config::default(),
    };
    let level = task.access().level();
    // Work files aren't Outputs, and the walk skips the hidden folders
    // they are in (ADR 0057).
    let roots = Roots::of(&shared.layout, &task, project.as_ref());
    let outputs: Vec<PathBuf> = outputs
        .iter()
        .map(|output| output.path().to_owned())
        .filter(|path| !roots.is_work_file(path))
        .collect();
    let query = query.to_owned();
    let limit = usize::try_from(limit.min(MAX_MATCHES)).unwrap_or(0);
    tokio::task::spawn_blocking(move || search_in(level, &places, &config, &outputs, &query, limit))
        .await
        .map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("The search for files stopped: {error}"),
            )
        })
}

/// Searches what a Task at `level` with `places` reaches. Blocks.
fn search_in(
    level: AccessLevel,
    places: &Places,
    config: &Config,
    outputs: &[PathBuf],
    query: &str,
    limit: usize,
) -> Vec<FileMatch> {
    let reach = Reach::for_listing(level, places, config);
    let shows = |path: &Path| reach.shows(path);
    let search = Search {
        roots: Reach::roots(level, places)
            .into_iter()
            .filter_map(|root| {
                Some(Root {
                    place: place(root.kind),
                    path: fs::canonicalize(&root.path).ok()?,
                })
            })
            .collect(),
        outputs: outputs
            .iter()
            .filter_map(|output| fs::canonicalize(output).ok())
            .collect(),
        working_directory: fs::canonicalize(&places.working_directory)
            .unwrap_or_else(|_| places.working_directory.clone()),
        shows: &shows,
        budget: BUDGET,
    };
    search::find(&search, query, limit)
}

/// What a root is, as clients see it.
const fn place(kind: RootKind) -> Place {
    match kind {
        RootKind::Scratch => Place::Scratch,
        RootKind::Project => Place::Project,
        RootKind::Folder => Place::Folder,
        RootKind::Home => Place::Home,
    }
}
