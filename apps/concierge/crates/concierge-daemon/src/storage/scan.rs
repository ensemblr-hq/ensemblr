//! Measuring what the [`Inventory`] names on disk: each Task's Scratch,
//! Outputs and Claude Code files, the orphans, the speech model and the
//! database. Blocking: run it off the async threads.
//!
//! A Task's Claude Code files are found by name only. Its session's
//! transcript, `<session>.jsonl`, and the folder beside it can be in the
//! entry of any directory it ran in: the home directory, its Scratch, or a
//! Project's directory, deleted Projects included. The entry of its Scratch
//! is its own, so that goes whole. Entries of the home directory and of
//! Projects are shared, so nothing else in them is ever its.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use concierge_core::{Harness, OutputChange, Project, ProjectId, Task, TaskId};
use concierge_protocol::{StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage};
use ensemblr_sandbox::{ATTACHMENTS, claude_projects_entry};

use super::guard;
use super::inventory::{Inventory, Known};
use super::measure::{measure, measure_database};
use crate::layout::Layout;
use crate::sync::files;
use crate::task::outputs::Roots;

/// How long one measurement may take before its size is left at 0.
const MEASURE_LIMIT: Duration = Duration::from_secs(30);

/// How long an unknown Scratch stays out of the orphans after it last
/// changed: a Chat's Scratch can be made a moment before its Task is
/// recorded.
const ORPHAN_GRACE: Duration = Duration::from_mins(2);

/// What a scan found: the report, and what the daemon may move to the
/// trash with the folders each must stay inside.
#[derive(Debug, Clone)]
pub(crate) struct Scan {
    pub(crate) report: StorageReport,
    pub(crate) removable: HashMap<PathBuf, Removable>,
}

impl Scan {
    /// The report as Storage lists it: a deleted Task none of whose items
    /// is still there is left out and only counted, so it doesn't push the
    /// Tasks that take space down the list. Whether an item is there
    /// decides, not its size, so a file of a few bytes keeps its Task
    /// listed. The scan itself keeps every Task, so a refusal can still say
    /// why one of their paths stays (ADR 0085).
    pub(crate) fn listed(self) -> StorageReport {
        let (tasks, hidden): (Vec<TaskStorage>, Vec<TaskStorage>) = self
            .report
            .tasks
            .into_iter()
            .partition(has_anything_on_disk);
        StorageReport {
            tasks,
            hidden_deleted_tasks: u64::try_from(hidden.len()).unwrap_or(u64::MAX),
            ..self.report
        }
    }
}

/// Whether `task` is live, or deleted with something it made still on
/// disk: its Scratch, its work folder, a Claude Code, Codex, Pi or Muse Code
/// file or an Output.
fn has_anything_on_disk(task: &TaskStorage) -> bool {
    task.deleted.is_none() || task.items.iter().any(|item| item.exists)
}

/// An item the daemon may move to the trash.
#[derive(Debug, Clone)]
pub(crate) struct Removable {
    /// The bytes it takes.
    pub(crate) size: u64,
    /// The folders it must be inside, links resolved, to be moved.
    pub(crate) roots: Vec<PathBuf>,
}

/// Measures everything `inventory` names, orphans and totals included.
pub(crate) fn everything(inventory: &Inventory, layout: &Layout) -> Scan {
    let shared = shared_entries(inventory, layout);
    let mut removable = HashMap::new();
    let mut tasks: Vec<TaskStorage> = inventory
        .tasks
        .iter()
        .map(|known| task(known, inventory, layout, &shared, &mut removable))
        .collect();
    tasks.sort_by(|a, b| date(b).cmp(&date(a)).then_with(|| a.id.cmp(&b.id)));
    let orphans = orphans(inventory, layout, &mut removable);
    let speech_model = speech_model(layout, &mut removable);
    let totals = totals(&tasks, &orphans, speech_model.as_ref(), layout);
    Scan {
        report: StorageReport {
            totals,
            tasks,
            hidden_deleted_tasks: 0,
            orphans,
            speech_model,
            sync_server: None,
        },
        removable,
    }
}

