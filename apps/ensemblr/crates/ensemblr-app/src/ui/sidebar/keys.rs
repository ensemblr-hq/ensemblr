//! The keyboard in the sidebar's list: each Project header and Workspace
//! row is a tab stop with a handle the sidebar keeps, so a row can show
//! its hover-only controls while the keyboard is on it, and ↑ and ↓ move
//! between rows, scrolling the next into view (the list draws only what is
//! on screen, so the window's own next stop may not be drawn yet).

use std::collections::HashMap;

use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{Context, FocusHandle, KeyDownEvent, Window};

use super::Sidebar;
use crate::model::sidebar::{Row, next_stop};

/// A row the keyboard stops on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Stop {
    /// A Project's header.
    Project(ProjectId),
    /// A Workspace's row, in the pinned group or under its Project.
    Workspace(WorkspaceId, bool),
}

impl Stop {
    /// `row`'s stop, if it takes one.
    const fn of(row: Row) -> Option<Self> {
        match row {
            Row::PinnedHeader => None,
            Row::ProjectHeader { id, .. } => Some(Self::Project(id)),
            Row::Workspace { id, pinned } => Some(Self::Workspace(id, pinned)),
        }
    }
}

/// The handles of the rows the keyboard has been near.
#[derive(Default)]
pub(super) struct RowFocus(HashMap<Stop, FocusHandle>);

impl RowFocus {
    /// `stop`'s handle, made the first time it is asked for.
    pub(super) fn of(&mut self, stop: Stop, cx: &mut gpui::App) -> FocusHandle {
        self.0
            .entry(stop)
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// Forgets the handles of rows no longer listed.
    pub(super) fn keep(&mut self, rows: &[Row]) {
        let listed: Vec<Stop> = rows.iter().copied().filter_map(Stop::of).collect();
        self.0.retain(|stop, _| listed.contains(stop));
    }
}

impl Sidebar {
    /// ↑ or ↓: moves the keyboard from the row holding it to the row
    /// before or after it.
    pub(super) fn arrow(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let forward = match event.keystroke.key.as_str() {
            "down" => true,
            "up" => false,
            _ => return,
        };
        let Some(from) = self.focused_row(window, cx) else {
            return;
        };
        cx.stop_propagation();
        let Some(to) = next_stop(&self.rows, from, forward) else {
            return;
        };
        let Some(stop) = self.rows.get(to).copied().and_then(Stop::of) else {
            return;
        };
        self.list.scroll_to_reveal_item(to);
        let handle = self.row_focus.of(stop, cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// The index of the row the keyboard is on, or on a control inside.
    fn focused_row(&self, window: &Window, cx: &gpui::App) -> Option<usize> {
        self.rows.iter().position(|row| {
            Stop::of(*row)
                .and_then(|stop| self.row_focus.0.get(&stop))
                .is_some_and(|handle| handle.contains_focused(window, cx))
        })
    }
}
