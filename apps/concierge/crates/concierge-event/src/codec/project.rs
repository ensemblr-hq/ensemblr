//! A Project's events and the Project itself, as the log writes them down.

use std::path::PathBuf;

use concierge_core::{FolderMode, Project, ProjectId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Corrupt, StoredConnectorChoices, StoredEnsemblrProject, StoredFolderMode, folder_paths,
    to_folder, to_folders, to_mapped_path, to_name,
};
use crate::event::ProjectEvent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredProjectEvent {
    Created {
        project: StoredProject,
    },
    Renamed {
        project: Uuid,
        name: String,
    },
    FolderAttached {
        project: Uuid,
        folder: PathBuf,
        /// Absent from a Folder attached read and write, and from every
        /// Folder attached before Folders could be read only.
        #[serde(default, skip_serializing_if = "StoredFolderMode::is_read_and_write")]
        mode: StoredFolderMode,
    },
    FolderDetached {
        project: Uuid,
        folder: PathBuf,
    },
    FolderModeChanged {
        project: Uuid,
        /// The Folder as attached.
        folder: PathBuf,
        mode: StoredFolderMode,
    },
    Placed {
        project: Uuid,
        rank: i64,
    },
    Deleted {
        project: Uuid,
    },
    ConnectorsChanged {
        project: Uuid,
        #[serde(default)]
        choices: StoredConnectorChoices,
    },
    FolderMapped {
        project: Uuid,
        /// The Folder as attached.
        folder: PathBuf,
        /// Where it is on the Machine that wrote the event, `null` to
        /// forget the mapping.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    EnsemblrProjectsSet {
        project: Uuid,
        #[serde(default)]
        projects: Vec<StoredEnsemblrProject>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredProject {
    pub id: Uuid,
    pub name: String,
    pub folders: Vec<PathBuf>,
    /// Those of `folders` that are read only (ADR 0093). A list beside
    /// `folders` rather than a mode in it, so a Concierge from before reads
    /// the Folders as it always did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<PathBuf>,
    /// The Ensemblr Projects its Tasks reach. Absent from a Project with
    /// none, and from every Project recorded before they could be linked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensemblr_projects: Vec<StoredEnsemblrProject>,
}

impl StoredProjectEvent {
    pub(super) fn from_event(event: &ProjectEvent) -> Self {
        match event {
            ProjectEvent::Created(project) => Self::Created {
                project: StoredProject::from_project(project),
            },
            ProjectEvent::Renamed { project, name } => Self::Renamed {
                project: project.uuid(),
                name: name.as_str().to_owned(),
            },
            ProjectEvent::FolderAttached {
                project,
                folder,
                mode,
            } => Self::FolderAttached {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            ProjectEvent::FolderModeChanged {
                project,
                folder,
                mode,
            } => Self::FolderModeChanged {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            ProjectEvent::FolderDetached { project, folder } => Self::FolderDetached {
                project: project.uuid(),
                folder: folder.path().to_owned(),
            },
            ProjectEvent::Placed { project, rank } => Self::Placed {
                project: project.uuid(),
                rank: *rank,
            },
            ProjectEvent::Deleted { project } => Self::Deleted {
                project: project.uuid(),
            },
            ProjectEvent::ConnectorsChanged { project, choices } => Self::ConnectorsChanged {
                project: project.uuid(),
                choices: StoredConnectorChoices::from_choices(choices),
            },
            ProjectEvent::FolderMapped {
                project,
                folder,
                path,
            } => Self::FolderMapped {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                path: path.as_ref().map(|path| path.path().to_owned()),
            },
            ProjectEvent::EnsemblrProjectsSet { project, projects } => Self::EnsemblrProjectsSet {
                project: project.uuid(),
                projects: StoredEnsemblrProject::from_list(projects),
            },
        }
    }

    pub(super) fn to_event(&self) -> Result<Option<ProjectEvent>, Corrupt> {
        let project = |id: &Uuid| ProjectId::from_uuid(*id);
        match self {
            Self::Created { project } => project.to_project().map(ProjectEvent::Created),
            Self::Renamed { project: id, name } => {
                to_name(name).map(|name| ProjectEvent::Renamed {
                    project: project(id),
                    name,
                })
            }
            Self::FolderAttached {
                project: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderAttached {
                project: project(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderModeChanged {
                project: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderModeChanged {
                project: project(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderDetached {
                project: id,
                folder,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderDetached {
                project: project(id),
                folder,
            }),
            Self::Placed { project: id, rank } => Ok(ProjectEvent::Placed {
                project: project(id),
                rank: *rank,
            }),
            Self::Deleted { project: id } => Ok(ProjectEvent::Deleted {
                project: project(id),
            }),
            Self::ConnectorsChanged {
                project: id,
                choices,
            } => Ok(ProjectEvent::ConnectorsChanged {
                project: project(id),
                choices: choices.to_choices(),
            }),
            Self::FolderMapped {
                project: id,
                folder,
                path,
            } => Ok(ProjectEvent::FolderMapped {
                project: project(id),
                folder: to_folder(folder)?,
                path: to_mapped_path(path.as_deref())?,
            }),
            Self::EnsemblrProjectsSet {
                project: id,
                projects,
            } => StoredEnsemblrProject::to_list(projects).map(|projects| {
                ProjectEvent::EnsemblrProjectsSet {
                    project: project(id),
                    projects,
                }
            }),
            Self::Unknown => return Ok(None),
        }
        .map(Some)
    }
}

impl StoredProject {
    fn from_project(project: &Project) -> Self {
        Self {
            id: project.id().uuid(),
            name: project.name().as_str().to_owned(),
            folders: folder_paths(project.folders()),
            read_only: folder_paths(project.read_only_folders()),
            ensemblr_projects: StoredEnsemblrProject::from_list(project.ensemblr_projects()),
        }
    }

    pub fn to_project(&self) -> Result<Project, Corrupt> {
        let project = Project::new(ProjectId::from_uuid(self.id), to_name(&self.name)?)
            .with_ensemblr_projects(StoredEnsemblrProject::to_list(&self.ensemblr_projects)?);
        let project = to_folders(&self.folders)?
            .into_iter()
            .fold(project, Project::with_folder);
        Ok(to_folders(&self.read_only)?
            .into_iter()
            .fold(project, |project, folder| {
                project.with_folder_mode(folder, FolderMode::ReadOnly)
            }))
    }
}
