//! Linked Ensemblr Projects in the projections: a Project's and a Task's
//! own follow the log, each set replacing the last, and survive a rebuild.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{project, project_id, store, task, task_id};
use concierge_core::{EnsemblrProject, Project, Task};
use concierge_event::{Event, ProjectEvent, TaskEvent};
use concierge_store::Store;

fn linked(id: &str, name: &str) -> EnsemblrProject {
    EnsemblrProject::new(id, name).unwrap()
}

fn project_of(store: &Store) -> Project {
    store
        .reader()
        .unwrap()
        .project(project_id(1))
        .unwrap()
        .unwrap()
}

fn task_of(store: &Store) -> Task {
    store
        .reader()
        .unwrap()
        .task(task_id(1))
        .unwrap()
        .unwrap()
        .task
}

#[test]
fn a_projects_links_follow_the_log_and_survive_a_rebuild() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Photos"))),
            Event::Project(ProjectEvent::EnsemblrProjectsSet {
                project: project_id(1),
                projects: vec![linked("web", "Website"), linked("api", "API")],
            }),
            Event::Project(ProjectEvent::EnsemblrProjectsSet {
                project: project_id(1),
                projects: vec![linked("api", "API")],
            }),
        ])
        .unwrap();
    assert_eq!(
        project_of(&store).ensemblr_projects(),
        [linked("api", "API")]
    );

    store.rebuild_projections().unwrap();

    assert_eq!(
        project_of(&store).ensemblr_projects(),
        [linked("api", "API")]
    );
}

#[test]
fn a_tasks_own_links_follow_the_log_and_an_empty_set_clears_them() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::EnsemblrProjectsSet {
                task: task_id(1),
                projects: vec![linked("app", "App")],
            }),
        ])
        .unwrap();
    assert_eq!(
        task_of(&store).own_ensemblr_projects(),
        [linked("app", "App")]
    );

    store
        .append(Event::Task(TaskEvent::EnsemblrProjectsSet {
            task: task_id(1),
            projects: Vec::new(),
        }))
        .unwrap();
    store.rebuild_projections().unwrap();

    assert_eq!(task_of(&store).own_ensemblr_projects(), []);
}

#[test]
fn upgrading_replays_project_and_task_links_skipped_by_fold_version_23() {
    let (directory, mut store, clock) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Photos"))),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Project(ProjectEvent::EnsemblrProjectsSet {
                project: project_id(1),
                projects: vec![linked("web", "Website")],
            }),
            Event::Task(TaskEvent::EnsemblrProjectsSet {
                task: task_id(1),
                projects: vec![linked("app", "App")],
            }),
        ])
        .unwrap();
    drop(store);

    // Version 23 retained unfamiliar events but left these fields out of its projections.
    let path = directory.path().join("concierge.db");
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "UPDATE projects SET record = json_remove(record, '$.ensemblr_projects');
             UPDATE tasks SET record = json_remove(record, '$.ensemblr_projects');
             UPDATE meta SET value = '23' WHERE key = 'projections';",
        )
        .unwrap();
    drop(connection);

    let reopened = Store::open_with_clock(path, clock).unwrap();

    assert_eq!(
        project_of(&reopened).ensemblr_projects(),
        [linked("web", "Website")]
    );
    assert_eq!(
        task_of(&reopened).own_ensemblr_projects(),
        [linked("app", "App")]
    );
}
