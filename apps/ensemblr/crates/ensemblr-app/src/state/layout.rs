//! The app's own view state, kept between runs in the layout file
//! (`Places::app_layout`; ADR 0105: the app keeps only view state): which
//! regions are open, the sidebar's width, order and collapse (phase 7 Q3),
//! the window's size, whether the tray was explained, and the last answer to
//! the star invite (phase 7, Builder A; B and C change their fields through
//! [`Layout::update`]). A file that is there as the app starts also says that
//! this isn't the app's first launch.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_core::{EnvironmentId, WorkspaceId};
use ensemblr_desktop::files::write_atomically;
use ensemblr_ui::star_invite;
use gpui::{Context, Pixels, Task, WindowBounds};
use serde::{Deserialize, Serialize};

use crate::model::dock::DockTab;
use crate::model::issues::IssuesSaved;
use crate::model::layout;
use crate::model::palette::Pick;
use crate::model::project::ProjectKey;

/// The default sidebar width (the design language, §3.1), 40 px past the
/// first one so Workspace names and status lines cut less.
pub(crate) const SIDEBAR_WIDTH: f32 = 292.;

/// The default before round 7. A layout file holding exactly this was most
/// likely never dragged, so it takes the new default.
const SIDEBAR_WIDTH_BEFORE: f32 = 252.;

/// How long changes must pause before the file is written: a window drag
/// or a sidebar drag writes once, when it ends.
const SAVE_PAUSE: Duration = Duration::from_millis(500);

/// What the layout file holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SavedLayout {
    /// Which regions are open.
    pub(crate) open: Open,
    /// The sidebar's width, 200 to 360.
    pub(crate) sidebar_width: f32,
    /// The right panel's width once the user dragged its edge; none takes
    /// its share of the window.
    pub(crate) right_panel_width: Option<f32>,
    /// The open dock's height once the user dragged its edge; none takes
    /// its share of the window.
    pub(crate) dock_height: Option<f32>,
    /// The Projects in the sidebar, in the user's order; one missing goes
    /// last, by creation.
    pub(crate) project_order: Vec<ProjectKey>,
    /// Each Project's Workspaces, in the user's order, likewise.
    pub(crate) workspace_order: BTreeMap<ProjectKey, Vec<WorkspaceId>>,
    /// The pinned group's Workspaces, in the user's order, likewise.
    pub(crate) pinned_order: Vec<WorkspaceId>,
    /// The Projects whose Workspaces are folded away.
    pub(crate) collapsed: BTreeSet<ProjectKey>,
    /// The Environment each Project's last Workspace was made on, which `+`
    /// makes the next one on while it is Ready (phase 19).
    pub(crate) last_environment: BTreeMap<ProjectKey, EnvironmentId>,
    /// The app has said once that it stays in the tray when its window
    /// closes (phase 7, Builder C).
    pub(crate) told_about_tray: bool,
    /// The round of the star invite the user last answered, 0 for none
    /// ([`star_invite::ROUND`]).
    pub(crate) star_invite: u32,
    /// The Main window's size and place, where the platform gives one.
    pub(crate) window: Option<SavedWindow>,
    /// The dock's open tab in each Workspace (phase 9, Builder C).
    pub(crate) dock_tabs: BTreeMap<WorkspaceId, DockTab>,
    /// The Workspaces whose dock is open: each keeps its own, so opening
    /// one doesn't open every other.
    pub(crate) docks_open: BTreeSet<WorkspaceId>,
    /// The command palette's last picks, newest first (phase 15, Builder
    /// B).
    pub(crate) palette_recent: Vec<Pick>,
    /// The Issues view's filters (phase 14). Saved as `linear` before the
    /// view was renamed; both keys are read.
    #[serde(alias = "linear")]
    pub(crate) issues: IssuesSaved,
}

