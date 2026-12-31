//! What a read-only Folder keeps from a Task, at every level that reaches
//! Folders, and the reach Full access gets when a Task has one (ADR 0093).

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::harnesses::set_apart;
use super::{Builder, Reach, Show};
use crate::lists::CLAUDE_STATE;
use crate::network::NetworkPolicy;
use crate::places::{Places, moved};

impl Reach {
    /// Full access for a Task with read-only Folders, or `None` when it has
    /// none that exist: everything shown and writable, but those Folders,
    /// with the network open, no proxy, no exceptions and no ports
    /// forwarded. Full access acts as the user, so the sandbox keeps the
    /// rest as it is. Inside a read-only Folder, what the Task has to write
    /// stays writable ([`Builder::writable_at_full`]); a read-only Folder
    /// that is one of those, or inside one, is read-only all the same.
    pub(super) fn full(places: &Places) -> Option<Self> {
        let level = AccessLevel::FullAccess;
        let mut builder = Builder::new(&places.home);
        builder.shown.set("/", Show::Write);
        builder.editable.set("/", true);
        builder.writable_at_full(places);
        builder.read_only(level, places);
        if builder.read_only.is_empty() {
            return None;
        }
        Some(Self {
            level,
            harness: places.harness,
            home: fs::canonicalize(&places.home).unwrap_or_else(|_| places.home.clone()),
            required_read_only: builder.mandatory_state_conflict(places),
            shown: builder.shown,
            editable: builder.editable,
            exceptions: Vec::new(),
            protected: Vec::new(),
            read_only: builder.read_only,
            rooms: Vec::new(),
            listed: Vec::new(),
            muse_data: None,
            keychain_program: None,
            set_apart: set_apart(places),
            laid_over: Vec::new(),
            sealed: Vec::new(),
            network: NetworkPolicy::Open,
            connector_hosts: Vec::new(),
            ports: Vec::new(),
        })
    }
}

impl Builder {
    /// What a Task at Full access writes even inside a read-only Folder,
    /// such as a read-only home directory: the harness's state (Claude
    /// Code's `~/.claude`, `~/.claude.json`, installs and a moved home, Codex's home and
    /// the Task's own state directory, Pi's home, or Muse's configuration and
    /// the Task's data folder), the Scratch, the
    /// Project directory, the Memory and every Folder that isn't read-only.
    /// Without them the harness itself would fail, and a writable Folder
    /// would be writable at Folder access but not at Full access.
    fn writable_at_full(&mut self, places: &Places) {
        let state = self.writable_state(places);
        for path in workspace(places).chain(state).collect::<Vec<_>>() {
            self.show(&path, Show::Write);
            if let Some(real) = self.real(&path) {
                self.editable.set(real, true);
            }
        }
    }

    /// What the Task's Harness keeps and writes, there or not.
    fn writable_state(&self, places: &Places) -> Vec<PathBuf> {
        match places.harness {
            Harness::ClaudeCode => CLAUDE_STATE
                .iter()
                .map(|path| self.home.join(path))
                .chain(moved(&places.home, places.claude_home.as_deref()).map(Path::to_owned))
                .collect(),
            Harness::Codex => iter::once(self.codex_home(places))
                .chain(places.codex_state.clone())
                .collect(),
            Harness::Pi => vec![self.pi_home(places)],
            Harness::Muse => iter::once(self.muse_config(places))
                .chain(places.muse_data.clone())
                .collect(),
        }
    }

