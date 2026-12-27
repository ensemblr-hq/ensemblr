//! How [`AppState`] lays out the Main window: the sidebar and each Task's
//! Outputs panel, shown or hidden, each Project collapsed or expanded, and
//! the tab each Automation shows, kept in the layout file between runs with
//! the last answer to the star invite.

use std::sync::Arc;

use concierge_core::{AutomationId, ProjectId, TaskId};
use ensemblr_ui::star_invite;
use gpui::{AppContext as _, Context};

use super::AppState;
use crate::layout::{Layout, LayoutFile};
use crate::model::automations::tabs::AutomationTab;

/// How wide a Main window has to be to keep the sidebar beside a Task: in a
/// narrower one the sidebar folds away until the user opens it.
pub(crate) const SIDEBAR_ROOM: f32 = 1024.;

/// The sidebar in a window narrower than [`SIDEBAR_ROOM`].
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct SidebarFold {
    /// Whether the Main window is that narrow.
    narrow: bool,
    /// Whether the user opened the folded sidebar anyway.
    opened: bool,
}

impl AppState {
    /// Whether the sidebar shows: as the layout says, except in a window
    /// too narrow for it, where it folds away until the user opens it. The
    /// saved layout is for windows it fits.
    pub(crate) const fn sidebar_shown(&self) -> bool {
        if self.sidebar_fold.narrow {
            self.sidebar_fold.opened
        } else {
            !self.layout.sidebar_hidden()
        }
    }

    /// Notes how wide the Main window is, as it draws. Widening it past
    /// [`SIDEBAR_ROOM`] forgets a folded sidebar the user opened.
    pub(crate) fn fit_window(&mut self, width: f32) {
        let narrow = width < SIDEBAR_ROOM;
        if narrow != self.sidebar_fold.narrow {
            self.sidebar_fold = SidebarFold {
                narrow,
                opened: false,
            };
        }
    }

    /// Lays the Main window out as `file` says, and keeps every change there
    /// from now on. A file the UI can't read leaves the default layout, and
    /// the next change writes over it. A missing one is the app's first
    /// launch, and is written at once so that the next launch finds it.
    pub(crate) fn restore_layout(&mut self, file: LayoutFile, cx: &mut Context<'_, Self>) {
        match file.load() {
            Ok(layout) => self.layout = layout,
            Err(error) => tracing::warn!(
                path = %file.path().display(),
                %error,
                "couldn't read the Main window's layout; starting with everything shown"
            ),
        }
        self.launched_before = file.path().exists();
        self.layout_file = Some(Arc::new(file));
        if self.launched_before {
            cx.notify();
        } else {
            self.change_layout(self.layout.clone(), cx);
        }
    }

    /// Whether the user is to be asked for a star now: they haven't answered
    /// this round, this isn't the app's first launch, and the daemon has said
    /// that nothing needs setting up, with no Setup screen in this run
    /// (ADR 0286).
    pub(crate) const fn star_invite_due(&self) -> bool {
        self.launched_before
            && self.claude.is_some()
            && !self.showed_setup
            && star_invite::due(self.layout.star_invite())
    }

    /// Keeps, through `cx`, that the user answered the star invite.
    pub(crate) fn star_invite_answered(&mut self, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.answer_star_invite(star_invite::ROUND), cx);
    }

    /// How the Main window is laid out.
    pub(crate) const fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Shows the sidebar if it is hidden, and hides it if it is shown. A
    /// folded one opens and closes without changing the saved layout.
    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<'_, Self>) {
        if self.sidebar_fold.narrow {
            self.sidebar_fold.opened = !self.sidebar_fold.opened;
            cx.notify();
        } else {
            self.change_layout(self.layout.toggle_sidebar(), cx);
        }
    }

    /// Shows `task`'s Outputs panel if it is hidden, and hides it if it is
    /// shown.
    pub(crate) fn toggle_outputs(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.toggle_outputs(task), cx);
    }

    /// Expands `project` in the sidebar if it is collapsed, and collapses it
    /// if it is expanded.
    pub(crate) fn toggle_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.toggle_project(project), cx);
    }

    /// Keeps `tab` as the one `automation` opens on next time.
    pub(crate) fn show_automation_tab(
        &mut self,
        automation: AutomationId,
        tab: AutomationTab,
        cx: &mut Context<'_, Self>,
    ) {
        if self.layout.automation_tab(automation) != tab {
            self.change_layout(self.layout.show_automation_tab(automation, tab), cx);
        }
    }

    /// Forgets the tabs of the Automations the daemon no longer lists.
    pub(super) fn forget_deleted_automation_tabs(&mut self, cx: &mut Context<'_, Self>) {
        let kept = self
            .layout
            .keep_automation_tabs(|automation| self.automations().get(automation).is_some());
        if kept != self.layout {
            self.change_layout(kept, cx);
        }
    }

    /// Takes `layout` and writes it to the layout file, off the UI thread.
    fn change_layout(&mut self, layout: Layout, cx: &mut Context<'_, Self>) {
        self.layout = layout;
        cx.notify();
        let Some(file) = self.layout_file.clone() else {
            return;
        };
        self.layout_changes += 1;
        let change = self.layout_changes;
        let layout = self.layout.clone();
        cx.background_spawn(async move {
            if let Err(error) = file.save(change, &layout) {
                tracing::warn!(
                    path = %file.path().display(),
                    %error,
                    "couldn't save the Main window's layout"
                );
            }
        })
        .detach();
    }
}
