//! "@" in the composer: the files a Task reaches whose path matches what
//! the user typed (ADR 0026).
//!
//! Where to look comes from `ensemblr-sandbox`'s [`Reach`], the one
//! description of what a level reaches: the places it reaches whole, and
//! which paths in them it shows, given the places the Task's sandbox gets
//! (`task::launch`). At Full access, which has no sandbox, the list shows
//! what Home access would, so secrets never appear in it.

mod mentions;
mod search;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_core::{AccessLevel, TaskId};
use concierge_protocol::{Failure, FailureKind, FileMatch, Place};
use ensemblr_sandbox::{Config, Places, Reach, RootKind};

use crate::registry::{Registry, Shared, internal, unknown_task};
use crate::task::launch;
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
    let reached = Reached::of(&registry.shared, task).await?;
    let query = query.to_owned();
    let limit = usize::try_from(limit.min(MAX_MATCHES)).unwrap_or(0);
    tokio::task::spawn_blocking(move || search_in(&reached, &query, limit))
        .await
        .map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("The search for files stopped: {error}"),
            )
        })
}

/// How long telling the files a message mentions may take. The Task's
/// actor waits on it, and a file on a stalled mount mustn't hold it up.
const MENTIONS_PATIENCE: Duration = Duration::from_secs(3);

/// The files the user's message `text` to `task` mentions with "@": the
/// ones "@" could have offered, resolved against where the Task's `claude`
/// runs (ADR 0059). None when they can't be told, or not within
/// [`MENTIONS_PATIENCE`], which only costs the message its file chips.
pub(crate) async fn mentioned(shared: &Shared, task: TaskId, text: &str) -> Vec<PathBuf> {
    match tokio::time::timeout(MENTIONS_PATIENCE, mentioned_by(shared, task, text)).await {
        Ok(mentioned) => mentioned,
        Err(_late) => {
            tracing::warn!(%task, "telling what a message mentions took too long; it records none");
            Vec::new()
        }
    }
}

/// [`mentioned`], however long it takes.
async fn mentioned_by(shared: &Shared, task: TaskId, text: &str) -> Vec<PathBuf> {
    if mentions::written(text).is_empty() {
        return Vec::new();
    }
    let reached = match Reached::of(shared, task).await {
        Ok(reached) => reached,
        Err(failure) => {
            tracing::warn!(%task, %failure, "couldn't tell what a message mentions");
            return Vec::new();
        }
    };
    let text = text.to_owned();
    tokio::task::spawn_blocking(move || mentioned_in(&reached, &text))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%task, %error, "couldn't tell what a message mentions");
            Vec::new()
        })
}

/// What a Task reaches, as "@" looks through it.
struct Reached {
    level: AccessLevel,
    places: Places,
    config: Config,
    outputs: Vec<PathBuf>,
}

impl Reached {
    /// The Outputs that are there, without links. Blocks.
    fn canonical_outputs(&self) -> Vec<PathBuf> {
        self.outputs
            .iter()
            .filter_map(|output| fs::canonicalize(output).ok())
            .collect()
    }

    /// The working directory without links, or as it is when that can't be
    /// told. Blocks.
    fn canonical_working_directory(&self) -> PathBuf {
        fs::canonicalize(&self.places.working_directory)
            .unwrap_or_else(|_| self.places.working_directory.clone())
    }

    /// What `task` reaches now.
    ///
    /// # Errors
    ///
    /// A Task the store doesn't know or can't read, places the sandbox
    /// can't have, and Outputs that can't be listed.
    async fn of(shared: &Shared, task: TaskId) -> Result<Self, Failure> {
        let (summary, project) = shared
            .store
            .read(move |reader| {
                let Some(summary) = reader.task(task)? else {
                    return Ok(None);
                };
                let project = match summary.task.project() {
                    Some(project) => reader.project(project)?,
                    None => None,
                };
                Ok(Some((summary, project)))
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        let task = summary.task;
        let places = launch::reachable_places(shared, &task, project.as_ref())
            .await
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
        // Work files aren't Outputs, and the walk skips the hidden folders
        // they are in (ADR 0057). One only on another Machine says nothing
        // of what is at its path here (ADR 0076).
        let outputs = shared
            .outputs(task.id())
            .await?
            .into_iter()
            .filter(|output| output.elsewhere.is_none() && !output.work_file)
            .map(|output| output.path)
            .collect();
        Ok(Self {
            level: task.access().level(),
            places,
            config,
            outputs,
        })
    }
}

/// The files `text` mentions that a Task which reached what `reached`
/// says could have been offered: one of its Outputs, or a file in a place
/// it reaches whole that its level shows. Blocks.
fn mentioned_in(reached: &Reached, text: &str) -> Vec<PathBuf> {
    let listing = Reach::for_listing(reached.level, &reached.places, &reached.config);
    let roots: Vec<PathBuf> = Reach::roots(reached.level, &reached.places)
        .into_iter()
        .filter_map(|root| fs::canonicalize(&root.path).ok())
        .collect();
    let outputs = reached.canonical_outputs();
    let offered = |path: &Path| {
        listing.shows(path)
            && (outputs.iter().any(|output| output == path)
                || roots.iter().any(|root| path.starts_with(root)))
    };
    mentions::resolve(text, &reached.canonical_working_directory(), offered)
}

/// The files matching `query` in what a Task which reached what `reached`
/// says could be offered, at most `limit`, best first. Blocks.
fn search_in(reached: &Reached, query: &str, limit: usize) -> Vec<FileMatch> {
    let reach = Reach::for_listing(reached.level, &reached.places, &reached.config);
    let shows = |path: &Path| reach.shows(path);
    let search = Search {
        roots: Reach::roots(reached.level, &reached.places)
            .into_iter()
            .filter_map(|root| {
                Some(Root {
                    place: place(root.kind),
                    path: fs::canonicalize(&root.path).ok()?,
                })
            })
            .collect(),
        outputs: reached.canonical_outputs(),
        working_directory: reached.canonical_working_directory(),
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