impl Default for SavedLayout {
    fn default() -> Self {
        Self {
            open: Open {
                sidebar: true,
                right_panel: false,
            },
            sidebar_width: SIDEBAR_WIDTH,
            right_panel_width: None,
            dock_height: None,
            project_order: Vec::new(),
            workspace_order: BTreeMap::new(),
            pinned_order: Vec::new(),
            collapsed: BTreeSet::new(),
            last_environment: BTreeMap::new(),
            told_about_tray: false,
            star_invite: 0,
            window: None,
            dock_tabs: BTreeMap::new(),
            docks_open: BTreeSet::new(),
            palette_recent: Vec::new(),
            issues: IssuesSaved::default(),
        }
    }
}

impl SavedLayout {
    /// Whether `workspace`'s dock is open.
    pub(crate) fn dock_open(&self, workspace: WorkspaceId) -> bool {
        self.docks_open.contains(&workspace)
    }

    /// Opens or closes `workspace`'s dock.
    pub(crate) fn set_dock_open(&mut self, workspace: WorkspaceId, open: bool) {
        if open {
            self.docks_open.insert(workspace);
        } else {
            self.docks_open.remove(&workspace);
        }
    }
}

/// Which side regions are open; each Workspace keeps its dock's own
/// ([`SavedLayout::docks_open`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Open {
    /// The sidebar shows.
    pub(crate) sidebar: bool,
    /// The right panel shows.
    pub(crate) right_panel: bool,
}

/// The Main window's size, and its place where the platform reports one
/// (X11 and macOS; Wayland never: ADR 0116).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedWindow {
    /// Its width, in logical pixels.
    pub(crate) width: f32,
    /// Its height.
    pub(crate) height: f32,
    /// Its left edge, where known.
    pub(crate) x: Option<f32>,
    /// Its top edge, where known.
    pub(crate) y: Option<f32>,
    /// It was maximized.
    pub(crate) maximized: bool,
}

/// A region that opens and closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Region {
    /// The sidebar (⌘B).
    Sidebar,
    /// The right panel (⌥⌘B).
    RightPanel,
    /// A Workspace's dock (Control and the backquote).
    Dock(WorkspaceId),
}

impl SavedWindow {
    /// What a window's `bounds` say to keep: the size it opens at again,
    /// whether it was maximized, and its place only when `place_known`,
    /// where the platform reports one (X11 and macOS, never Wayland).
    pub(crate) fn of(bounds: WindowBounds, place_known: bool) -> Self {
        let (restore, maximized) = match bounds {
            WindowBounds::Windowed(restore) => (restore, false),
            WindowBounds::Maximized(restore) | WindowBounds::Fullscreen(restore) => (restore, true),
        };
        Self {
            width: restore.size.width.as_f32(),
            height: restore.size.height.as_f32(),
            x: place_known.then(|| restore.origin.x.as_f32()),
            y: place_known.then(|| restore.origin.y.as_f32()),
            maximized,
        }
    }
}

/// The layout, as a GPUI entity.
#[derive(Debug)]
pub(crate) struct Layout {
    saved: SavedLayout,
    /// Where it is kept; `None` keeps it in memory only.
    file: Option<PathBuf>,
    /// The save waiting for changes to pause; a newer change replaces it.
    saving: Option<Task<()>>,
    /// The file was there when this launch read it, so an earlier launch
    /// left it. False for a layout kept in memory.
    launched_before: bool,
}

