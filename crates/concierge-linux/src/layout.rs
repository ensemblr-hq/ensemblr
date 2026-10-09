//! How the Main window is laid out between runs: whether the sidebar is
//! hidden, which Tasks have their Outputs panel hidden, and which Projects
//! are collapsed in the sidebar.
//!
//! The layout is the UI's own state, not the daemon's: it changes nothing a
//! Task does, and the Mac app keeps its own the way SwiftUI scenes do. It
//! lives in `$XDG_STATE_HOME/concierge/main-window.json`, or under
//! `~/.local/state`. A missing file is the default layout: everything shown.

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use concierge_core::{ProjectId, TaskId};
use serde_json::{Map, Value};

/// The file, under the XDG state directory.
const FILE: &str = "concierge/main-window.json";

/// The key that says the sidebar is hidden.
const SIDEBAR_HIDDEN: &str = "sidebar_hidden";

/// The key that lists the Tasks whose Outputs panel is hidden.
const OUTPUTS_HIDDEN: &str = "outputs_hidden";

/// The key that lists the Projects collapsed in the sidebar.
const PROJECTS_COLLAPSED: &str = "projects_collapsed";

/// How the Main window is laid out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Layout {
    sidebar_hidden: bool,
    /// The Tasks whose Outputs panel the user hid.
    outputs_hidden: BTreeSet<TaskId>,
    /// The Projects whose Tasks the user folded away in the sidebar.
    projects_collapsed: BTreeSet<ProjectId>,
}

impl Layout {
    /// The sidebar is hidden.
    pub(crate) const fn sidebar_hidden(&self) -> bool {
        self.sidebar_hidden
    }

    /// `task`'s Outputs panel is hidden.
    pub(crate) fn outputs_hidden(&self, task: TaskId) -> bool {
        self.outputs_hidden.contains(&task)
    }

    /// `project` is collapsed in the sidebar.
    pub(crate) fn project_collapsed(&self, project: ProjectId) -> bool {
        self.projects_collapsed.contains(&project)
    }

    /// This layout with the sidebar shown if it was hidden, and hidden if
    /// it was shown.
    #[must_use]
    pub(crate) fn toggle_sidebar(&self) -> Self {
        Self {
            sidebar_hidden: !self.sidebar_hidden,
            ..self.clone()
        }
    }

    /// This layout with `task`'s Outputs panel shown if it was hidden, and
    /// hidden if it was shown. Other Tasks keep theirs.
    #[must_use]
    pub(crate) fn toggle_outputs(&self, task: TaskId) -> Self {
        Self {
            outputs_hidden: toggled(&self.outputs_hidden, task),
            ..self.clone()
        }
    }

    /// This layout with `project` expanded if it was collapsed, and
    /// collapsed if it was expanded. Other Projects keep theirs.
    #[must_use]
    pub(crate) fn toggle_project(&self, project: ProjectId) -> Self {
        Self {
            projects_collapsed: toggled(&self.projects_collapsed, project),
            ..self.clone()
        }
    }

    fn to_json(&self) -> String {
        let mut saved = Map::new();
        saved.insert(SIDEBAR_HIDDEN.to_owned(), Value::Bool(self.sidebar_hidden));
        saved.insert(OUTPUTS_HIDDEN.to_owned(), ids(&self.outputs_hidden));
        saved.insert(PROJECTS_COLLAPSED.to_owned(), ids(&self.projects_collapsed));
        Value::Object(saved).to_string()
    }

    /// The layout `text` holds. A key that is missing or holds something
    /// else keeps its default, and an id that doesn't parse is left out,
    /// so a file from another version still opens.
    fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let saved: Value = serde_json::from_str(text)?;
        let sidebar_hidden = saved
            .get(SIDEBAR_HIDDEN)
            .and_then(Value::as_bool)
            .unwrap_or_default();
        Ok(Self {
            sidebar_hidden,
            outputs_hidden: parsed_ids(saved.get(OUTPUTS_HIDDEN)),
            projects_collapsed: parsed_ids(saved.get(PROJECTS_COLLAPSED)),
        })
    }
}

/// `set` with `id` taken out if it was in, and put in if it wasn't.
fn toggled<T: Ord + Copy>(set: &BTreeSet<T>, id: T) -> BTreeSet<T> {
    if set.contains(&id) {
        set.iter().copied().filter(|kept| *kept != id).collect()
    } else {
        set.iter().copied().chain([id]).collect()
    }
}

/// `set` as a JSON array of ids.
fn ids<T: ToString>(set: &BTreeSet<T>) -> Value {
    set.iter().map(ToString::to_string).collect()
}