/// Measures the one Task in `inventory` that is `id`, or `None` when it
/// names no such Task.
pub(crate) fn one(inventory: &Inventory, layout: &Layout, id: TaskId) -> Option<Scan> {
    let known = inventory.task(id)?;
    let mut removable = HashMap::new();
    let shared = shared_entries(inventory, layout);
    let task = task(known, inventory, layout, &shared, &mut removable);
    Some(Scan {
        report: StorageReport {
            totals: StorageTotals::default(),
            tasks: vec![task],
            hidden_deleted_tasks: 0,
            orphans: Vec::new(),
            speech_model: None,
            sync_server: None,
        },
        removable,
    })
}

/// When a Task last mattered, as the report sorts it.
fn date(task: &TaskStorage) -> u64 {
    task.deleted.unwrap_or(task.last_activity)
}

/// The paths of the Folders of `task` and of its `project`.
fn folders(task: &Task, project: Option<&Project>) -> Vec<PathBuf> {
    task.own_folders()
        .iter()
        .chain(project.into_iter().flat_map(Project::folders))
        .map(|folder| folder.path().to_owned())
        .collect()
}

/// `known`'s Scratch, Outputs and Claude Code, Codex, Pi or Muse Code files,
/// with what each removable one of them may be removed from added to
/// `removable`. An Output may be moved to the trash from the Task's Scratch,
/// its Folders and its Project's, its Project's directory and the home
/// directory (ADR 0051). `inventory` says its Project, `layout` where the
/// daemon keeps its files and `shared` Claude Code's shared entries.
///
/// The Scratch's size counts the Work files in it, and its work folder
/// is listed whole (ADR 0057).
///
/// The daemon's `storage::report` decides it, once it knows the
/// Account (ADR 0095).
fn task(
    known: &Known,
    inventory: &Inventory,
    layout: &Layout,
    shared: &[PathBuf],
    removable: &mut HashMap<PathBuf, Removable>,
) -> TaskStorage {
    let id = known.task.id();
    let deleted = known.deleted.is_some();
    let scratch = layout.scratch(id);
    let project = known
        .task
        .project()
        .and_then(|project| inventory.project(project));
    let work_files = Roots::of(layout, &known.task, project);
    let mut roots = work_files.paths().to_vec();
    roots.push(layout.home().to_owned());
    let mut items = Vec::new();
    if let Some(item) = scratch_item(&scratch, deleted) {
        items.push(item);
    }
    items.extend(work_folder_item(&layout.work_folder(id)));
    let listed = known.outputs.iter().filter(|output| {
        !(output.path().starts_with(&scratch) && work_files.is_work_file(output.path()))
    });
    for output in listed {
        items.push(output_item(
            output.path(),
            output.change(),
            &scratch,
            &roots,
        ));
    }
    items.extend(claude_items(known, layout, shared));
    items.extend(codex_items(known, layout, inventory));
    items.extend(pi_item(known, &inventory.pi_home));
    items.extend(muse_item(known, layout));
    for item in items.iter().filter(|item| item.removable) {
        let roots = match item.kind {
            StorageItemKind::Output { .. } => {
                guard::unswapped(&roots, &folders(&known.task, project))
            }
            StorageItemKind::Scratch { .. } => vec![layout.scratches()],
            StorageItemKind::WorkFolder => vec![scratch.clone()],
            StorageItemKind::ClaudeCode => vec![layout.claude_projects()],
            StorageItemKind::Codex if item.path.starts_with(layout.codex_states()) => {
                vec![layout.codex_states()]
            }
            StorageItemKind::Codex => vec![files::codex_sessions(&inventory.codex_home)],
            StorageItemKind::Pi => vec![inventory.pi_home.join("sessions")],
            StorageItemKind::Muse => vec![layout.muse_states()],
            StorageItemKind::SpeechModel => vec![layout.data().to_owned()],
        };
        let size = item.size;
        removable.insert(item.path.clone(), Removable { size, roots });
    }
    let size = items
        .iter()
        .filter(|item| item.exists && !in_scratch(item))
        .map(|item| item.size)
        .fold(0_u64, u64::saturating_add);
    let project = known.task.project();
    TaskStorage {
        id,
        title: known.title.clone(),
        project,
        project_name: project
            .and_then(|project| inventory.project(project))
            .map(|project| project.name().to_string()),
        created: known.created,
        last_activity: known.last_activity,
        deleted: known.deleted,
        size,
        items,
        removable_from_server: false,
    }
}

