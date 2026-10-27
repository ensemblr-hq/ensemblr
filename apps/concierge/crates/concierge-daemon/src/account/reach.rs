//! What a message takes from another Account's things (ADR 0097): a
//! Mention or an Attachment from the Scratch, Project directory, Memory or
//! Folders of a thing that lives elsewhere than the Task does. The Composer
//! warns about it and names the server the file is about to reach; the
//! warning doesn't stop the message.

use std::path::{Path, PathBuf};

use concierge_core::{AccountChoice, TaskId};
use concierge_protocol::{Failure, ReachPlace, ReachWarning};
use concierge_store::{Reader, StoreError, Thing};

use crate::layout::Layout;
use crate::registry::{Registry, internal, unknown_task};
use crate::sync::files::FolderMap;
use crate::task::record::account::task_account;

/// A place a thing keeps files in, and where the thing lives.
#[derive(Debug, Clone)]
struct Place {
    root: PathBuf,
    kind: ReachPlace,
    from: AccountChoice,
}

/// For each of `paths`, in order, the warning the Composer of `task` shows
/// for it, or `None`. A Task on This Machine only reaches no server, so it
/// gets none; nor does a file that doesn't exist, or lies in no Scratch,
/// Project or Folder of another Account. A path is read as the file it
/// leads to, links resolved, so a link into another Account's Scratch
/// counts as that Scratch.
///
/// # Errors
///
/// A [`Failure`] for a Task the daemon doesn't know, or a store that can't
/// be read.
pub(crate) async fn warnings(
    registry: &Registry,
    task: TaskId,
    paths: Vec<PathBuf>,
) -> Result<Vec<Option<ReachWarning>>, Failure> {
    let shared = &registry.shared;
    let (layout, local) = (shared.layout.clone(), shared.store.machine());
    let read = shared
        .store
        .read(move |reader| {
            let Some(summary) = reader.task(task)? else {
                return Ok(None);
            };
            let summary_task = &summary.task;
            let account = task_account(
                reader,
                task,
                summary_task.project(),
                summary.conversation_started,
            )?;
            Ok(Some((account, places(reader, &layout, local)?)))
        })
        .await
        .map_err(|error| internal(&error))?;
    let Some((account, places)) = read else {
        return Err(unknown_task(task));
    };
    let server = match account {
        AccountChoice::Account(id) => shared
            .accounts
            .get(id)
            .map(|signed_in| signed_in.client().address().as_str().to_owned()),
        AccountChoice::ThisMachineOnly => None,
    };
    let Some(server) = server else {
        return Ok(vec![None; paths.len()]);
    };
    let places = canonical(places).await;
    let mut warnings = Vec::with_capacity(paths.len());
    for path in paths {
        let warning = match tokio::fs::canonicalize(&path).await {
            Ok(file) => warning(&places, &file, account, &server),
            Err(_) => None,
        };
        warnings.push(warning);
    }
    Ok(warnings)
}

/// The warning for `file`, a canonical path, in a Task of `account`: the
/// place deepest in the tree that holds it decides, and a file that is as
/// deep in a place of the Task's own Account, such as a Folder both share,
/// gets none.
fn warning(
    places: &[Place],
    file: &Path,
    account: AccountChoice,
    server: &str,
) -> Option<ReachWarning> {
    let holding: Vec<&Place> = places
        .iter()
        .filter(|place| file.starts_with(&place.root))
        .collect();
    let depth = holding
        .iter()
        .map(|place| place.root.components().count())
        .max()?;
    let deepest: Vec<&&Place> = holding
        .iter()
        .filter(|place| place.root.components().count() == depth)
        .collect();
    if deepest.iter().any(|place| place.from == account) {
        return None;
    }
    let place = deepest.first()?;
    Some(ReachWarning {
        from: place.from,
        place: place.kind,
        server: server.to_owned(),
    })
}

/// Every place a Task, Project or Automation keeps files in, with where
/// each lives.
fn places(
    reader: &Reader,
    layout: &Layout,
    local: concierge_core::MachineId,
) -> Result<Vec<Place>, StoreError> {
    let mut places = Vec::new();
    let mut add = |roots: Vec<PathBuf>, kind: ReachPlace, from: AccountChoice| {
        places.extend(roots.into_iter().map(|root| Place { root, kind, from }));
    };
    for summary in reader.tasks()? {
        let task = &summary.task;
        let from = task_account(
            reader,
            task.id(),
            task.project(),
            summary.conversation_started,
        )?;
        add(vec![layout.scratch(task.id())], ReachPlace::Scratch, from);
        let folders = FolderMap::of_task(reader, local, task)?.places(local, |_| String::new());
        add(folder_roots(folders), ReachPlace::Folder, from);
    }
    for project in reader.projects()? {
        let from = home(reader, &Thing::Project(project.id()))?;
        add(
            vec![layout.project_directory(&project)],
            ReachPlace::ProjectFiles,
            from,
        );
        add(
            vec![layout.memory_directory(project.id())],
            ReachPlace::Memory,
            from,
        );
        let folders =
            FolderMap::of_project(reader, local, project.id())?.places(local, |_| String::new());
        add(folder_roots(folders), ReachPlace::Folder, from);
    }
    for automation in reader.automations()? {
        let from = home(reader, &Thing::Automation(automation.id()))?;
        let roots = automation
            .definition()
            .folders()
            .iter()
            .map(|folder| folder.path().to_owned())
            .collect();
        add(roots, ReachPlace::Folder, from);
    }
    Ok(places)
}

/// Where `thing` lives, This Machine only for one the log holds no start
/// of.
fn home(reader: &Reader, thing: &Thing) -> Result<AccountChoice, StoreError> {
    Ok(reader
        .home(thing)?
        .unwrap_or(AccountChoice::ThisMachineOnly))
}

/// The paths of `places`: each Folder as it was attached, and where this
/// Machine has it.
fn folder_roots(places: Vec<concierge_protocol::FolderPlace>) -> Vec<PathBuf> {
    places
        .into_iter()
        .flat_map(|place| [Some(place.folder), place.here])
        .flatten()
        .collect()
}

/// `places` with their roots canonical, links resolved, so they compare
/// with the canonical path of a file. A root that doesn't exist holds no
/// file and is left out.
async fn canonical(places: Vec<Place>) -> Vec<Place> {
    let mut found = Vec::with_capacity(places.len());
    for place in places {
        if let Ok(root) = tokio::fs::canonicalize(&place.root).await {
            found.push(Place { root, ..place });
        }
    }
    found
}
