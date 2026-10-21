//! What a read-only Folder keeps from a Task, at every level that reaches
//! Folders, and the reach Full access gets when a Task has one (ADR 0093).

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, Harness};

use super::{Builder, Reach, Show};
use crate::lists::CLAUDE_STATE;
use crate::network::NetworkPolicy;
use crate::places::Places;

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
            shown: builder.shown,
            editable: builder.editable,
            exceptions: Vec::new(),
            protected: Vec::new(),
            read_only: builder.read_only,
            network: NetworkPolicy::Open,
            connector_hosts: Vec::new(),
            ports: Vec::new(),
        })
    }
}

impl Builder {
    /// What a Task at Full access writes even inside a read-only Folder,
    /// such as a read-only home directory: the harness's state (Claude
    /// Code's `~/.claude`, `~/.claude.json` and installs, Codex's home and
    /// the Task's own state directory, or Pi's home), the Scratch, the
    /// Project directory, the Memory and every Folder that isn't read-only.
    /// Without them the harness itself would fail, and a writable Folder
    /// would be writable at Folder access but not at Full access.
    fn writable_at_full(&mut self, places: &Places) {
        let state: Vec<PathBuf> = match places.harness {
            Harness::ClaudeCode => CLAUDE_STATE
                .iter()
                .map(|path| self.home.join(path))
                .collect(),
            Harness::Codex => iter::once(self.codex_home(places))
                .chain(places.codex_state.clone())
                .collect(),
            Harness::Pi => vec![self.pi_home(places)],
        };
        let folders = places
            .folders
            .iter()
            .filter(|folder| !places.read_only.contains(folder));
        let places = iter::once(&places.scratch)
            .chain(&places.project)
            .chain(&places.memory)
            .chain(folders)
            .cloned()
            .chain(state);
        for path in places.collect::<Vec<_>>() {
            self.show(&path, Show::Write);
            if let Some(real) = self.real(&path) {
                self.editable.set(real, true);
            }
        }
    }

    /// Shows each read-only Folder that exists read-only, and keeps Claude
    /// Code's file tools from writing it (ADR 0093). It comes after the
    /// rules that make the home directory or a Folder around it writable,
    /// so the stricter rule wins. A writable Folder inside a read-only one
    /// keeps its own rule, the deeper one, and stays writable: the user
    /// granted it. So do the harness's state, the Scratch, the Project
    /// directory and the Memory. An MCP server's exception at or inside a
    /// read-only Folder only reads there: the Folder wins. Below Full
    /// access only one of the Task's Folders counts, so a path that isn't
    /// one can't add to what the sandbox shows. Each that was writable is
    /// noted for [`Reach::read_only`].
    pub(super) fn read_only(&mut self, level: AccessLevel, places: &Places) {
        if !level.reaches_folders() {
            return;
        }
        let full = level == AccessLevel::FullAccess;
        let folders: Vec<PathBuf> = places
            .read_only
            .iter()
            .filter(|path| full || places.folders.contains(path))
            .filter_map(|path| self.real(path))
            .collect();
        // Before any is marked, so the order they come in doesn't matter.
        let mut writable: Vec<PathBuf> = folders
            .iter()
            .filter(|path| self.shown.get(path) == Show::Write)
            .cloned()
            .collect();
        for path in &folders {
            self.shown.set(path, Show::Read);
            self.editable.set(path, false);
        }
        let inside = |path: &Path| folders.iter().any(|folder| path.starts_with(folder));
        let exceptions: Vec<PathBuf> = self
            .exceptions
            .iter()
            .filter(|path| inside(path) && self.shown.get(path) == Show::Write)
            .cloned()
            .collect();
        for path in exceptions {
            self.shown.set(path, Show::Read);
        }
        writable.sort();
        writable.dedup();
        self.read_only = writable;
    }
}
