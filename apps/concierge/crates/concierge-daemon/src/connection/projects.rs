//! Answers to the requests about Projects, and to the ones that place a
//! Task or a Project in its list.

use concierge_core::FolderMode;
use concierge_protocol::{Failure, Request, Response};

use super::misrouted;
use crate::registry::Registry;

/// Answers a request about Projects.
pub(super) async fn answer_project(
    registry: &Registry,
    request: Request,
) -> Result<Response, Failure> {
    let project = match request {
        Request::ListProjects => {
            return Ok(Response::Projects {
                projects: registry.projects().await?,
            });
        }
        Request::OpenInstructions { project } => {
            return Ok(Response::Instructions {
                path: registry.open_instructions(project).await?,
            });
        }
        read @ (Request::ProjectOutputs { .. } | Request::PreviewInstructions { .. }) => {
            return answer_project_read(registry, read).await;
        }
        memory @ (Request::ProjectMemory { .. }
        | Request::ReadMemoryFile { .. }
        | Request::WriteMemoryFile { .. }
        | Request::DeleteMemoryFile { .. }) => return answer_memory(registry, memory).await,
        Request::DeleteProject { project } => {
            registry.delete_project(project).await?;
            return Ok(Response::Done);
        }
        Request::RenameProject { project, name } => registry.rename_project(project, name).await?,
        folders @ (Request::CreateProject { .. }
        | Request::AttachProjectFolder { .. }
        | Request::SetFolderMode { .. }
        | Request::DetachProjectFolder { .. }) => return answer_folders(registry, folders).await,
        order => return answer_order(registry, order).await,
    };
    Ok(Response::Project { project })
}

/// Answers a request that makes a Project with its Folders, or changes a
/// Folder of a Project or a Task: attaching, detaching, or its mode.
async fn answer_folders(registry: &Registry, request: Request) -> Result<Response, Failure> {
    let project = match request {
        Request::CreateProject {
            name,
            folders,
            read_only,
            account,
        } => {
            registry
                .create_project(name, folders, &read_only, account)
                .await?
        }
        Request::AttachProjectFolder {
            project,
            path,
            read_only,
        } => {
            registry
                .attach_project_folder(project, &path, FolderMode::read_only_if(read_only))
                .await?
        }
        Request::SetFolderMode {
            target,
            folder,
            read_only,
        } => {
            let mode = FolderMode::read_only_if(read_only);
            registry.set_folder_mode(target, &folder, mode).await?;
            return Ok(Response::Done);
        }
        Request::DetachProjectFolder { project, path } => {
            registry.detach_project_folder(project, &path).await?
        }
        other => return Err(misrouted(&other)),
    };
    Ok(Response::Project { project })
}

/// Answers a request that reads what a Project holds: its Outputs and its
/// Instructions.
async fn answer_project_read(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ProjectOutputs { project } => Response::ProjectOutputs {
            outputs: registry.project_outputs(project).await?,
        },
        Request::PreviewInstructions { project } => Response::InstructionsPreview {
            preview: registry.preview_instructions(project).await?,
        },
        other => return Err(misrouted(&other)),
    })
}

/// Answers a request about a Project's Memory: its files, one file's text,
/// and writing or deleting one (ADR 0090).
async fn answer_memory(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ProjectMemory { project } => Response::Memory {
            memory: registry.project_memory(project).await?,
        },
        Request::ReadMemoryFile { project, name } => Response::MemoryText {
            text: registry.read_memory_file(project, name).await?,
        },
        Request::WriteMemoryFile {
            project,
            name,
            text,
        } => Response::Memory {
            memory: registry.write_memory_file(project, name, text).await?,
        },
        Request::DeleteMemoryFile { project, name } => Response::Memory {
            memory: registry.delete_memory_file(project, name).await?,
        },
        other => return Err(misrouted(&other)),
    })
}

/// Answers a request that pins or unpins a Task, or places a Task or a
/// Project in its list (ADR 0028, 0030). These take their turn with each
/// other, not with the Task's other requests: placing one reads where the
/// others sit.
async fn answer_order(registry: &Registry, request: Request) -> Result<Response, Failure> {
    match request {
        Request::PinTask { task, before } => registry.pin(task, before).await?,
        Request::UnpinTask { task } => registry.unpin(task).await?,
        Request::PlaceTask {
            task,
            next_to,
            below,
        } => registry.place_task(task, next_to, below).await?,
        Request::PlaceProject { project, before } => {
            registry.place_project(project, before).await?;
        }
        other => return Err(misrouted(&other)),
    }
    Ok(Response::Done)
}
