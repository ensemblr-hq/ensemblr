//! Where this Machine has the Folders of a Project or a Task (ADR 0076).
//!
//! A Folder is known by the path it was attached with. The Machine that
//! attached it has it there; any other maps it to a path of its own. A turn
//! runs with the Folders this Machine has and leaves the others out.

use std::path::{Path, PathBuf};

use concierge_core::{Folder, MachineId, ProjectId, Task, TaskId};
use concierge_protocol::{FolderPlace as Place, TaskInfo};
use concierge_store::{FolderPlace as Stored, Reader, StoreError, Thing};

use crate::registry::Shared;
use crate::store::StoreFailure;
use crate::sync::{machine_name, stream_in};

/// A Folder, and where this Machine has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placed {
    /// The Folder as it was attached: a path on the Machine that attached
    /// it.
    pub(crate) attached: Folder,
    /// The Machine that attached it.
    pub(crate) attached_on: MachineId,
    /// Where this Machine has it, or `None` when it hasn't mapped it.
    pub(crate) here: Option<Folder>,
}

/// The Folders a Task reaches, its Project's first and then its own, each
/// with where this Machine has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FolderMap(Vec<Placed>);

impl FolderMap {
    /// A map of the Folders of a Project, which has no Task. Where this
    /// Machine has each is what the stream of the Project's Account mapped
    /// (ADR 0097), or `local`'s for a Project on This Machine only.
    pub(crate) fn of_project(
        reader: &Reader,
        local: MachineId,
        project: ProjectId,
    ) -> Result<Self, StoreError> {
        let machine = stream_in(reader, &Thing::Project(project), local)?;
        Ok(Self::merged(
            reader.project_folder_places(project, machine)?,
            Vec::new(),
        ))
    }

    /// A map of the Folders of `task`: its Project's as the Project's
    /// stream mapped them, and its own as the Task's stream did. The two
    /// differ for a new Task in a Project, which stays on This Machine only
    /// until its first message (ADR 0097).
    pub(crate) fn of_task(
        reader: &Reader,
        local: MachineId,
        task: &Task,
    ) -> Result<Self, StoreError> {
        let own = if task.own_folders().is_empty() {
            None
        } else {
            let machine = stream_in(reader, &Thing::Task(task.id()), local)?;
            Some((task.id(), machine))
        };
        Self::read(reader, local, task.project(), own)
    }

    /// The Folders of the Project `project` and of the Task `own` names with
    /// the stream that mapped them, either of which may be none, as `reader`
    /// has them and `local`, this Machine, finds them. Returns the map.
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't be read.
    fn read(
        reader: &Reader,
        local: MachineId,
        project: Option<ProjectId>,
        own: Option<(TaskId, MachineId)>,
    ) -> Result<Self, StoreError> {
        let project = match project {
            Some(project) => {
                let machine = stream_in(reader, &Thing::Project(project), local)?;
                reader.project_folder_places(project, machine)?
            }
            None => Vec::new(),
        };
        let own = match own {
            Some((task, machine)) => reader.task_folder_places(task, machine)?,
            None => Vec::new(),
        };
        Ok(Self::merged(project, own))
    }

    /// The Folders of a Project and of a Task, a Folder both attached
    /// once, in the Project's place. The Project's entry wins unless this
    /// Machine has no place for it and has one for the Task's.
    pub(crate) fn merged(project: Vec<Stored>, own: Vec<Stored>) -> Self {
        let mut folders: Vec<Placed> = Vec::new();
        for place in project.into_iter().chain(own) {
            let placed = Placed {
                attached: place.folder,
                attached_on: place.attached_on,
                here: place.path,
            };
            match folders
                .iter_mut()
                .find(|kept| kept.attached == placed.attached)
            {
                Some(kept) if kept.here.is_none() && placed.here.is_some() => *kept = placed,
                Some(_) => {}
                None => folders.push(placed),
            }
        }
        Self(folders)
    }