impl Layout {
    /// The layout kept in `file`, or the defaults when there is none or it
    /// doesn't read.
    pub(crate) fn load(file: PathBuf) -> Self {
        let launched_before = file.exists();
        let saved = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<SavedLayout>(&text).ok())
            .map(|saved| {
                if (saved.sidebar_width - SIDEBAR_WIDTH_BEFORE).abs() < f32::EPSILON {
                    SavedLayout {
                        sidebar_width: SIDEBAR_WIDTH,
                        ..saved
                    }
                } else {
                    saved
                }
            })
            .unwrap_or_default();
        Self {
            saved,
            file: Some(file),
            saving: None,
            launched_before,
        }
    }

    /// The defaults, kept nowhere: for tests and snapshots.
    pub(crate) fn in_memory() -> Self {
        Self {
            saved: SavedLayout::default(),
            file: None,
            saving: None,
            launched_before: false,
        }
    }

    /// Writes the file on the app's first launch, through `cx`, even if the
    /// user changes nothing, so that the next launch finds it.
    pub(crate) fn note_launch(&mut self, cx: &mut Context<'_, Self>) {
        if !self.launched_before {
            self.save(cx);
        }
    }

    /// Whether the user is still to be asked for a star: they haven't
    /// answered this round, and this isn't the app's first launch.
    pub(crate) const fn star_invite_due(&self) -> bool {
        self.launched_before && star_invite::due(self.saved.star_invite)
    }

    /// Keeps, through `cx`, that the user answered the star invite. The file
    /// is written before this returns, not once changes pause: an app quit
    /// right after the answer must not ask again.
    pub(crate) fn star_invite_answered(&mut self, cx: &mut Context<'_, Self>) {
        self.update(|saved| saved.star_invite = star_invite::ROUND, cx);
        let Some(file) = &self.file else {
            return;
        };
        let written = serde_json::to_string_pretty(&self.saved)
            .map_err(io::Error::other)
            .and_then(|text| write_atomically(file, text.as_bytes()));
        if let Err(error) = written {
            tracing::warn!(%error, file = %file.display(), "couldn't save the star invite's answer");
        }
    }

    /// What it holds now.
    pub(crate) const fn saved(&self) -> &SavedLayout {
        &self.saved
    }

    /// Changes it as `change` says, redraws through `cx`, and saves it once
    /// changes pause, replacing the file whole, so a crash leaves the old
    /// layout or the new one.
    ///
    /// A change to the window's own size and place alone changes no view, so
    /// it doesn't redraw: a window drag would redraw the window on every move.
    pub(crate) fn update(
        &mut self,
        change: impl FnOnce(&mut SavedLayout),
        cx: &mut Context<'_, Self>,
    ) {
        let before = self.saved.clone();
        change(&mut self.saved);
        if self.saved == before {
            return;
        }
        let only_window = SavedLayout {
            window: before.window,
            ..self.saved.clone()
        } == before;
        if !only_window {
            cx.notify();
        }
        self.save(cx);
    }

    /// Writes the layout to its file, if it has one, through `cx` once
    /// changes pause.
    fn save(&mut self, cx: &mut Context<'_, Self>) {
        // shortcut: quitting drops the last half second's changes; flush on quit if that matters.
        let Some(file) = self.file.clone() else {
            return;
        };
        self.saving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_PAUSE).await;
            let Ok(text) =
                this.read_with(cx, |layout, _| serde_json::to_string_pretty(&layout.saved))
            else {
                return;
            };
            let written = match text {
                Ok(text) => {
                    let target = file.clone();
                    cx.background_executor()
                        .spawn(async move { write_atomically(&target, text.as_bytes()) })
                        .await
                }
                Err(error) => Err(io::Error::other(error)),
            };
            if let Err(error) = written {
                tracing::warn!(%error, file = %file.display(), "couldn't save the layout");
            }
        }));
    }

    /// Opens or closes `region` in a window `window_width` wide: below
    /// 1141 px, opening the sidebar or the right panel closes the other
    /// (the design language, §3.1).
    pub(crate) fn toggle(
        &mut self,
        region: Region,
        window_width: Pixels,
        cx: &mut Context<'_, Self>,
    ) {
        let narrow = !layout::both_fit(window_width.as_f32(), self.saved.sidebar_width);
        self.update(
            |saved| match region {
                Region::Sidebar => {
                    let open = &mut saved.open;
                    open.sidebar = !open.sidebar;
                    open.right_panel &= !(open.sidebar && narrow);
                }
                Region::RightPanel => {
                    let open = &mut saved.open;
                    open.right_panel = !open.right_panel;
                    open.sidebar &= !(open.right_panel && narrow);
                }
                Region::Dock(workspace) => {
                    saved.set_dock_open(workspace, !saved.dock_open(workspace));
                }
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use gpui::{AppContext as _, Bounds, Entity, TestAppContext, WindowBounds, point, px, size};

    use super::{Layout, Region, SAVE_PAUSE, SavedLayout, SavedWindow};
    use crate::model::issues::AssigneeFilter;
    use crate::model::workspaces::testing::workspace_id;

    /// A layout kept in a fresh temporary directory (ADR 0106).
    fn kept(cx: &mut TestAppContext) -> (Entity<Layout>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app/layout.json");
        (cx.new(|_| Layout::load(file)), dir)
    }

    fn settle(cx: &mut TestAppContext) {
        cx.executor()
            .advance_clock(SAVE_PAUSE + Duration::from_millis(1));
        cx.run_until_parked();
    }

    fn toggle(layout: &Entity<Layout>, region: Region, width: f32, cx: &mut TestAppContext) {
        layout.update(cx, |layout, cx| layout.toggle(region, px(width), cx));
    }

    #[gpui::test]
    fn a_saved_layout_comes_back_on_the_next_start(cx: &mut TestAppContext) {
        let (layout, dir) = kept(cx);
        layout.update(cx, |layout, cx| {
            layout.update(
                |saved| {
                    saved.sidebar_width = 300.;
                    saved.right_panel_width = Some(480.);
                    saved.dock_height = Some(360.);
                    saved.told_about_tray = true;
                    saved.issues.assignee = AssigneeFilter::Unassigned;
                    saved.window = Some(SavedWindow {
                        width: 1500.,
                        height: 900.,
                        x: None,
                        y: None,
                        maximized: true,
                    });
                },
                cx,
            );
        });
        settle(cx);
        let saved = layout.read_with(cx, |layout, _| layout.saved().clone());
        let again = Layout::load(dir.path().join("app/layout.json"));
        assert_eq!(again.saved(), &saved);
        assert_eq!(
            std::fs::read_dir(dir.path().join("app")).unwrap().count(),
            1
        );
    }

    #[test]
    fn a_layout_saved_at_the_old_default_takes_the_wider_sidebar() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout.json");
        std::fs::write(&file, r#"{ "sidebar_width": 252.0 }"#).unwrap();
        let widened = Layout::load(file.clone()).saved().sidebar_width;
        assert!((widened - super::SIDEBAR_WIDTH).abs() < 0.01, "{widened}");
        // A width the user dragged to stays theirs.
        std::fs::write(&file, r#"{ "sidebar_width": 240.0 }"#).unwrap();
        assert!((Layout::load(file).saved().sidebar_width - 240.).abs() < 0.01);
    }

    #[gpui::test]
    fn changes_in_quick_succession_write_once_they_pause(cx: &mut TestAppContext) {
        let (layout, dir) = kept(cx);
        let file = dir.path().join("app/layout.json");
        for width in [210., 220., 230.] {
            layout.update(cx, |layout, cx| {
                layout.update(|saved| saved.sidebar_width = width, cx);
            });
            cx.executor().advance_clock(SAVE_PAUSE / 2);
            cx.run_until_parked();
            assert!(!file.exists(), "written before the changes paused");
        }
        settle(cx);
        assert!((Layout::load(file).saved().sidebar_width - 230.).abs() < f32::EPSILON);
    }

    #[gpui::test]
    fn the_windows_own_bounds_are_kept_without_a_redraw(cx: &mut TestAppContext) {
        let (layout, dir) = kept(cx);
        let redraws = Rc::new(Cell::new(0));
        let _watch = cx.update(|cx| {
            let redraws = Rc::clone(&redraws);
            cx.observe(&layout, move |_, _| redraws.set(redraws.get() + 1))
        });
        let moved = SavedWindow {
            width: 1300.,
            height: 820.,
            x: Some(10.),
            y: Some(20.),
            maximized: false,
        };
        layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.window = Some(moved), cx);
        });
        settle(cx);
        assert_eq!(redraws.get(), 0);
        let again = Layout::load(dir.path().join("app/layout.json"));
        assert_eq!(again.saved().window, Some(moved));
    }

    #[gpui::test]
    fn the_star_invite_waits_for_the_second_launch_and_stays_answered(cx: &mut TestAppContext) {
        let due = |layout: &Entity<Layout>, cx: &mut TestAppContext| {
            layout.read_with(cx, |layout, _| layout.star_invite_due())
        };
        let (first, dir) = kept(cx);
        first.update(cx, Layout::note_launch);
        settle(cx);
        assert!(!due(&first, cx), "the first launch asks nothing");

        let again = || Layout::load(dir.path().join("app/layout.json"));
        let second = cx.new(|_| again());
        assert!(due(&second, cx));
        second.update(cx, Layout::star_invite_answered);

        assert!(!due(&second, cx));
        assert!(
            !again().star_invite_due(),
            "quitting before the changes pause lost the answer"
        );
        settle(cx);
        assert!(!again().star_invite_due(), "a later launch asks again");
    }

    #[test]
    fn a_layout_file_that_doesnt_read_gives_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(Layout::load(file).saved(), &SavedLayout::default());
    }

    #[test]
    fn a_layout_file_from_an_older_release_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout.json");
        std::fs::write(
            &file,
            r#"{ "sidebar_width": 300.0, "right_panel_width": 480.0,
                "issues": { "assignee": "me", "state": "In Review",
                    "filter": { "account": null, "team": null, "scope": "started" } } }"#,
        )
        .unwrap();
        let saved = Layout::load(file).saved().clone();
        assert_eq!(saved.dock_height, None);
        assert_eq!(saved.right_panel_width, Some(480.));
        assert_eq!(saved.issues.assignee, AssigneeFilter::Me);
        assert_eq!((saved.issues.forge, saved.issues.repository), (None, None));
    }

    #[gpui::test]
    fn below_1141_opening_one_side_closes_the_other(cx: &mut TestAppContext) {
        let layout = cx.new(|_| Layout::in_memory());
        let open = |cx: &mut TestAppContext| layout.read_with(cx, |layout, _| layout.saved().open);
        toggle(&layout, Region::RightPanel, 960., cx);
        assert!(open(cx).right_panel && !open(cx).sidebar);
        toggle(&layout, Region::Sidebar, 960., cx);
        assert!(open(cx).sidebar && !open(cx).right_panel);
        // Wide enough, both stay open.
        toggle(&layout, Region::RightPanel, 1141., cx);
        assert!(open(cx).sidebar && open(cx).right_panel);
        // The dock takes no turns.
        toggle(&layout, Region::Dock(workspace_id(1)), 960., cx);
        assert!(open(cx).sidebar && open(cx).right_panel);
    }

    #[gpui::test]
    fn each_workspace_keeps_its_own_dock_open_or_closed(cx: &mut TestAppContext) {
        let layout = cx.new(|_| Layout::in_memory());
        let (one, two) = (workspace_id(1), workspace_id(2));
        let open = |workspace, cx: &mut TestAppContext| {
            layout.read_with(cx, |layout, _| layout.saved().dock_open(workspace))
        };
        toggle(&layout, Region::Dock(one), 1440., cx);
        assert!(open(one, cx) && !open(two, cx));
        toggle(&layout, Region::Dock(two), 1440., cx);
        toggle(&layout, Region::Dock(one), 1440., cx);
        assert!(!open(one, cx) && open(two, cx));
    }

    #[test]
    fn a_layout_file_from_when_one_dock_served_every_workspace_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("layout.json");
        std::fs::write(
            &file,
            r#"{ "open": { "sidebar": false, "right_panel": true, "dock": true } }"#,
        )
        .unwrap();
        let saved = Layout::load(file).saved().clone();
        assert!(!saved.open.sidebar && saved.open.right_panel);
        assert!(saved.docks_open.is_empty());
    }

    #[test]
    fn wayland_keeps_the_size_and_x11_and_macos_the_place_too() {
        let restore = Bounds {
            origin: point(px(40.), px(30.)),
            size: size(px(1400.), px(880.)),
        };
        let kept = |bounds, place_known| SavedWindow::of(bounds, place_known);
        let wayland = kept(WindowBounds::Maximized(restore), false);
        assert_eq!((wayland.width, wayland.height), (1400., 880.));
        assert_eq!(
            (wayland.x, wayland.y, wayland.maximized),
            (None, None, true)
        );
        let placed = kept(WindowBounds::Windowed(restore), true);
        assert_eq!(
            (placed.x, placed.y, placed.maximized),
            (Some(40.), Some(30.), false)
        );
    }
}