/// The ids a JSON array holds, leaving out whatever doesn't parse as one.
fn parsed_ids<T: Ord + std::str::FromStr>(value: Option<&Value>) -> BTreeSet<T> {
    value
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .filter_map(|id| id.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// The file the layout is kept in.
#[derive(Debug)]
pub(crate) struct LayoutFile {
    path: PathBuf,
    /// The newest change written, so a write that runs late can't put back
    /// a layout the user has changed since.
    written: Mutex<u64>,
}

impl LayoutFile {
    /// The file this process's environment names, or `None` when neither
    /// `XDG_STATE_HOME` nor `HOME` holds an absolute path.
    pub(crate) fn from_env() -> Option<Self> {
        Self::from_vars(env::var_os("HOME"), env::var_os("XDG_STATE_HOME"))
    }

    /// `XDG_STATE_HOME` wins when it holds an absolute path, as the
    /// specification says; otherwise `~/.local/state`.
    fn from_vars(home: Option<OsString>, state: Option<OsString>) -> Option<Self> {
        let absolute =
            |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
        let base =
            absolute(state).or_else(|| absolute(home).map(|home| home.join(".local/state")))?;
        Some(Self::at(base.join(FILE)))
    }

    /// The file at `path`.
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            path,
            written: Mutex::new(0),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The layout the file holds, or the default while there is no file.
    pub(crate) fn load(&self) -> io::Result<Layout> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Layout::from_json(&text).map_err(io::Error::from),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Layout::default()),
            Err(error) => Err(error),
        }
    }

    /// Writes `layout`, the user's `change`th change, unless a later one is
    /// already written. The new file replaces the old one whole, so a crash
    /// leaves one or the other.
    pub(crate) fn save(&self, change: u64, layout: &Layout) -> io::Result<()> {
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if change <= *written {
            return Ok(());
        }
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let partial = self.path.with_extension("json.partial");
        fs::write(&partial, layout.to_json())?;
        fs::rename(&partial, &self.path)?;
        *written = change;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    use concierge_core::{ProjectId, TaskId};

    use super::{Layout, LayoutFile};

    fn task(n: u8) -> TaskId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02x}")
            .parse()
            .unwrap()
    }

    fn project(n: u8) -> ProjectId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02x}")
            .parse()
            .unwrap()
    }

    #[test]
    fn everything_starts_shown() {
        let layout = Layout::default();
        assert!(!layout.sidebar_hidden());
        assert!(!layout.outputs_hidden(task(1)));
    }

    #[test]
    fn toggling_the_sidebar_twice_shows_it_again() {
        let hidden = Layout::default().toggle_sidebar();
        assert!(hidden.sidebar_hidden());
        assert!(!hidden.toggle_sidebar().sidebar_hidden());
    }

    #[test]
    fn each_task_keeps_its_own_outputs_panel() {
        let layout = Layout::default().toggle_outputs(task(1));
        assert!(layout.outputs_hidden(task(1)));
        assert!(!layout.outputs_hidden(task(2)));

        let layout = layout.toggle_outputs(task(2)).toggle_outputs(task(1));
        assert!(!layout.outputs_hidden(task(1)));
        assert!(layout.outputs_hidden(task(2)));
    }

    #[test]
    fn each_project_collapses_on_its_own_and_expands_again() {
        let layout = Layout::default().toggle_project(project(1));
        assert!(layout.project_collapsed(project(1)));
        assert!(!layout.project_collapsed(project(2)));

        let layout = layout.toggle_project(project(1));
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn toggling_leaves_the_layout_it_started_from_alone() {
        let before = Layout::default();
        let _after = before.toggle_sidebar().toggle_outputs(task(1));
        assert_eq!(before, Layout::default());
    }

    #[test]
    fn a_layout_reads_back_as_it_was_written() {
        let layout = Layout::default()
            .toggle_sidebar()
            .toggle_outputs(task(1))
            .toggle_outputs(task(2))
            .toggle_project(project(1));
        assert_eq!(Layout::from_json(&layout.to_json()).unwrap(), layout);
    }

    #[test]
    fn what_a_file_holds_that_this_version_doesnt_know_is_skipped() {
        let text = format!(
            r#"{{"sidebar_hidden": "yes", "outputs_hidden": ["{}", "not a task", 7], "zoom": 2}}"#,
            task(3)
        );
        let layout = Layout::from_json(&text).unwrap();
        assert!(!layout.sidebar_hidden());
        assert_eq!(layout, Layout::default().toggle_outputs(task(3)));
    }

    #[test]
    fn a_file_that_isnt_json_is_an_error() {
        assert!(Layout::from_json("sidebar_hidden = true").is_err());
    }

    #[test]
    fn the_file_lives_under_the_xdg_state_directory() {
        let file = |home: &str, state: Option<&str>| {
            LayoutFile::from_vars(Some(OsString::from(home)), state.map(OsString::from))
                .map(|file| file.path().to_path_buf())
        };
        assert_eq!(
            file("/home/ada", None),
            Some(PathBuf::from(
                "/home/ada/.local/state/concierge/main-window.json"
            ))
        );
        assert_eq!(
            file("/home/ada", Some("/var/state")),
            Some(PathBuf::from("/var/state/concierge/main-window.json"))
        );
        // A relative XDG directory is ignored, as the specification says.
        assert_eq!(
            file("/home/ada", Some("state")),
            Some(PathBuf::from(
                "/home/ada/.local/state/concierge/main-window.json"
            ))
        );
        assert_eq!(file("ada", None), None);
    }

    #[test]
    fn a_missing_file_is_the_default_layout() {
        let directory = tempfile::tempdir().unwrap();
        let file = LayoutFile::at(directory.path().join("main-window.json"));
        assert_eq!(file.load().unwrap(), Layout::default());
    }

    #[test]
    fn a_saved_layout_loads_in_the_next_run() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("concierge/main-window.json");
        let layout = Layout::default().toggle_sidebar().toggle_outputs(task(1));
        LayoutFile::at(path.clone()).save(1, &layout).unwrap();

        assert_eq!(LayoutFile::at(path.clone()).load().unwrap(), layout);
        assert!(!path.with_extension("json.partial").exists());
    }

    #[test]
    fn a_late_write_doesnt_undo_a_newer_one() {
        let directory = tempfile::tempdir().unwrap();
        let file = LayoutFile::at(directory.path().join("main-window.json"));
        let newer = Layout::default().toggle_sidebar();
        file.save(2, &newer).unwrap();
        file.save(1, &Layout::default()).unwrap();

        assert_eq!(file.load().unwrap(), newer);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("main-window.json");
        fs::write(&path, "{\"sidebar_hidden\": tr").unwrap();
        assert!(LayoutFile::at(path).load().is_err());
    }
}
