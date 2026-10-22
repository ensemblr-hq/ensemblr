//! Machines that take in one another's events, in any order and in batches
//! of any size, show what a rebuild of the log shows (ADR 0073).
//!
//! Each case has three Machines write Projects, Tasks, Automations, Runs and
//! files while their clocks jump about, and trade events now and then. The
//! logs they end up with are then fed to fresh stores in several arrival
//! orders. A failure names its seed.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{
    Rng, TestClock, deliver, folder, folder_mode, name, project_id, store, store_at, task_id,
};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, MachineId, Output, OutputChange,
    Project, ProjectId, Run, RunCause, RunId, RunMachines, RunOutcome, SessionId, Task,
    TaskDefinition, Trigger, TriggerKind,
};
use concierge_event::{
    Author, AutomationEvent, BlobHash, BlobRef, Event, EventId, FileContent, FilesEvent, Hlc,
    ProjectEvent, ProjectFile, ProjectFileRoot, Recorded, Replicated, ScratchFile, TaskActivity,
    TaskEvent,
};
use concierge_store::{
    DeletedTask, FolderPlace, ProjectFileEntry, Reader, RecordedOutput, RunSummary, ScratchEntry,
    SearchHit, SessionParts, Store, TaskSummary,
};
use tempfile::TempDir;
use uuid::Uuid;

const CASES: u64 = 40;
/// Few ids, so events keep running into the same Tasks, Projects and
/// Automations, including ones that don't exist yet.
const IDS: usize = 3;
const MACHINES: usize = 3;
/// How many arrival orders each case feeds a fresh store.
const ARRIVALS: usize = 4;
const PATHS: [&str; 3] = ["/home/me/a", "/home/me/b", "/home/me/c"];
/// Where a Machine that didn't attach a Folder may map it.
const MAPPED: [&str; 2] = ["/Users/bo/a", "/Users/bo/b"];
const WORDS: [&str; 4] = ["invoice", "garden", "report", "budget"];
const BASE: u64 = 1_700_000_000_000;

fn id(rng: &mut Rng) -> u128 {
    u128::try_from(rng.below(IDS)).unwrap()
}

fn automation_id(n: u128) -> AutomationId {
    AutomationId::from_uuid(Uuid::from_u128(0x300 + n))
}

fn run_id(n: u128) -> RunId {
    RunId::from_uuid(Uuid::from_u128(0x400 + n))
}

fn path(rng: &mut Rng) -> &'static str {
    rng.pick(&PATHS)
}

fn text(rng: &mut Rng) -> String {
    (0..=rng.below(3))
        .map(|_| *rng.pick(&WORDS))
        .collect::<Vec<_>>()
        .join(" ")
}

fn rank(rng: &mut Rng) -> i64 {
    i64::try_from(rng.below(100)).unwrap()
}

