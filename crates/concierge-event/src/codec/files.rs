//! The files a Machine stored on the Sync server, as the log writes them
//! down.

use std::path::{Component, Path, PathBuf};

use concierge_core::{ProjectId, SessionId, TaskId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Corrupt, corrupt};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::blob::{BlobHash, BlobRef, BlobSeal};
use crate::event::{FileContent, FilesEvent, ProjectFile, ProjectFileRoot, ScratchFile};

/// A change to the files on the server, as JSON: `{"group":"files",
/// "kind":"scratch_stored",...}`.
///
/// A file whose content or root a newer Concierge wrote in a way this
/// version doesn't know makes the whole event unknown, so it stays in the
/// log and changes nothing here (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredFilesEvent {
    ScratchStored {
        task: Uuid,
        files: Vec<StoredScratchFile>,
    },
    SessionStored {
        task: Uuid,
        session: Uuid,
        part: u32,
        blob: StoredBlobRef,
    },
    ProjectFileStored {
        project: Uuid,
        file: StoredProjectFile,
        content: StoredFileContent,
        /// The hash of the version the file was made from, absent for a
        /// file made new.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredScratchFile {
    /// Relative to the Task's Scratch.
    pub path: PathBuf,
    pub content: StoredFileContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredProjectFile {
    pub root: StoredProjectFileRoot,
    /// Relative to the root.
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredProjectFileRoot {
    Directory,
    Memory,
    #[serde(other)]
    Unknown,
}

/// What a stored file holds, tagged by `state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum StoredFileContent {
    Stored {
        hash: String,
        size: u64,
        /// The blob's name on the server: the hash of its encrypted bytes
        /// (ADR 0098). Absent in an event written before blobs were
        /// encrypted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// The blob's key, in standard base64.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
    },
    TooLarge {
        size: u64,
    },
    Removed,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredBlobRef {
    pub hash: String,
    pub size: u64,
    /// As in [`StoredFileContent::Stored`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

impl StoredFilesEvent {
    pub(super) fn from_event(event: &FilesEvent) -> Self {
        match event {
            FilesEvent::ScratchStored { task, files } => Self::ScratchStored {
                task: task.uuid(),
                files: files.iter().map(StoredScratchFile::from_file).collect(),
            },
            FilesEvent::SessionStored {
                task,
                session,
                part,
                blob,
            } => Self::SessionStored {
                task: task.uuid(),
                session: session.uuid(),
                part: *part,
                blob: StoredBlobRef::from_blob(blob),
            },
            FilesEvent::ProjectFileStored {
                project,
                file,
                content,
                base,
            } => Self::ProjectFileStored {
                project: project.uuid(),
                file: StoredProjectFile {
                    root: StoredProjectFileRoot::from_root(file.root),
                    path: file.path.clone(),
                },
                content: StoredFileContent::from_content(*content),
                base: base.map(|base| base.to_string()),
            },
        }
    }

    pub(super) fn to_event(&self) -> Result<Option<FilesEvent>, Corrupt> {
        Ok(Some(match self {
            Self::ScratchStored { task, files } => {
                let files = files
                    .iter()
                    .map(StoredScratchFile::to_file)
                    .collect::<Result<Option<Vec<_>>, _>>()?;
                let Some(files) = files else { return Ok(None) };
                FilesEvent::ScratchStored {
                    task: TaskId::from_uuid(*task),
                    files,
                }
            }
            Self::SessionStored {
                task,
                session,
                part,
                blob,
            } => FilesEvent::SessionStored {
                task: TaskId::from_uuid(*task),
                session: SessionId::from_uuid(*session),
                part: *part,
                blob: blob.to_blob()?,
            },
            Self::ProjectFileStored {
                project,
                file,
                content,
                base,
            } => {
                let (Some(root), Some(content)) = (file.root.to_root(), content.to_content()?)
                else {
                    return Ok(None);
                };
                let path = to_relative(&file.path)?;
                allowed_in(root, &path)?;
                FilesEvent::ProjectFileStored {
                    project: ProjectId::from_uuid(*project),
                    file: ProjectFile { root, path },
                    content,
                    base: base.as_deref().map(to_hash).transpose()?,
                }
            }
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredScratchFile {
    fn from_file(file: &ScratchFile) -> Self {
        Self {
            path: file.path.clone(),
            content: StoredFileContent::from_content(file.content),
        }
    }

    /// The file, `None` when its content is one this version doesn't know.
    fn to_file(&self) -> Result<Option<ScratchFile>, Corrupt> {
        let path = to_relative(&self.path)?;
        Ok(self
            .content
            .to_content()?
            .map(|content| ScratchFile { path, content }))
    }
}

impl StoredProjectFileRoot {
    fn from_root(root: ProjectFileRoot) -> Self {
        match root {
            ProjectFileRoot::Directory => Self::Directory,
            ProjectFileRoot::Memory => Self::Memory,
        }
    }

    fn to_root(self) -> Option<ProjectFileRoot> {
        match self {
            Self::Directory => Some(ProjectFileRoot::Directory),
            Self::Memory => Some(ProjectFileRoot::Memory),
            Self::Unknown => None,
        }
    }
}

impl StoredFileContent {
    fn from_content(content: FileContent) -> Self {
        match content {
            FileContent::Stored(blob) => {
                let (name, key) = seal_texts(blob.seal.as_ref());
                Self::Stored {
                    hash: blob.hash.to_string(),
                    size: blob.size,
                    name,
                    key,
                }
            }
            FileContent::TooLarge { size } => Self::TooLarge { size },
            FileContent::Removed => Self::Removed,
        }
    }

    /// The content, `None` for a state this version doesn't know.
    fn to_content(&self) -> Result<Option<FileContent>, Corrupt> {
        Ok(Some(match self {
            Self::Stored {
                hash,
                size,
                name,
                key,
            } => FileContent::Stored(BlobRef {
                hash: to_hash(hash)?,
                size: *size,
                seal: to_seal(name.as_deref(), key.as_deref())?,
            }),
            Self::TooLarge { size } => FileContent::TooLarge { size: *size },
            Self::Removed => FileContent::Removed,
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredBlobRef {
    fn from_blob(blob: &BlobRef) -> Self {
        let (name, key) = seal_texts(blob.seal.as_ref());
        Self {
            hash: blob.hash.to_string(),
            size: blob.size,
            name,
            key,
        }
    }

    fn to_blob(&self) -> Result<BlobRef, Corrupt> {
        Ok(BlobRef {
            hash: to_hash(&self.hash)?,
            size: self.size,
            seal: to_seal(self.name.as_deref(), self.key.as_deref())?,
        })
    }
}

fn to_hash(hash: &str) -> Result<BlobHash, Corrupt> {
    hash.parse().map_err(corrupt)
}

/// The `name` and `key` fields of `seal`.
fn seal_texts(seal: Option<&BlobSeal>) -> (Option<String>, Option<String>) {
    seal.map_or((None, None), |seal| {
        (Some(seal.name.to_string()), Some(STANDARD.encode(seal.key)))
    })
}

/// The seal the `name` and `key` fields describe, `None` unless both are
/// there: a blob without them is left out where it is read (ADR 0098).
fn to_seal(name: Option<&str>, key: Option<&str>) -> Result<Option<BlobSeal>, Corrupt> {
    let (Some(name), Some(key)) = (name, key) else {
        return Ok(None);
    };
    let key = STANDARD
        .decode(key)
        .ok()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .ok_or_else(|| Corrupt("a blob's key isn't base64 of 32 bytes".to_owned()))?;
    Ok(Some(BlobSeal {
        name: to_hash(name)?,
        key,
    }))
}

/// `path` when it stays inside the directory it is relative to: not empty,
/// made only of names, and spelled the one way its names spell it, so one
/// file never has two keys (`a//b`, `a/./b` and `a/b/` are `a/b`). A file
/// from another Machine must never land outside its directory.
fn to_relative(path: &Path) -> Result<PathBuf, Corrupt> {
    let inside = path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    let spelled: PathBuf = path.components().collect();
    if inside && spelled.as_os_str() == path.as_os_str() {
        Ok(path.to_owned())
    } else {
        Err(Corrupt(format!(
            "{} isn't a path inside its directory",
            path.display()
        )))
    }
}

/// Refuses a file `root` may not hold. Only Instructions and their conflict
/// copies sync from a Project's directory (ADR 0075): another Machine must
/// not be able to put `.mcp.json` or Claude Code's settings there, which
/// would start programs on this one. The Memory directory holds any file.
fn allowed_in(root: ProjectFileRoot, path: &Path) -> Result<(), Corrupt> {
    let allowed = match root {
        ProjectFileRoot::Memory => true,
        ProjectFileRoot::Directory => path.to_str().is_some_and(|name| {
            name == "CLAUDE.md"
                || name
                    .strip_prefix("CLAUDE.conflict-")
                    .and_then(|rest| rest.strip_suffix(".md"))
                    .is_some_and(|machine| !machine.contains('/'))
        }),
    };
    if allowed {
        Ok(())
    } else {
        Err(Corrupt(format!(
            "{} isn't a file a Project's directory syncs",
            path.display()
        )))
    }
}