    /// Shows each read-only Folder that exists read-only, and keeps Claude
    /// Code's file tools from writing it (ADR 0093). It comes after the
    /// rules that make the home directory or a Folder around it writable,
    /// so the stricter rule wins. A writable Folder inside a read-only one
    /// keeps its own rule, the deeper one, and stays writable: the user
    /// granted it. So do the harness's state, the Scratch, the Project
    /// directory and the Memory. An MCP server's exception at or inside a
    /// read-only Folder only reads there: the Folder wins, unless the
    /// exception is in one of those kept writable inside it. Below Full
    /// access a path that isn't one of the Task's Folders, such as
    /// Ensemblr's root, counts only where the sandbox writes it already, so
    /// it can take writes away but never add to what the sandbox shows.
    /// Each that was writable is noted for [`Reach::read_only`], before any
    /// is marked, so the order they come in doesn't matter.
    pub(super) fn read_only(&mut self, level: AccessLevel, places: &Places) {
        if !level.reaches_folders() {
            self.restrict_paths(places);
            return;
        }
        let full = level == AccessLevel::FullAccess;
        let restricted: Vec<&PathBuf> = places
            .read_only
            .iter()
            .chain(&places.mandatory_read_only)
            .filter(|path| full || !self.leads_into_hidden(path, places))
            .collect();
        let found: Vec<(bool, PathBuf)> = restricted
            .into_iter()
            .filter_map(|path| Some((places.folders.contains(path), self.real(path)?)))
            .collect();
        let folders: Vec<PathBuf> = found
            .into_iter()
            .filter(|(folder, real)| full || *folder || self.shown.get(real) == Show::Write)
            .map(|(_, real)| real)
            .collect();
        self.read_only = folders
            .iter()
            .filter(|path| self.shown.get(path) == Show::Write)
            .cloned()
            .collect();
        for path in &folders {
            self.shown.set(path, Show::Read);
            self.editable.set(path, false);
        }
        let kept: Vec<PathBuf> = workspace(places)
            .filter_map(|path| self.real(&path))
            .collect();
        let locked = |path: &Path| match deepest(&folders, path) {
            Some(folder) => deepest(&kept, path).is_none_or(|writable| writable <= folder),
            None => false,
        };
        let exceptions: Vec<PathBuf> = self
            .exceptions
            .iter()
            .filter(|path| locked(path) && self.shown.get(path) == Show::Write)
            .cloned()
            .collect();
        for path in exceptions {
            self.shown.set(path, Show::Read);
        }
        self.restrict_paths(places);
    }

    /// A mandatory root never trades its protection for writable Task state.
    pub(super) fn mandatory_state_conflict(&mut self, places: &Places) -> Option<PathBuf> {
        let roots: Vec<PathBuf> = places
            .mandatory_read_only
            .iter()
            .filter_map(|path| self.real(path))
            .collect();
        iter::once(&places.scratch)
            .chain(&places.project)
            .chain(&places.memory)
            .cloned()
            .chain(self.writable_state(places))
            .filter_map(|path| {
                path.ancestors().find_map(|ancestor| {
                    let suffix = path.strip_prefix(ancestor).ok()?;
                    Some(self.real(ancestor)?.join(suffix))
                })
            })
            .find(|path| deepest(&roots, path).is_some())
    }

    /// Mandatory restrictions, such as Ensemblr's root, beat attached
    /// Folders, MCP exceptions and required Task state.
    fn restrict_paths(&mut self, places: &Places) {
        let roots: Vec<PathBuf> = places
            .mandatory_read_only
            .iter()
            .filter_map(|path| self.real(path))
            .collect();
        // An inherited writable rule needs an explicit restriction at the root.
        for root in &roots {
            if self.shown.get(root) == Show::Write {
                self.shown.set(root, Show::Read);
                self.editable.set(root, false);
                self.read_only.push(root.clone());
            }
        }
        let locked: Vec<PathBuf> = self
            .shown
            .iter()
            .filter(|(path, show)| *show == Show::Write && deepest(&roots, path).is_some())
            .map(|(path, _)| path.to_owned())
            .collect();
        for path in locked {
            self.shown.set(&path, Show::Read);
            self.editable.set(&path, false);
            self.read_only.push(path);
        }
        self.read_only.sort();
        self.read_only.dedup();
    }
}

/// What a Task writes inside a read-only Folder at every level that reaches
/// Folders: the Scratch, the Project directory, the Memory and every Folder
/// that isn't read-only.
fn workspace(places: &Places) -> impl Iterator<Item = PathBuf> + '_ {
    let folders = places
        .folders
        .iter()
        .filter(|folder| !places.read_only.contains(folder));
    iter::once(&places.scratch)
        .chain(&places.project)
        .chain(&places.memory)
        .chain(folders)
        .cloned()
}

/// How deep the deepest of `paths` that holds `path` is, if one does.
fn deepest(paths: &[PathBuf], path: &Path) -> Option<usize> {
    paths
        .iter()
        .filter(|holder| path.starts_with(holder))
        .map(|holder| holder.components().count())
        .max()
}
