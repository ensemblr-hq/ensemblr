//! Replaying the log from empty reproduces every projection exactly.
//!
//! Each case appends random batches of events, with a clock that jumps back
//! and forth, then compares what the store shows before and after
//! rebuilding its projections from the log. A failure names its seed.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::path::PathBuf;

use common::{Rng, TestClock, folder, folder_mode, name, project_id, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Grant, MachineId, Model, Output,
    OutputChange, Project, ProjectId, Run, RunCause, RunId, RunMachines, RunOutcome, SessionId,
    Task, TaskDefinition, ThinkingLevel, Trigger, TriggerKind, WebhookSecret,
};
use concierge_event::{
    Author, AutomationEvent, Event, ProjectEvent, Recorded, TaskActivity, TaskEvent,
};
use concierge_store::{DeletedTask, Reader, RunSummary, SearchHit, Store, TaskSummary};
use uuid::Uuid;

const CASES: u64 = 200;
/// Few ids, so events keep running into the same Tasks, Projects and
/// Automations, including ones that don't exist yet.
const IDS: usize = 3;
const PATHS: [&str; 3] = ["/home/me/a", "/home/me/b", "/home/me/c"];
const WORDS: [&str; 6] = ["invoice", "garden", "report", "café", "budget", "draft"];

fn id(rng: &mut Rng) -> u128 {
    u128::try_from(rng.below(IDS)).unwrap()
}

fn automation_id(n: u128) -> AutomationId {
    AutomationId::from_uuid(Uuid::from_u128(0x300 + n))
}

fn label(rng: &mut Rng) -> &'static str {
    rng.pick(&WORDS)
}

fn path(rng: &mut Rng) -> &'static str {
    rng.pick(&PATHS)
}

fn text(rng: &mut Rng) -> String {
    let length = 1 + rng.below(5);
    (0..length)
        .map(|_| label(rng))
        .collect::<Vec<_>>()
        .join(" ")
}

fn access(rng: &mut Rng) -> Access {
    let level = *rng.pick(&[
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ]);
    Grant::ALL
        .into_iter()
        .filter(|_| rng.chance())
        .fold(Access::new(level), |access, grant| {
            access.with_grant(grant).unwrap_or(access)
        })
}

fn approval_mode(rng: &mut Rng) -> ApprovalMode {
    if rng.chance() {
        ApprovalMode::Ask
    } else {
        ApprovalMode::Auto
    }
}

/// A model half the time, Claude Code's default otherwise.
fn model(rng: &mut Rng) -> Option<Model> {
    rng.chance()
        .then(|| Model::new(*rng.pick(&["opus", "sonnet"])).unwrap())
}

/// A thinking level, or Claude Code's default half the time.
fn thinking_level(rng: &mut Rng) -> Option<ThinkingLevel> {
    rng.chance().then(|| *rng.pick(&ThinkingLevel::ALL))
}

/// The Attachments on a user's message: none half the time.
fn attachments(rng: &mut Rng) -> Vec<PathBuf> {
    let count = rng.below(3);
    (0..count)
        .map(|_| PathBuf::from(format!("{}/attachments/{}.pdf", path(rng), label(rng))))
        .collect()
}

