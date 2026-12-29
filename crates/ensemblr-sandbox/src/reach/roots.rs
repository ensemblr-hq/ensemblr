//! The directories a Task reaches whole, and what each is to it.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;

use super::{Builder, Reach, unlinked};
use crate::config::Config;
use crate::places::Places;

/// A directory a Task reaches whole, and what it is to the Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// What it is.
    pub kind: RootKind,
    /// Where it is, as the daemon knows it.
    pub path: PathBuf,
}

impl Root {
    /// The root that `path` is to a Task as `kind`.
    pub(super) fn new(kind: RootKind, path: &Path) -> Self {
        Self {
            kind,
            path: path.to_owned(),
        }
    }
}

/// What a [`Root`] is to the Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootKind {
    /// Its Scratch.
    Scratch,
    /// Its Project's directory.
    Project,
    /// One of its Folders, its Project's or its own.
    Folder,
    /// The home directory.
    Home,
}

/// The directories a Task in `places` writes whole at `level`: the Scratch,
/// the Project directory and, from Folder access, the Folders. Home access
/// writes the home directory too, which the builder shows on its own.
pub(super) fn workspace_roots(
    level: AccessLevel,
    places: &Places,
) -> impl Iterator<Item = PathBuf> {
    Reach::roots(level, places)
        .into_iter()
        .filter(|root| root.kind != RootKind::Home)
        .map(|root| root.path)
}

impl Builder {
    /// Whether the sandbox shows `path`, a root of the Task in `places`.
    ///
    /// The daemon hands each over without links, so a Scratch or a Project
    /// directory that is a link, or leads through one, was swapped since: it
    /// is left out rather than followed. A Folder's link is followed, unless
    /// it leads into what is hidden ([`Builder::leads_into_hidden`]); the
    /// daemon refuses to start with one that changed since it was attached.
    pub(super) fn follows_root(&self, path: &Path, places: &Places) -> bool {
        if places.folders.iter().any(|folder| folder == path) {
            !self.leads_into_hidden(path, places)
        } else {
            unlinked(path)
        }
    }

    /// Whether the sandbox shows `path`, which an MCP server's exception
    /// names, to the Task in `places`: not where a link leads into what is
    /// hidden ([`Builder::leads_into_hidden`]) or into a startup place
    /// ([`Builder::leads_into_startup`]).
    pub(super) fn follows_exception(&self, path: &Path, places: &Places) -> bool {
        !self.leads_into_hidden(path, places) && !self.leads_into_startup(path)
    }

    /// The directories the Task in `places` writes whole at `level`, but the
    /// home directory Home access writes, links resolved and those that
    /// exist: its workspace, the `write` paths of the MCP servers' exceptions
    /// in `config` and the homes of the Task's Harness
    /// ([`Builder::written_homes`]), such as `CLAUDE_CONFIG_DIR=~/.config` or
    /// a `~/.claude` linked there. One the sandbox doesn't follow is left
    /// out, since the Task writes nothing there.
    pub(super) fn written_roots(
        &self,
        level: AccessLevel,
        places: &Places,
        config: &Config,
    ) -> Vec<PathBuf> {
        let workspace =
            workspace_roots(level, places).filter(|path| self.follows_root(path, places));
        let excepted = config
            .servers
            .iter()
            .flat_map(|server| server.write.iter().cloned())
            .filter(|path| self.follows_exception(path, places));
        workspace
            .chain(excepted)
            .chain(self.written_homes(places))
            .filter_map(|root| fs::canonicalize(root).ok())
            .collect()
    }
}
