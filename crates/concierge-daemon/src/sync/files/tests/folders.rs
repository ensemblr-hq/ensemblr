//! Mapping a Folder to a path on this Machine, and the Outputs that live on
//! another one (ADR 0076).

use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Output, OutputChange, Project,
    ProjectId, Task, TaskId,
};
use concierge_event::{Event, ProjectEvent, TaskActivity};
use concierge_protocol::{FailureKind, FolderTarget, ProjectInfo};
use uuid::Uuid;

use super::support::{Machine, Server, chat, project, write};
use crate::sync::files::unmapped_folders;
use crate::sync::machine_name;

/// A directory that exists, resolved.
fn directory(machine: &Machine, name: &str) -> PathBuf {
    let path = machine.shared.layout.data().join("elsewhere").join(name);
    fs::create_dir_all(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

async fn info(machine: &Machine, id: ProjectId) -> ProjectInfo {
    machine
        .registry
        .projects()
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == id)
        .unwrap()
}

/// The Outputs of the Task `id` as the Machine lists them: path, and the
/// name of the Machine a file is only on.
async fn listed(machine: &Machine, id: TaskId) -> Vec<(PathBuf, Option<String>)> {
    let mut outputs = machine.registry.outputs(id).await.unwrap();
    outputs.sort_by(|a, b| a.path.cmp(&b.path));
    outputs
        .into_iter()
        .map(|output| (output.path, output.elsewhere))
        .collect()
}

async fn task_of(machine: &Machine, task: &Task) -> Task {
    let id = task.id();
    machine
        .shared
        .store
        .read(move |reader| reader.task(id))
        .await
        .unwrap()
        .unwrap()
        .task
}

async fn places_of(machine: &Machine, task: &Task) -> Vec<concierge_protocol::FolderPlace> {
    machine
        .registry
        .list(false)
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == task.id())
        .unwrap()
        .places
}