/// Whether `item` is inside its Task's Scratch, which the Scratch's size
/// already counts: an Output there, or the work folder.
fn in_scratch(item: &StorageItem) -> bool {
    matches!(
        item.kind,
        StorageItemKind::Output {
            in_scratch: true,
            ..
        } | StorageItemKind::WorkFolder
    )
}

/// The work folder at `folder`, when it is there. The Scratch's size
/// counts it; it can go to the trash on its own, and goes with the
/// Scratch when that does.
fn work_folder_item(folder: &Path) -> Option<StorageItem> {
    let metadata = fs::symlink_metadata(folder).ok()?;
    if !metadata.is_dir() {
        return None;
    }
    Some(StorageItem {
        path: folder.to_owned(),
        kind: StorageItemKind::WorkFolder,
        exists: true,
        directory: true,
        size: size_of(folder),
        removable: true,
        cleanup: false,
    })
}

/// The Scratch at `scratch`, when it is there. A deleted Task's goes with
/// "Clean up deleted Tasks"; a live one's stays while the Task needs it.
fn scratch_item(scratch: &Path, deleted: bool) -> Option<StorageItem> {
    let metadata = fs::symlink_metadata(scratch).ok()?;
    if !metadata.is_dir() {
        return None;
    }
    let attachments = size_of(&scratch.join(ATTACHMENTS));
    Some(StorageItem {
        path: scratch.to_owned(),
        kind: StorageItemKind::Scratch { attachments },
        exists: true,
        directory: true,
        size: size_of(scratch),
        removable: deleted,
        cleanup: deleted,
    })
}

/// An Output at `path`. Listed whether or not it is still there; the
/// daemon moves it to the trash only from inside `roots`.
fn output_item(
    path: &Path,
    change: OutputChange,
    scratch: &Path,
    roots: &[PathBuf],
) -> StorageItem {
    let metadata = fs::symlink_metadata(path).ok();
    let exists = metadata.is_some();
    StorageItem {
        path: path.to_owned(),
        kind: StorageItemKind::Output {
            change,
            in_scratch: path.starts_with(scratch),
        },
        exists,
        directory: metadata.as_ref().is_some_and(fs::Metadata::is_dir),
        size: if exists { size_of(path) } else { 0 },
        removable: exists
            && roots
                .iter()
                .any(|root| path.starts_with(root) && path != root),
        cleanup: false,
    }
}

/// `known`'s Claude Code files: the entry of its Scratch, and its
/// session's transcript and folder in the `shared` entries, as `layout` places
/// them. Returns those that are there.
fn claude_items(known: &Known, layout: &Layout, shared: &[PathBuf]) -> Vec<StorageItem> {
    let deleted = known.deleted.is_some();
    let item = |path: PathBuf| harness_item(path, StorageItemKind::ClaudeCode, deleted);
    let own = claude_projects_entry(layout.home(), &layout.scratch(known.task.id()));
    let session = known.task.session().to_string();
    let mut items: Vec<StorageItem> = item(own).into_iter().collect();
    for entry in shared {
        items.extend(item(entry.join(format!("{session}.jsonl"))));
        items.extend(item(entry.join(&session)));
    }
    items
}

/// `known`'s Codex files, for a Codex Task: its state directory and its
/// thread's rollout under Codex's `sessions`, each only when it is there
/// (ADR 0087). `layout` places the state directory and `inventory` holds the
/// rollouts. Returns those that are there.
fn codex_items(known: &Known, layout: &Layout, inventory: &Inventory) -> Vec<StorageItem> {
    if known.task.harness() != Harness::Codex {
        return Vec::new();
    }
    let deleted = known.deleted.is_some();
    let rollout = inventory
        .codex_rollout(&known.task.session().to_string())
        .map(Path::to_path_buf);
    [Some(layout.codex_state(known.task.id())), rollout]
        .into_iter()
        .flatten()
        .filter_map(|path| harness_item(path, StorageItemKind::Codex, deleted))
        .collect()
}