    /// A map in which `machine` attached every one of `folders` itself, so
    /// each is here: how it was before Machines shared Folders. For tests.
    #[cfg(test)]
    pub(crate) fn all_here<'a>(
        machine: MachineId,
        folders: impl IntoIterator<Item = &'a Folder>,
    ) -> Self {
        Self(
            folders
                .into_iter()
                .map(|folder| Placed {
                    attached: folder.clone(),
                    attached_on: machine,
                    here: Some(folder.clone()),
                })
                .collect(),
        )
    }

    /// A map of exactly `placed`. For tests.
    #[cfg(test)]
    pub(crate) fn from_placed(placed: Vec<Placed>) -> Self {
        Self(placed)
    }

    /// Where this Machine has `folder`, as it was attached, or `None` when
    /// it hasn't mapped it.
    pub(crate) fn here(&self, folder: &Folder) -> Option<&Path> {
        self.0
            .iter()
            .find(|placed| placed.attached == *folder)
            .and_then(|placed| placed.here.as_ref())
            .map(Folder::path)
    }

    /// Every Folder, as attached, with where it is here.
    pub(crate) fn placed(&self) -> &[Placed] {
        &self.0
    }

    /// The Folders as attached that this Machine hasn't mapped.
    pub(crate) fn unmapped(&self) -> Vec<PathBuf> {
        self.0
            .iter()
            .filter(|placed| placed.here.is_none())
            .map(|placed| placed.attached.path().to_owned())
            .collect()
    }

    /// The map as clients see it. `this` is this Machine, and `name` says
    /// what the Account calls another.
    pub(crate) fn places(&self, this: MachineId, name: impl Fn(MachineId) -> String) -> Vec<Place> {
        self.0
            .iter()
            .map(|placed| Place {
                folder: placed.attached.path().to_owned(),
                here: placed.here.as_ref().map(|here| here.path().to_owned()),
                attached_on: (placed.attached_on != this).then(|| name(placed.attached_on)),
            })
            .collect()
    }
}

/// The Folders of `task` as clients see them, read at once on the calling
/// thread: for the Task's actor, which has no way to wait for the store
/// while it publishes what changed. Empty for a Task with no Folders, which
/// reads nothing, and for one the store can't be read for, which is
/// logged.
pub(crate) fn task_places_now(shared: &Shared, task: &Task) -> Vec<Place> {
    if task.project().is_none() && task.own_folders().is_empty() {
        return Vec::new();
    }
    let local = shared.store.machine();
    let machine = shared.store.stream_of(&Thing::Task(task.id()));
    let task_copy = task.clone();
    let read = shared
        .store
        .read_now(move |reader| FolderMap::of_task(reader, local, &task_copy));
    match read {
        Ok(map) => map.places(machine, |other| machine_name(shared, other)),
        Err(error) => {
            tracing::warn!(task = %task.id(), %error, "couldn't read where the Task's Folders are");
            Vec::new()
        }
    }
}