fn project_event(rng: &mut Rng) -> ProjectEvent {
    let project = project_id(id(rng));
    match rng.below(7) {
        0 => {
            let created = Project::new(project, name(label(rng)));
            let folders = rng.below(3);
            ProjectEvent::Created(
                (0..folders)
                    .map(|_| folder(path(rng)))
                    .fold(created, Project::with_folder),
            )
        }
        1 => ProjectEvent::Renamed {
            project,
            name: name(label(rng)),
        },
        2 => ProjectEvent::FolderAttached {
            project,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        5 => ProjectEvent::FolderModeChanged {
            project,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        3 => ProjectEvent::FolderDetached {
            project,
            folder: folder(path(rng)),
        },
        4 => ProjectEvent::Placed {
            project,
            rank: i64::try_from(rng.below(100)).unwrap_or_default(),
        },
        _ => ProjectEvent::Deleted { project },
    }
}

fn task_event(rng: &mut Rng) -> TaskEvent {
    let n = id(rng);
    let task = task_id(n);
    match rng.below(16) {
        0 => {
            let created = Task::new(
                task,
                SessionId::from_uuid(Uuid::from_u128(0x200 + n)),
                access(rng),
                approval_mode(rng),
            )
            .with_model(model(rng))
            .with_thinking_level(thinking_level(rng));
            TaskEvent::Created(if rng.chance() {
                created.in_project(project_id(id(rng)))
            } else {
                created
            })
        }
        1 => TaskEvent::Renamed {
            task,
            title: name(label(rng)),
        },
        2 => TaskEvent::FolderAttached {
            task,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        14 => TaskEvent::FolderModeChanged {
            task,
            folder: folder(path(rng)),
            mode: folder_mode(rng),
        },
        3 => TaskEvent::FolderDetached {
            task,
            folder: folder(path(rng)),
        },
        4 => TaskEvent::AccessChanged {
            task,
            access: access(rng),
        },
        5 => TaskEvent::ApprovalModeChanged {
            task,
            approval_mode: approval_mode(rng),
        },
        6 => TaskEvent::ModelChanged {
            task,
            model: model(rng),
        },
        7 => TaskEvent::Archived { task },
        8 => TaskEvent::Unarchived { task },
        9 => TaskEvent::Pinned {
            task,
            rank: i64::try_from(rng.below(100)).unwrap_or_default(),
        },
        10 => TaskEvent::Unpinned { task },
        11 => TaskEvent::Placed {
            task,
            place: i64::try_from(rng.below(100)).unwrap_or_default(),
        },
        12 => TaskEvent::Deleted { task },
        13 => TaskEvent::ThinkingLevelChanged {
            task,
            level: thinking_level(rng),
        },
        _ => TaskEvent::Moved {
            task,
            project: rng.chance().then(|| project_id(id(rng))),
        },
    }
}

fn activity(rng: &mut Rng) -> TaskActivity {
    let n = id(rng);
    let task = task_id(n);
    match rng.below(4) {
        0 if rng.chance() => TaskActivity::Message {
            task,
            author: Author::User,
            text: text(rng),
            attachments: attachments(rng),
            mentions: Vec::new(),
            subagent: None,
        },
        0 => TaskActivity::Message {
            task,
            author: Author::Claude,
            text: text(rng),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        },
        1 => TaskActivity::ToolCalled {
            task,
            call: format!("call-{n}"),
            tool: "Read".to_owned(),
            input: text(rng),
            subagent: None,
        },
        2 => TaskActivity::ToolFinished {
            task,
            call: format!("call-{n}"),
            output: text(rng),
            failed: rng.chance(),
            refused: false,
            subagent: None,
        },
        _ => {
            let change = if rng.chance() {
                OutputChange::Created
            } else {
                OutputChange::Changed
            };
            TaskActivity::OutputRecorded {
                task,
                output: Output::new(format!("{}/out.md", path(rng)), change).unwrap(),
            }
        }
    }
}

fn automation_event(rng: &mut Rng) -> AutomationEvent {
    let n = id(rng);
    match rng.below(5) {
        0 => {
            let definition =
                TaskDefinition::new(text(rng), access(rng), approval_mode(rng)).unwrap();
            let trigger = if rng.chance() {
                Trigger::TerminalCommand
            } else {
                Trigger::LocalWebhook(WebhookSecret::new(format!("{:0>32}", id(rng))).unwrap())
            };
            AutomationEvent::Saved(
                Automation::new(
                    automation_id(n),
                    name(label(rng)),
                    definition,
                    trigger,
                    RunMachines::one(MachineId::from_uuid(Uuid::from_u128(0x500))),
                )
                .with_enabled(rng.chance()),
            )
        }
        1 => AutomationEvent::Deleted {
            automation: automation_id(n),
        },
        2 => AutomationEvent::Placed {
            automation: automation_id(n),
            rank: i64::try_from(rng.below(100)).unwrap_or_default(),
        },
        3 => {
            let cause = if rng.chance() {
                RunCause::RunNow
            } else {
                RunCause::Trigger(TriggerKind::TerminalCommand)
            };
            AutomationEvent::RunStarted(Run::new(
                RunId::from_uuid(Uuid::from_u128(0x400 + n)),
                automation_id(n),
                task_id(id(rng)),
                cause,
            ))
        }
        _ => AutomationEvent::RunEnded {
            run: RunId::from_uuid(Uuid::from_u128(0x400 + n)),
            outcome: *rng.pick(&[
                RunOutcome::Completed,
                RunOutcome::Failed,
                RunOutcome::Interrupted,
            ]),
        },
    }
}

fn event(rng: &mut Rng) -> Event {
    match rng.below(4) {
        0 => project_event(rng).into(),
        1 => task_event(rng).into(),
        2 => activity(rng).into(),
        _ => automation_event(rng).into(),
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
    runs: Vec<Vec<Run>>,
    run_histories: Vec<Vec<RunSummary>>,
    outputs: Vec<Vec<Output>>,
    histories: Vec<Vec<Recorded>>,
    searches: Vec<Vec<SearchHit>>,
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

fn snapshot(reader: &Reader) -> Snapshot {
    let ids = 0..u128::try_from(IDS).unwrap();
    Snapshot {
        projects: reader.projects().unwrap(),
        project_ranks: reader.project_ranks().unwrap(),
        every_project: reader.every_project().unwrap(),
        tasks: reader.tasks().unwrap(),
        deleted_tasks: reader.deleted_tasks().unwrap(),
        automations: reader.automations().unwrap(),
        automation_ranks: reader.automation_ranks().unwrap(),
        runs: ids
            .clone()
            .map(|n| reader.runs(automation_id(n)).unwrap())
            .collect(),
        run_histories: ids
            .clone()
            .map(|n| reader.run_history(automation_id(n), 500).unwrap())
            .collect(),
        outputs: ids
            .clone()
            .map(|n| reader.outputs(task_id(n)).unwrap())
            .collect(),
        histories: ids.map(|n| history(reader, n)).collect(),
        searches: WORDS
            .iter()
            .map(|word| {
                let mut hits = reader.search(word, 500).unwrap();
                // Equal scores may come back in any order.
                hits.sort_by_key(|hit| hit.event);
                hits
            })
            .collect(),
    }
}

/// A store holding random batches of events for `seed`, appended while the
/// clock jumps back and forth.
fn random_store(seed: u64) -> (tempfile::TempDir, Store, TestClock) {
    let mut rng = Rng::seeded(seed);
    let directory = tempfile::tempdir().unwrap();
    let clock = TestClock::at(0);
    let mut store =
        Store::open_with_clock(directory.path().join("concierge.db"), clock.clone()).unwrap();
    for _ in 0..rng.below(25) {
        clock.set(1_700_000_000_000 + u64::try_from(rng.below(50)).unwrap());
        let size = 1 + rng.below(5);
        let batch: Vec<Event> = (0..size).map(|_| event(&mut rng)).collect();
        store.append_all(batch).unwrap();
    }
    (directory, store, clock)
}

#[test]
fn replaying_the_log_reproduces_every_projection() {
    for seed in 0..CASES {
        let (directory, mut store, clock) = random_store(seed);
        let as_appended = snapshot(&store.reader().unwrap());

        store.rebuild_projections().unwrap();
        let replayed = snapshot(&store.reader().unwrap());
        drop(store);
        let path = directory.path().join("concierge.db");
        let reopened = snapshot(
            &Store::open_with_clock(path, clock)
                .unwrap()
                .reader()
                .unwrap(),
        );

        assert_eq!(
            replayed, as_appended,
            "seed {seed}: rebuilt projections differ"
        );
        assert_eq!(reopened, as_appended, "seed {seed}: reopened store differs");
    }
}

/// The seed whose log [`the_generated_logs_reach_every_projection`]
/// checks: one that reaches every projection.
const COVERING_SEED: u64 = 192;

/// The first projection `seen` leaves empty, or `None` when it reaches
/// every one.
fn missing_projection(seen: &Snapshot) -> Option<&'static str> {
    let checks: [(&str, bool); 19] = [
        ("project", !seen.projects.is_empty()),
        (
            "read-only Project Folder",
            seen.every_project
                .iter()
                .any(|project| !project.read_only_folders().is_empty()),
        ),
        (
            "read-only Task Folder",
            seen.tasks
                .iter()
                .any(|summary| !summary.task.read_only_marks().is_empty()),
        ),
        (
            "placed project",
            seen.project_ranks.iter().any(|(_, rank)| rank.is_some()),
        ),
        (
            "deleted project",
            seen.every_project.len() > seen.projects.len(),
        ),
        ("title", seen.tasks.iter().any(|summary| summary.title.is_some())),
        ("deleted task", !seen.deleted_tasks.is_empty()),
        ("pin", seen.tasks.iter().any(|summary| summary.pinned.is_some())),
        (
            "move into a Project",
            seen.histories.iter().flatten().any(|recorded| {
                matches!(
                    &recorded.event,
                    Event::Task(TaskEvent::Moved {
                        project: Some(_),
                        ..
                    })
                )
            }),
        ),
        (
            "model",
            seen.tasks
                .iter()
                .any(|summary| summary.task.model().is_some()),
        ),
        (
            "attachment",
            seen.histories.iter().flatten().any(|recorded| matches!(
                &recorded.event,
                Event::Activity(TaskActivity::Message { attachments, .. }) if !attachments.is_empty()
            )),
        ),
        ("run", seen.runs.iter().any(|runs| !runs.is_empty())),
        (
            "run outcome",
            seen.run_histories
                .iter()
                .flatten()
                .any(|summary| summary.outcome.is_some()),
        ),
        ("output", seen.outputs.iter().any(|outputs| !outputs.is_empty())),
        ("long history", seen.histories.iter().any(|history| history.len() > 7)),
        ("search hit", seen.searches.iter().any(|hits| !hits.is_empty())),
        ("automation", !seen.automations.is_empty()),
        (
            "placed automation",
            seen.automation_ranks.iter().any(|(_, rank)| rank.is_some()),
        ),
        (
            "automation turned off",
            seen.automations
                .iter()
                .any(|automation| !automation.enabled()),
        ),
    ];
    checks
        .into_iter()
        .find_map(|(name, reached)| (!reached).then_some(name))
}

/// What a store holding 400 events of `seed` shows.
fn covering_log(seed: u64) -> Snapshot {
    let mut rng = Rng::seeded(seed);
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
    store.append_all((0..400).map(|_| event(&mut rng))).unwrap();
    snapshot(&store.reader().unwrap())
}

#[test]
fn the_generated_logs_reach_every_projection() {
    // Guards the property above against logs that leave the projections
    // empty, where two equal snapshots would prove nothing.
    let seen = covering_log(COVERING_SEED);

    assert_eq!(
        missing_projection(&seen),
        None,
        "seed {COVERING_SEED} reaches no"
    );
}

#[test]
fn stale_projections_are_rebuilt_without_changing_the_store_schema() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("concierge.db");
    drop(Store::open(&database).unwrap());
    let db = rusqlite::Connection::open(&database).unwrap();
    db.execute("UPDATE meta SET value = '0' WHERE key = 'projections'", [])
        .unwrap();
    drop(db);
    drop(Store::open(&database).unwrap());
    let db = rusqlite::Connection::open(&database).unwrap();
    let fold: String = db
        .query_row(
            "SELECT value FROM meta WHERE key = 'projections'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let schema: u32 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(fold, concierge_store::FOLD_VERSION.to_string());
    assert_eq!(schema, concierge_store::SCHEMA_VERSION);
}