/// `known`'s Pi session directory, for a Pi Task, when it is there
/// (ADR 0089). `pi_home` is where Pi keeps its sessions. Returns it.
fn pi_item(known: &Known, pi_home: &Path) -> Option<StorageItem> {
    if known.task.harness() != Harness::Pi {
        return None;
    }
    let deleted = known.deleted.is_some();
    let path = ensemblr_pi::session_directory(pi_home, known.task.session());
    harness_item(path, StorageItemKind::Pi, deleted)
}

/// `known`'s Muse Code data folder, for a Muse Task, when it is there.
/// `layout` places it. Returns it.
fn muse_item(known: &Known, layout: &Layout) -> Option<StorageItem> {
    if known.task.harness() != Harness::Muse {
        return None;
    }
    let deleted = known.deleted.is_some();
    let path = layout.muse_state(known.task.id());
    harness_item(path, StorageItemKind::Muse, deleted)
}

/// What is at `path` of a Task's files of one Harness, of `kind`, when it is
/// there: removable and due for cleanup once the Task is `deleted`.
fn harness_item(path: PathBuf, kind: StorageItemKind, deleted: bool) -> Option<StorageItem> {
    let metadata = fs::symlink_metadata(&path).ok()?;
    Some(StorageItem {
        size: size_of(&path),
        directory: metadata.is_dir(),
        path,
        kind,
        exists: true,
        removable: deleted,
        cleanup: deleted,
    })
}

/// The entries a Task's transcript can be in besides its Scratch's, which
/// other Tasks and the user's own `claude` share: the home directory's and
/// every Project's, deleted ones included, each once.
fn shared_entries(inventory: &Inventory, layout: &Layout) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    std::iter::once(claude_projects_entry(layout.home(), layout.home()))
        .chain(inventory.projects.iter().map(|project| {
            claude_projects_entry(layout.home(), &layout.project_directory(project))
        }))
        .filter(|entry| seen.insert(entry.clone()))
        .collect()
}

/// What belongs to no Task the history knows: Scratch folders, and the
/// entries Claude Code made for them or for Projects it doesn't know.
fn orphans(
    inventory: &Inventory,
    layout: &Layout,
    removable: &mut HashMap<PathBuf, Removable>,
) -> Vec<StorageItem> {
    let mut orphans = Vec::new();
    let settled = |path: &Path| {
        fs::symlink_metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age >= ORPHAN_GRACE)
    };
    for (name, path) in directories(&layout.scratches()) {
        let Ok(task) = name.parse::<TaskId>() else {
            continue;
        };
        if !inventory.owns(task)
            && settled(&path)
            && let Some(mut item) = scratch_item(&path, true)
        {
            item.cleanup = false;
            orphans.push(item);
        }
    }
    let scratch_prefix = entry_prefix(layout, &layout.scratches());
    let project_prefix = entry_prefix(layout, &layout.projects());
    for (name, path) in directories(&layout.claude_projects()) {
        let orphaned = if let Some(task) = name.strip_prefix(&scratch_prefix) {
            task.parse::<TaskId>()
                .is_ok_and(|task| !inventory.owns(task))
        } else if let Some(project) = name.strip_prefix(&project_prefix) {
            project
                .parse::<ProjectId>()
                .is_ok_and(|project| inventory.project(project).is_none())
        } else {
            false
        };
        if orphaned {
            orphans.push(StorageItem {
                size: size_of(&path),
                path,
                kind: StorageItemKind::ClaudeCode,
                exists: true,
                directory: true,
                removable: true,
                cleanup: false,
            });
        }
    }
    orphans.sort_by(|a, b| a.path.cmp(&b.path));
    for item in &orphans {
        let root = match item.kind {
            StorageItemKind::Scratch { .. } => layout.scratches(),
            _ => layout.claude_projects(),
        };
        removable.insert(
            item.path.clone(),
            Removable {
                size: item.size,
                roots: vec![root],
            },
        );
    }
    orphans
}