/// Two Machines; the Laptop made a Task that attached a Folder of its own.
async fn laptop_attached(n: u128) -> (Server, Machine, Machine, Task, PathBuf) {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let taxes = directory(&laptop, "Taxes");
    let task = chat(n).with_folder(Folder::new(&taxes).unwrap());
    laptop.make(&task, None).await;
    studio.take_from(&laptop).await;
    (server, laptop, studio, task, taxes)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_attached_is_unmapped_until_this_machine_maps_it() {
    let (_server, laptop, studio, task, taxes) = laptop_attached(30).await;

    assert!(
        unmapped_folders(&laptop.shared, &task_of(&laptop, &task).await)
            .await
            .unwrap()
            .is_empty(),
        "the Machine that attached it has it"
    );
    let unmapped = unmapped_folders(&studio.shared, &task_of(&studio, &task).await)
        .await
        .unwrap();
    assert_eq!(unmapped, vec![taxes.clone()]);
    let places = places_of(&studio, &task).await;
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].folder, taxes);
    assert_eq!(places[0].here, None);
    assert_eq!(
        places[0].attached_on,
        Some(machine_name(&studio.shared, laptop.id()))
    );

    let mine = directory(&studio, "My Taxes");
    studio
        .registry
        .map_folder(FolderTarget::Task { id: task.id() }, &taxes, Some(&mine))
        .await
        .unwrap();

    assert_eq!(
        unmapped_folders(&studio.shared, &task_of(&studio, &task).await)
            .await
            .unwrap(),
        Vec::<PathBuf>::new()
    );
    assert_eq!(places_of(&studio, &task).await[0].here, Some(mine));
    // Another Machine's mapping is its own: the Laptop still has it where it was.
    laptop.take_from(&studio).await;
    assert_eq!(places_of(&laptop, &task).await[0].here, Some(taxes.clone()));

    studio
        .registry
        .map_folder(FolderTarget::Task { id: task.id() }, &taxes, None)
        .await
        .unwrap();
    assert_eq!(
        unmapped_folders(&studio.shared, &task_of(&studio, &task).await)
            .await
            .unwrap(),
        vec![taxes]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_that_isnt_a_directory_or_a_folder_that_isnt_attached_is_refused() {
    let (_server, _laptop, studio, task, taxes) = laptop_attached(31).await;
    let target = FolderTarget::Task { id: task.id() };

    let missing = studio
        .registry
        .map_folder(target, &taxes, Some(Path::new("/no/such/directory")))
        .await
        .unwrap_err();
    let relative = studio
        .registry
        .map_folder(target, &taxes, Some(Path::new("relative/path")))
        .await
        .unwrap_err();
    let unattached = studio
        .registry
        .map_folder(
            target,
            Path::new("/never/attached"),
            Some(&directory(&studio, "x")),
        )
        .await
        .unwrap_err();

    for failure in [missing, relative, unattached] {
        assert_eq!(
            failure.kind,
            FailureKind::InvalidRequest,
            "{}",
            failure.message
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_cant_reach_folders_has_none_to_map() {
    let server = Server::start().await;
    let studio = Machine::start(&server, "Studio").await;
    let sandboxed = Task::new(
        TaskId::from_uuid(Uuid::from_u128(33)),
        ClaudeSessionId::from_uuid(Uuid::from_u128(34)),
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Ask,
    )
    .with_folder(Folder::new("/Users/bob/Taxes").unwrap());

    let unmapped = unmapped_folders(&studio.shared, &sandboxed).await.unwrap();

    assert_eq!(unmapped, Vec::<PathBuf>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_folder_is_mapped_through_the_project_and_the_app_is_told() {
    let server = Server::start().await;
    let (laptop, studio) = (
        Machine::start(&server, "Laptop").await,
        Machine::start(&server, "Studio").await,
    );
    let bank = directory(&laptop, "Bank");
    let project: Project = project(40).with_folder(Folder::new(&bank).unwrap());
    laptop
        .append(vec![Event::Project(ProjectEvent::Created(project.clone()))])
        .await;
    studio.take_from(&laptop).await;
    assert_eq!(info(&studio, project.id()).await.places[0].here, None);

    let mine = directory(&studio, "My Bank");
    studio
        .registry
        .map_folder(
            FolderTarget::Project { id: project.id() },
            &bank,
            Some(&mine),
        )
        .await
        .unwrap();

    assert_eq!(info(&studio, project.id()).await.places[0].here, Some(mine));
    assert_eq!(info(&laptop, project.id()).await.places[0].here, Some(bank));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_output_another_machine_recorded_is_listed_where_this_machine_has_it_or_on_the_machine_that_has_it()
 {
    let (_server, laptop, studio, task, taxes) = laptop_attached(34).await;
    let in_scratch = laptop.write(task.id(), "report.md", "# Report");
    let in_folder = taxes.join("w2.txt");
    write(&in_folder, "w2");
    let elsewhere = laptop.shared.layout.data().join("downloads").join("x.zip");
    write(&elsewhere, "zip");
    let record = |path: &Path| {
        Event::Activity(TaskActivity::OutputRecorded {
            task: task.id(),
            output: Output::new(path, OutputChange::Created).unwrap(),
        })
    };
    laptop
        .append(vec![
            record(&in_scratch),
            record(&in_folder),
            record(&elsewhere),
        ])
        .await;
    studio.take_from(&laptop).await;
    // The Scratch's files come down; the Folder isn't mapped yet.
    studio.write(task.id(), "report.md", "# Report");
    let name = machine_name(&studio.shared, laptop.id());

    let before = listed(&studio, task.id()).await;

    assert!(
        before.contains(&(studio.scratch(task.id()).join("report.md"), None)),
        "{before:?}"
    );
    assert!(
        before.contains(&(in_folder.clone(), Some(name.clone()))),
        "{before:?}"
    );
    assert!(
        before.contains(&(elsewhere.clone(), Some(name.clone()))),
        "{before:?}"
    );
    // The Laptop lists its own as they are.
    let own = listed(&laptop, task.id()).await;
    assert!(
        own.iter().all(|(_, elsewhere)| elsewhere.is_none()),
        "{own:?}"
    );

    let mine = directory(&studio, "My Taxes");
    write(&mine.join("w2.txt"), "w2");
    studio
        .registry
        .map_folder(FolderTarget::Task { id: task.id() }, &taxes, Some(&mine))
        .await
        .unwrap();
    let after = listed(&studio, task.id()).await;
    assert!(after.contains(&(mine.join("w2.txt"), None)), "{after:?}");
    assert!(after.contains(&(elsewhere, Some(name))), "{after:?}");
}