/// `infos` with where this Machine has each Task's Folders, as `shared`'s
/// store says. Returns them.
pub(crate) async fn with_task_places(shared: &Shared, infos: Vec<TaskInfo>) -> Vec<TaskInfo> {
    let local = shared.store.machine();
    let wanted: Vec<_> = infos
        .iter()
        .map(|info| (info.id, info.project, !info.folders.is_empty()))
        .collect();
    let read = shared
        .store
        .read(move |reader| {
            wanted
                .into_iter()
                .map(|(task, project, own)| {
                    let this = stream_in(reader, &Thing::Task(task), local)?;
                    let map = FolderMap::read(reader, local, project, own.then_some((task, this)))?;
                    Ok((this, map))
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .await;
    let maps = match read {
        Ok(maps) => maps,
        Err(error) => {
            tracing::warn!(%error, "couldn't read where the Tasks' Folders are");
            return infos;
        }
    };
    infos
        .into_iter()
        .zip(maps)
        .map(|(info, (machine, map))| TaskInfo {
            places: map.places(machine, |other| machine_name(shared, other)),
            ..info
        })
        .collect()
}

/// The Folders of `project` as clients see them.
pub(crate) async fn project_places(
    shared: &Shared,
    project: ProjectId,
) -> Result<Vec<Place>, StoreFailure> {
    let local = shared.store.machine();
    let machine = shared.store.stream_of(&Thing::Project(project));
    let map = shared
        .store
        .read(move |reader| FolderMap::of_project(reader, local, project))
        .await?;
    Ok(map.places(machine, |other| machine_name(shared, other)))
}

#[cfg(test)]
mod tests {
    use concierge_core::{Folder, MachineId};
    use concierge_store::FolderPlace as Stored;
    use uuid::Uuid;

    use super::FolderMap;

    const HERE: MachineId = MachineId::from_uuid(Uuid::from_u128(1));
    const THERE: MachineId = MachineId::from_uuid(Uuid::from_u128(2));

    fn folder(path: &str) -> Folder {
        Folder::new(path).unwrap()
    }

    fn stored(path: &str, attached_on: MachineId, here: Option<&str>) -> Stored {
        Stored {
            folder: folder(path),
            attached_on,
            path: here.map(folder),
        }
    }

    #[test]
    fn a_folder_this_machine_attached_is_where_it_was_attached() {
        let map = FolderMap::merged(
            vec![stored("/home/ada/Taxes", HERE, Some("/home/ada/Taxes"))],
            vec![],
        );

        assert_eq!(
            map.here(&folder("/home/ada/Taxes")),
            Some(std::path::Path::new("/home/ada/Taxes"))
        );
        assert_eq!(map.unmapped(), Vec::<std::path::PathBuf>::new());
    }

    #[test]
    fn a_folder_another_machine_attached_is_unmapped_until_this_one_maps_it() {
        let map = FolderMap::merged(
            vec![
                stored("/Users/bob/Taxes", THERE, None),
                stored("/Users/bob/Bank", THERE, Some("/home/ada/Bank")),
            ],
            vec![],
        );

        assert_eq!(map.here(&folder("/Users/bob/Taxes")), None);
        assert_eq!(
            map.here(&folder("/Users/bob/Bank")),
            Some(std::path::Path::new("/home/ada/Bank"))
        );
        assert_eq!(
            map.unmapped(),
            vec![std::path::PathBuf::from("/Users/bob/Taxes")]
        );
    }

    #[test]
    fn a_folder_both_the_project_and_the_task_attached_is_listed_once_with_the_projects_first() {
        let map = FolderMap::merged(
            vec![stored("/a", HERE, Some("/a"))],
            vec![
                stored("/b", HERE, Some("/b")),
                stored("/a", HERE, Some("/a")),
            ],
        );

        let attached: Vec<_> = map
            .placed()
            .iter()
            .map(|placed| placed.attached.path())
            .collect();
        assert_eq!(
            attached,
            vec![std::path::Path::new("/a"), std::path::Path::new("/b")]
        );
    }

    #[test]
    fn mapped_task_folder_fills_only_an_unmapped_project_slot() {
        for (projects, tasks, attached_on, here) in [
            (Some("/p"), Some("/t"), HERE, Some("/p")),
            (Some("/p"), None, HERE, Some("/p")),
            (None, Some("/t"), THERE, Some("/t")),
            (None, None, HERE, None),
        ] {
            let map = FolderMap::merged(
                vec![stored("/a", HERE, projects), stored("/b", HERE, Some("/b"))],
                vec![stored("/c", HERE, Some("/c")), stored("/a", THERE, tasks)],
            );

            let placed = map.placed();
            let attached: Vec<_> = placed.iter().map(|placed| placed.attached.path()).collect();
            assert_eq!(attached, ["/a", "/b", "/c"].map(std::path::Path::new));
            assert_eq!(placed[0].attached_on, attached_on);
            assert_eq!(placed[0].here, here.map(folder));
        }
    }

    #[test]
    fn clients_are_told_which_machine_an_unmapped_folder_was_attached_on() {
        let map = FolderMap::merged(
            vec![
                stored("/a", HERE, Some("/a")),
                stored("/Users/bob/Taxes", THERE, None),
            ],
            vec![],
        );

        let places = map.places(HERE, |_| "Studio".to_owned());

        assert_eq!(places[0].attached_on, None);
        assert_eq!(places[0].here.as_deref(), Some(std::path::Path::new("/a")));
        assert_eq!(places[1].attached_on.as_deref(), Some("Studio"));
        assert_eq!(places[1].here, None);
    }
}