/// The start of the name Claude Code gives the entry of a folder in
/// `parent`: the entry of `parent` itself, then a dash.
fn entry_prefix(layout: &Layout, parent: &Path) -> String {
    let entry = claude_projects_entry(layout.home(), parent);
    let name = entry
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{name}-")
}

/// The folders directly in `directory`, by name, not following links.
fn directories(directory: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect()
}

/// The speech models' folder, when it holds anything.
fn speech_model(
    layout: &Layout,
    removable: &mut HashMap<PathBuf, Removable>,
) -> Option<StorageItem> {
    let metadata = fs::symlink_metadata(layout.models()).ok()?;
    if !metadata.is_dir() || fs::read_dir(layout.models()).ok()?.next().is_none() {
        return None;
    }
    let size = size_of(&layout.models());
    removable.insert(
        layout.models(),
        Removable {
            size,
            roots: vec![layout.data().to_owned()],
        },
    );
    Some(StorageItem {
        path: layout.models(),
        kind: StorageItemKind::SpeechModel,
        exists: true,
        directory: true,
        size,
        removable: true,
        cleanup: false,
    })
}

/// Totals `tasks`, `orphans` and `speech_model` with shared data placed by
/// `layout`, counting each path once. Returns the bytes per kind.
/// A Work folder is already counted by its containing Scratch.
fn totals(
    tasks: &[TaskStorage],
    orphans: &[StorageItem],
    speech_model: Option<&StorageItem>,
    layout: &Layout,
) -> StorageTotals {
    let mut totals = StorageTotals {
        speech_models: speech_model.map_or(0, |item| item.size),
        muse_sessions: size_of(&layout.muse_states().join("shared")),
        database: measure_database(&layout.database(), deadline()).unwrap_or(0),
        ..StorageTotals::default()
    };
    let mut counted = HashSet::new();
    let items = tasks.iter().flat_map(|task| &task.items).chain(orphans);
    for item in items.filter(|item| item.exists) {
        if !counted.insert(item.path.as_path()) {
            continue;
        }
        match item.kind {
            StorageItemKind::Scratch { attachments } => {
                totals.attachments = totals.attachments.saturating_add(attachments);
                let rest = item.size.saturating_sub(attachments);
                totals.scratch = totals.scratch.saturating_add(rest);
            }
            StorageItemKind::Output { in_scratch, .. } => {
                if !in_scratch && !kept_by_concierge(&item.path, layout) {
                    totals.outputs_elsewhere = totals.outputs_elsewhere.saturating_add(item.size);
                }
            }
            StorageItemKind::ClaudeCode => {
                totals.claude_sessions = totals.claude_sessions.saturating_add(item.size);
            }
            StorageItemKind::Codex => {
                totals.codex_sessions = totals.codex_sessions.saturating_add(item.size);
            }
            StorageItemKind::Pi => {
                totals.pi_sessions = totals.pi_sessions.saturating_add(item.size);
            }
            StorageItemKind::Muse => {
                totals.muse_sessions = totals.muse_sessions.saturating_add(item.size);
            }
            StorageItemKind::WorkFolder | StorageItemKind::SpeechModel => {}
        }
    }
    totals
}

/// Whether `path` is in a folder another total counts: a Scratch,
/// Claude Code's entries or the speech models.
fn kept_by_concierge(path: &Path, layout: &Layout) -> bool {
    [
        layout.scratches(),
        layout.claude_projects(),
        layout.models(),
    ]
    .iter()
    .any(|folder| path.starts_with(folder))
}

/// The bytes at `path`, 0 when it can't be measured in time.
fn size_of(path: &Path) -> u64 {
    measure(path, deadline()).unwrap_or(0)
}

fn deadline() -> Instant {
    Instant::now() + MEASURE_LIMIT
}