fn project_event(rng: &mut Rng) -> ProjectEvent {
    let project = project_id(id(rng));
    match rng.below(10) {
        0 => {
            let created = Project::new(project, name(&text(rng)));
            ProjectEvent::Created(
                (0..rng.below(3))
                    .map(|_| folder(path(rng)))
                    .fold(created, Project::with_folder),
            )
        }
        1 => ProjectEvent::Renamed {
            project,
            name: name(&text(rng)),
        },
        2 => ProjectEvent::FolderAttached {
            project,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        7 => ProjectEvent::FolderModeChanged {
            project,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        3 => ProjectEvent::FolderDetached {
            project,
            folder: folder(path(rng)),
        },
        4 | 5 => ProjectEvent::FolderMapped {
            project,
            folder: folder(path(rng)),
            path: rng.chance().then(|| folder(rng.pick(&MAPPED))),
        },
        6 => ProjectEvent::Placed {
            project,
            rank: rank(rng),
        },
        _ => ProjectEvent::Deleted { project },
    }
}

fn task_event(rng: &mut Rng) -> TaskEvent {
    let n = id(rng);
    let task = task_id(n);
    match rng.below(15) {
        0 | 1 => {
            let created = Task::new(
                task,
                SessionId::from_uuid(Uuid::from_u128(0x200 + n)),
                Access::new(AccessLevel::FolderAccess),
                ApprovalMode::Ask,
            );
            TaskEvent::Created(
                (0..rng.below(3))
                    .map(|_| folder(path(rng)))
                    .fold(created, Task::with_folder),
            )
        }
        2 => TaskEvent::Renamed {
            task,
            title: name(&text(rng)),
        },
        3 => TaskEvent::FolderAttached {
            task,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        13 => TaskEvent::FolderModeChanged {
            task,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        4 => TaskEvent::FolderDetached {
            task,
            folder: folder(path(rng)),
        },
        5 | 6 => TaskEvent::FolderMapped {
            task,
            folder: folder(path(rng)),
            path: rng.chance().then(|| folder(rng.pick(&MAPPED))),
        },
        7 => TaskEvent::Archived { task },
        8 => TaskEvent::Unarchived { task },
        9 => TaskEvent::Pinned {
            task,
            rank: rank(rng),
        },
        10 => TaskEvent::Placed {
            task,
            place: rank(rng),
        },
        11 => TaskEvent::Moved {
            task,
            project: rng.chance().then(|| project_id(id(rng))),
        },
        12 => TaskEvent::Unpinned { task },
        _ => TaskEvent::Deleted { task },
    }
}

fn activity(rng: &mut Rng) -> TaskActivity {
    let task = task_id(id(rng));
    match rng.below(4) {
        0 => TaskActivity::Message {
            task,
            author: if rng.chance() {
                Author::User
            } else {
                Author::Claude
            },
            text: text(rng),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        },
        1 => TaskActivity::ToolFinished {
            task,
            call: "call".to_owned(),
            output: text(rng),
            failed: false,
            refused: false,
            subagent: None,
        },
        _ => TaskActivity::OutputRecorded {
            task,
            output: Output::new(
                format!("{}/out.md", path(rng)),
                if rng.chance() {
                    OutputChange::Created
                } else {
                    OutputChange::Changed
                },
            )
            .unwrap(),
        },
    }
}

fn automation_event(rng: &mut Rng) -> AutomationEvent {
    let n = id(rng);
    match rng.below(6) {
        0 | 1 => {
            let definition = TaskDefinition::new(
                text(rng),
                Access::new(AccessLevel::Sandboxed),
                ApprovalMode::Auto,
            )
            .unwrap();
            AutomationEvent::Saved(Automation::new(
                automation_id(n),
                name(&text(rng)),
                definition,
                Trigger::TerminalCommand,
                RunMachines::one(MachineId::from_uuid(Uuid::from_u128(0x500))),
            ))
        }
        2 => AutomationEvent::Deleted {
            automation: automation_id(n),
        },
        3 => AutomationEvent::Placed {
            automation: automation_id(n),
            rank: rank(rng),
        },
        // A Run is its Task's alone, so `run_of_task` has one answer.
        4 => AutomationEvent::RunStarted(Run::new(
            run_id(n),
            automation_id(n),
            task_id(n),
            RunCause::Trigger(TriggerKind::TerminalCommand),
        )),
        _ => AutomationEvent::RunEnded {
            run: run_id(n),
            outcome: *rng.pick(&[
                RunOutcome::Completed,
                RunOutcome::Failed,
                RunOutcome::Interrupted,
            ]),
        },
    }
}

fn blob(rng: &mut Rng) -> BlobRef {
    let bytes = *rng.pick(&["one", "two", "three"]);
    BlobRef {
        hash: BlobHash::of(bytes.as_bytes()),
        size: u64::try_from(bytes.len()).unwrap(),
        seal: None,
    }
}

fn content(rng: &mut Rng) -> FileContent {
    match rng.below(4) {
        0 | 1 => FileContent::Stored(blob(rng)),
        2 => FileContent::TooLarge { size: 9_000_000 },
        _ => FileContent::Removed,
    }
}

fn files_event(rng: &mut Rng) -> FilesEvent {
    let n = id(rng);
    match rng.below(5) {
        0 | 1 => FilesEvent::ScratchStored {
            task: task_id(n),
            files: (0..=rng.below(2))
                .map(|_| ScratchFile {
                    path: PathBuf::from(*rng.pick(&["a.txt", "b/c.txt"])),
                    content: content(rng),
                })
                .collect(),
        },
        2 | 3 => FilesEvent::SessionStored {
            task: task_id(n),
            session: SessionId::from_uuid(Uuid::from_u128(if rng.below(8) == 0 {
                0x999
            } else {
                0x200 + n
            })),
            part: u32::try_from(rng.below(3)).unwrap(),
            blob: blob(rng),
        },
        _ => {
            let (root, paths) = if rng.chance() {
                (
                    ProjectFileRoot::Directory,
                    ["CLAUDE.md", "CLAUDE.conflict-bo.md"],
                )
            } else {
                (ProjectFileRoot::Memory, ["MEMORY.md", "notes/a.md"])
            };
            FilesEvent::ProjectFileStored {
                project: project_id(n),
                file: ProjectFile {
                    root,
                    path: PathBuf::from(*rng.pick(&paths)),
                },
                content: content(rng),
                base: rng.chance().then(|| blob(rng).hash),
            }
        }
    }
}

/// The Machine that writes what no Machine of this version would.
const FORGER: u128 = 0x900;

/// Events a newer Concierge, a damaged one or a hostile one might send: of a
/// group or kind this version doesn't know, with a value it refuses, and
/// naming one Task while the sender says another. Each stays in the log and
/// none changes anything, except the events that are fine and only lie about
/// their Task.
fn forged(rng: &mut Rng) -> Vec<Replicated> {
    let mut at = BASE + 5;
    (1..=u64::try_from(3 + rng.below(8)).unwrap())
        .map(|sequence| {
            let n = id(rng);
            let task = task_id(n);
            let other = task_id((n + 1) % u128::try_from(IDS).unwrap());
            let (task_uuid, project_uuid) = (task.uuid(), project_id(n).uuid());
            let (claimed, payload) = match rng.below(13) {
                0 => (Some(task), r#"{"group":"quiz","question":"why"}"#.to_owned()),
                1 => (
                    Some(task),
                    format!(r#"{{"group":"task","kind":"teleported","task":"{task_uuid}"}}"#),
                ),
                2 => (
                    Some(task),
                    format!(
                        r#"{{"group":"task","kind":"folder_attached","task":"{task_uuid}","folder":"relative/dir"}}"#
                    ),
                ),
                3 => (
                    Some(task),
                    format!(r#"{{"group":"task","kind":"renamed","task":"{task_uuid}","title":""}}"#),
                ),
                4 => (
                    None,
                    format!(
                        r#"{{"group":"project","kind":"folder_attached","project":"{project_uuid}","folder":"relative/dir"}}"#
                    ),
                ),
                5 => (
                    None,
                    format!(r#"{{"group":"project","kind":"renamed","project":"{project_uuid}","name":""}}"#),
                ),
                6 => (
                    Some(task),
                    format!(
                        r#"{{"group":"files","kind":"scratch_stored","task":"{task_uuid}","files":[{{"path":"../out","content":{{"state":"removed"}}}}]}}"#
                    ),
                ),
                7 => (
                    None,
                    format!(
                        r#"{{"group":"files","kind":"project_file_stored","project":"{project_uuid}","file":{{"root":"directory","path":".mcp.json"}},"content":{{"state":"removed"}}}}"#
                    ),
                ),
                8 => (Some(task), "not json at all".to_owned()),
                // Fine, but the sender says it belongs to another Task.
                9 | 10 => (
                    Some(other),
                    format!(
                        r#"{{"group":"activity","kind":"message","task":"{task_uuid}","author":"user","text":"garden report"}}"#
                    ),
                ),
                11 => (
                    Some(other),
                    format!(r#"{{"group":"task","kind":"renamed","task":"{task_uuid}","title":"budget"}}"#),
                ),
                // Fine, and says it belongs to no Task.
                _ => (
                    None,
                    format!(
                        r#"{{"group":"activity","kind":"message","task":"{task_uuid}","author":"claude","text":"invoice"}}"#
                    ),
                ),
            };
            at += u64::try_from(rng.below(30)).unwrap();
            Replicated {
                id: EventId {
                    machine: MachineId::from_uuid(Uuid::from_u128(FORGER)),
                    sequence,
                },
                at: Hlc::new(at, 0),
                task: claimed,
                payload,
            }
        })
        .collect()
}

fn event(rng: &mut Rng) -> Event {
    match rng.below(10) {
        0..=1 => project_event(rng).into(),
        2..=4 => task_event(rng).into(),
        5..=6 => activity(rng).into(),
        7 => automation_event(rng).into(),
        _ => files_event(rng).into(),
    }
}

/// Everything the store shows, read through its API.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    projects: Vec<Project>,
    project_ranks: Vec<(ProjectId, Option<i64>)>,
    every_project: Vec<Project>,
    tasks: Vec<TaskSummary>,
    deleted_tasks: Vec<DeletedTask>,
    automations: Vec<Automation>,
    automation_ranks: Vec<(AutomationId, Option<i64>)>,
    run_histories: Vec<Vec<RunSummary>>,
    runs_of_tasks: Vec<Option<Run>>,
    outputs: Vec<Vec<RecordedOutput>>,
    histories: Vec<Vec<Recorded>>,
    searches: Vec<Vec<SearchHit>>,
    project_places: Vec<Vec<Vec<FolderPlace>>>,
    task_places: Vec<Vec<Vec<FolderPlace>>>,
    scratch: Vec<Vec<ScratchEntry>>,
    sessions: Vec<Option<SessionParts>>,
    project_files: Vec<Vec<ProjectFileEntry>>,
    holds: Vec<(MachineId, u64)>,
}

/// The fields of `left` that differ from `right`, each with both values,
/// so a failure shows what differs and not everything the store shows.
fn differences(left: &Snapshot, right: &Snapshot) -> Vec<String> {
    macro_rules! compare {
        ($($field:ident),* $(,)?) => {
            [$((
                stringify!($field),
                left.$field == right.$field,
                format!("{:?}", left.$field),
                format!("{:?}", right.$field),
            )),*]
        };
    }
    compare!(
        projects,
        project_ranks,
        every_project,
        tasks,
        deleted_tasks,
        automations,
        automation_ranks,
        run_histories,
        runs_of_tasks,
        outputs,
        histories,
        searches,
        project_places,
        task_places,
        scratch,
        sessions,
        project_files,
        holds,
    )
    .into_iter()
    .filter(|(_, same, ..)| !same)
    .map(|(field, _, left, right)| format!("{field}:\n  {left}\n  {right}"))
    .collect()
}

fn assert_same(context: &str, left: &Snapshot, right: &Snapshot) {
    let differences = differences(left, right);
    assert!(
        differences.is_empty(),
        "{context}:\n{}",
        differences.join("\n")
    );
}

fn history(reader: &Reader, n: u128) -> Vec<Recorded> {
    let mut all = Vec::new();
    let mut before = None;
    loop {
        let page = reader.history(task_id(n), before, 7).unwrap();
        all.extend(page.entries);
        before = page.older;
        if before.is_none() {
            break all;
        }
    }
}

/// What `reader` shows, with the Folders placed as each of `machines` has
/// them.
fn snapshot(reader: &Reader, machines: &[MachineId]) -> Snapshot {
    let ids = 0..u128::try_from(IDS).unwrap();
    Snapshot {
        projects: reader.projects().unwrap(),
        project_ranks: reader.project_ranks().unwrap(),
        every_project: reader.every_project().unwrap(),
        tasks: reader.tasks().unwrap(),
        deleted_tasks: reader.deleted_tasks().unwrap(),
        automations: reader.automations().unwrap(),
        automation_ranks: reader.automation_ranks().unwrap(),
        run_histories: ids
            .clone()
            .map(|n| reader.run_history(automation_id(n), 500).unwrap())
            .collect(),
        runs_of_tasks: ids
            .clone()
            .map(|n| reader.run_of_task(task_id(n)).unwrap())
            .collect(),
        outputs: ids
            .clone()
            .map(|n| reader.outputs_with_machines(task_id(n)).unwrap())
            .collect(),
        histories: ids.clone().map(|n| history(reader, n)).collect(),
        searches: WORDS
            .iter()
            .map(|word| {
                let mut hits = reader.search(word, 500).unwrap();
                // Which of equal scores comes first follows the order events
                // arrived in, which is nobody's business here.
                hits.sort_by_key(|hit| hit.event);
                hits
            })
            .collect(),
        project_places: ids
            .clone()
            .map(|n| {
                machines
                    .iter()
                    .map(|machine| {
                        reader
                            .project_folder_places(project_id(n), *machine)
                            .unwrap()
                    })
                    .collect()
            })
            .collect(),
        task_places: ids
            .clone()
            .map(|n| {
                machines
                    .iter()
                    .map(|machine| reader.task_folder_places(task_id(n), *machine).unwrap())
                    .collect()
            })
            .collect(),
        scratch: ids
            .clone()
            .map(|n| reader.scratch_files(task_id(n)).unwrap())
            .collect(),
        sessions: ids
            .clone()
            .map(|n| reader.session_parts(task_id(n)).unwrap())
            .collect(),
        project_files: ids
            .map(|n| reader.project_files(project_id(n)).unwrap())
            .collect(),
        holds: reader.holds().unwrap(),
    }
}

/// One Machine of the case, with the time its clock reads.
struct Writer {
    _directory: TempDir,
    store: Store,
    clock: TestClock,
    now: u64,
}

fn writers() -> Vec<Writer> {
    (0..MACHINES)
        .map(|n| {
            let now = BASE + 7 * u64::try_from(n).unwrap();
            let (directory, store, clock) = store_at(now);
            Writer {
                _directory: directory,
                store,
                clock,
                now,
            }
        })
        .collect()
}

/// Has three Machines write at random, and trade what they wrote now and
/// then, so some of their events are written knowing others and some are
/// not.
fn write(rng: &mut Rng) -> Vec<Writer> {
    let mut writers = writers();
    for _ in 0..(12 + rng.below(20)) {
        let who = rng.below(MACHINES);
        let writer = &mut writers[who];
        // The clock runs ahead, or a little back.
        let step = i64::try_from(rng.below(40)).unwrap() - 8;
        writer.now = writer.now.saturating_add_signed(step);
        writer.clock.set(writer.now);
        let batch: Vec<Event> = (0..=rng.below(5)).map(|_| event(rng)).collect();
        writer.store.append_all(batch).unwrap();
        if rng.chance() {
            let from = rng.below(MACHINES);
            let to = (from + 1 + rng.below(MACHINES - 1)) % MACHINES;
            let (from, to) = pair(&mut writers, from, to);
            deliver(&from.store, &mut to.store);
        }
    }
    writers
}

/// Two different Machines of `writers`, the second to be written to.
fn pair(writers: &mut [Writer], from: usize, to: usize) -> (&Writer, &mut Writer) {
    assert_ne!(from, to);
    if from < to {
        let (low, high) = writers.split_at_mut(to);
        (&low[from], &mut high[0])
    } else {
        let (low, high) = writers.split_at_mut(from);
        (&high[0], &mut low[to])
    }
}

/// Every Machine takes in every other's events.
fn trade_everything(writers: &mut [Writer]) {
    for from in 0..MACHINES {
        for to in (0..MACHINES).filter(|to| *to != from) {
            let (from, to) = pair(writers, from, to);
            deliver(&from.store, &mut to.store);
        }
    }
}

/// Each Machine's own events, in the order it wrote them, and the forged
/// ones as one more Machine's.
fn logs(writers: &[Writer], forged: &[Replicated]) -> Vec<Vec<Replicated>> {
    writers
        .iter()
        .map(|writer| {
            writer
                .store
                .own_events_after(0, usize::MAX, usize::MAX)
                .unwrap()
        })
        .chain([forged.to_vec()])
        .collect()
}

/// The events of `logs` in an order that keeps each Machine's own in
/// sequence: a random merge, or the log's own order when `rng` is `None`.
fn arrival(logs: &[Vec<Replicated>], rng: Option<&mut Rng>) -> Vec<Replicated> {
    let mut all: Vec<Replicated> = logs.iter().flatten().cloned().collect();
    let Some(rng) = rng else {
        all.sort_by_key(|event| (event.at, event.id));
        return all;
    };
    let mut queues: Vec<_> = logs.iter().map(|log| log.iter().cloned()).collect();
    all.clear();
    while !queues.iter().all(|queue| queue.len() == 0) {
        let queue = &mut queues[rng.below(logs.len())];
        // Often several in a row from one Machine, as a pull answers.
        for _ in 0..=rng.below(3) {
            all.extend(queue.next());
        }
    }
    all
}

/// A new Machine's store that takes `events` in batches of `size`, and how
/// many things it rebuilt doing it.
fn take(events: &[Replicated], size: usize) -> (TempDir, Store, usize) {
    let (directory, mut store, _) = store();
    let mut rebuilt = 0;
    for batch in events.chunks(size) {
        rebuilt += store.ingest(batch.to_vec()).unwrap().rebuilds;
    }
    (directory, store, rebuilt)
}

/// The first part of what the generated logs show that `seen` doesn't
/// reach, so the property isn't proven on logs that leave it empty.
fn reached(seen: &Snapshot, machines: &[MachineId], found: &mut BTreeSet<&'static str>) {
    let places = || {
        seen.project_places
            .iter()
            .chain(&seen.task_places)
            .flatten()
            .flatten()
    };
    let checks = [
        (
            "folder on a Machine that mapped it",
            places().any(|place| {
                place
                    .path
                    .as_ref()
                    .is_some_and(|path| path != &place.folder)
            }),
        ),
        (
            "folder a Machine hasn't mapped",
            places().any(|place| place.path.is_none()),
        ),
        (
            "a task's own folders",
            seen.task_places
                .iter()
                .flatten()
                .any(|places| !places.is_empty()),
        ),
        (
            "stored scratch file",
            seen.scratch
                .iter()
                .flatten()
                .any(|file| matches!(file.content, FileContent::Stored(_))),
        ),
        (
            "too large scratch file",
            seen.scratch
                .iter()
                .flatten()
                .any(|file| matches!(file.content, FileContent::TooLarge { .. })),
        ),
        (
            "removed scratch file",
            seen.scratch
                .iter()
                .flatten()
                .any(|file| file.content == FileContent::Removed),
        ),
        (
            "transcript of several parts",
            seen.sessions
                .iter()
                .flatten()
                .any(|session| session.parts.len() > 1),
        ),
        (
            "project file",
            seen.project_files
                .iter()
                .flatten()
                .any(|file| matches!(file.content, FileContent::Stored(_))),
        ),
        (
            "output on another machine",
            seen.outputs
                .iter()
                .flatten()
                .any(|output| machines.contains(&output.machine)),
        ),
        (
            "run outcome",
            seen.run_histories
                .iter()
                .flatten()
                .any(|run| run.outcome.is_some()),
        ),
        ("deleted task", !seen.deleted_tasks.is_empty()),
        (
            "event of the forger in a Task's history",
            seen.histories.iter().flatten().any(|recorded| {
                recorded.id.machine == MachineId::from_uuid(Uuid::from_u128(FORGER))
            }),
        ),
        (
            "event nobody can read",
            seen.holds.iter().any(|(machine, held)| {
                *machine == MachineId::from_uuid(Uuid::from_u128(FORGER)) && *held > 3
            }),
        ),
        (
            "search hit",
            seen.searches.iter().any(|hits| !hits.is_empty()),
        ),
    ];
    found.extend(
        checks
            .into_iter()
            .filter_map(|(name, hit)| hit.then_some(name)),
    );
}

#[test]
fn events_taken_in_any_order_show_what_a_rebuild_of_the_log_shows() {
    let mut found = BTreeSet::new();
    let mut late_somewhere = false;
    for seed in 0..CASES {
        let mut rng = Rng::seeded(seed);
        let mut writers = write(&mut rng);
        trade_everything(&mut writers);
        let forged = forged(&mut rng);
        for writer in &mut writers {
            writer.store.ingest(forged.clone()).unwrap();
        }
        let machines: Vec<MachineId> = writers
            .iter()
            .map(|writer| writer.store.machine())
            .collect();
        let logs = logs(&writers, &forged);

        // What the Machines that wrote it show is what a rebuild shows, and
        // the same on all of them.
        let expected = snapshot(&writers[0].store.reader().unwrap(), &machines);
        reached(&expected, &machines, &mut found);
        for (n, writer) in writers.iter_mut().enumerate() {
            let shown = snapshot(&writer.store.reader().unwrap(), &machines);
            writer.store.rebuild_projections().unwrap();
            let rebuilt = snapshot(&writer.store.reader().unwrap(), &machines);
            assert_same(
                &format!("seed {seed}: Machine {n} differs from its rebuild"),
                &shown,
                &rebuilt,
            );
            assert_same(
                &format!("seed {seed}: Machine {n} differs from Machine 0"),
                &rebuilt,
                &expected,
            );
        }

        // In the log's own order, every event goes on top.
        let in_order = arrival(&logs, None);
        let (_directory, ordered, rebuilt) = take(&in_order, usize::MAX);
        assert_eq!(rebuilt, 0, "seed {seed}: events in log order were rebuilt");
        assert_same(
            &format!("seed {seed}: log order"),
            &snapshot(&ordered.reader().unwrap(), &machines),
            &expected,
        );

        for size in [1, 3, usize::MAX].into_iter().cycle().take(ARRIVALS) {
            let events = arrival(&logs, Some(&mut rng));
            let (_directory, mut store, rebuilt) = take(&events, size);
            late_somewhere |= rebuilt > 0;
            let shown = snapshot(&store.reader().unwrap(), &machines);
            store.rebuild_projections().unwrap();
            let replayed = snapshot(&store.reader().unwrap(), &machines);
            assert_same(
                &format!("seed {seed}, batches of {size}: differs from its rebuild"),
                &shown,
                &replayed,
            );
            assert_same(
                &format!("seed {seed}, batches of {size}: differs from the Machines'"),
                &shown,
                &expected,
            );
        }
    }
    assert!(
        late_somewhere,
        "no arrival order ever sorted an event before one already applied"
    );
    let wanted = BTreeSet::from([
        "a task's own folders",
        "deleted task",
        "event nobody can read",
        "event of the forger in a Task's history",
        "folder a Machine hasn't mapped",
        "folder on a Machine that mapped it",
        "output on another machine",
        "project file",
        "removed scratch file",
        "run outcome",
        "search hit",
        "stored scratch file",
        "too large scratch file",
        "transcript of several parts",
    ]);
    assert_eq!(found, wanted, "the generated logs miss something");
}
