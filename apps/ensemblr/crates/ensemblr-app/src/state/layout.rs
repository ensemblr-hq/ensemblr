//! The app's own view state, kept between runs in the layout file
//! (`Places::app_layout`; ADR 0105: the app keeps only view state): which
//! regions are open, the sidebar's width, order and collapse (phase 7 Q3),
//! the window's size, and whether the tray was explained (phase 7,
//! Builder A; B and C change their fields through [`Layout::update`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{Context, Pixels};
use serde::{Deserialize, Serialize};

/// The default sidebar width (the design language, §3.1).
pub(crate) const SIDEBAR_WIDTH: f32 = 252.;

/// What the layout file holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SavedLayout {
    /// Which regions are open.
    pub(crate) open: Open,
    /// The sidebar's width, 200 to 360.
    pub(crate) sidebar_width: f32,
    /// The Projects in the sidebar, in the user's order; one missing goes
    /// last, by creation.
    pub(crate) project_order: Vec<ProjectId>,
    /// Each Project's Workspaces, in the user's order, likewise.
    pub(crate) workspace_order: BTreeMap<ProjectId, Vec<WorkspaceId>>,
    /// The Projects whose Workspaces are folded away.
    pub(crate) collapsed: BTreeSet<ProjectId>,
    /// The app has said once that it stays in the tray when its window
    /// closes (phase 7, Builder C).
    pub(crate) told_about_tray: bool,
    /// The Main window's size and place, where the platform gives one.
    pub(crate) window: Option<SavedWindow>,
}

impl Default for SavedLayout {
    fn default() -> Self {
        Self {
            open: Open {
                sidebar: true,
                right_panel: false,
                dock: false,
            },
            sidebar_width: SIDEBAR_WIDTH,
            project_order: Vec::new(),
            workspace_order: BTreeMap::new(),
            collapsed: BTreeSet::new(),
            told_about_tray: false,
            window: None,
        }
    }
}

/// Which regions are open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Open {
    /// The sidebar shows.
    pub(crate) sidebar: bool,
    /// The right panel shows.
    pub(crate) right_panel: bool,
    /// The dock is open.
    pub(crate) dock: bool,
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
    /// The dock (Control and the backquote).
    Dock,
}

/// The layout, as a GPUI entity.
#[derive(Debug)]
pub(crate) struct Layout {
    saved: SavedLayout,
    /// Where it is kept; `None` keeps it in memory only.
    file: Option<PathBuf>,
}

impl Layout {
    /// The layout kept in `file`, or the defaults when there is none or it
    /// doesn't read.
    pub(crate) fn load(file: PathBuf) -> Self {
        let saved = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            saved,
            file: Some(file),
        }
    }

    /// The defaults, kept nowhere: for tests and snapshots.
    pub(crate) fn in_memory() -> Self {
        Self {
            saved: SavedLayout::default(),
            file: None,
        }
    }

    /// What it holds now.
    pub(crate) const fn saved(&self) -> &SavedLayout {
        &self.saved
    }

    /// Changes it as `change` says, redraws, and saves it soon after.
    ///
    /// Phase 7 step 0 doesn't save; Builder A writes the file, debounced
    /// and atomically.
    pub(crate) fn update(
        &mut self,
        change: impl FnOnce(&mut SavedLayout),
        cx: &mut Context<'_, Self>,
    ) {
        let before = self.saved.clone();
        change(&mut self.saved);
        if self.saved != before {
            cx.notify();
        }
    }

    /// Opens or closes `region` in a window `window_width` wide: below
    /// 1101 px, opening the sidebar or the right panel closes the other
    /// (the design language, §3.1).
    #[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder A implements")]
    pub(crate) fn toggle(
        &mut self,
        region: Region,
        window_width: Pixels,
        cx: &mut Context<'_, Self>,
    ) {
        let _ = (region, window_width, cx);
        unimplemented!("phase 7, Builder A")
    }
}
