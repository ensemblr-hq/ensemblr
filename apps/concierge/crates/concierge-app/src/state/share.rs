//! [`SharePickerState`]: the Share picker's view model (ADR 0039). It holds
//! what another app shared, what the user typed to find a Task, the row
//! they are on and the Project a new Task goes in. Picking a row hands the
//! Share to [`AppState`], which opens the Task with it in the Composer as a
//! draft. Nothing is ever sent from here.

use concierge_core::{ProjectId, Share};
use ensemblr_lang::Msg;
use gpui::{App, Context, Entity, EventEmitter, Subscription};

use crate::model::share::{PickerRow, project_after, rows};
use crate::state::app::AppState;
use crate::words::msg;

/// What the picker says when there is nothing to put in a Composer.
const NOTHING: Msg = msg("app-theres-nothing-to-share");

/// What the picker says when reading the selection found no text.
pub(crate) const NO_SELECTION: Msg = msg("app-no-text-is-selected-and-the-clipboard");

/// The Share went to a Task; the picker can close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Picked;

/// Whether the picker is waiting to read the text selected on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionRead {
    /// It didn't come for the selection.
    NotAsked,
    /// It reads the selection once it has the keyboard: on Wayland only the
    /// focused client gets it.
    Waiting,
    /// It has read it.
    Done,
}

/// The Share picker's view model.
pub(crate) struct SharePickerState {
    app: Entity<AppState>,
    share: Share,
    selection: SelectionRead,
    query: String,
    /// The row Enter picks, counted in the rows for `query`.
    selected: usize,
    /// The Project a new Task goes in; `None` starts a Chat.
    project: Option<ProjectId>,
    /// Why the last pick didn't go through.
    problem: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Picked> for SharePickerState {}

impl SharePickerState {
    /// A picker for `share`, which also reads the text selected on screen
    /// when `for_selection`.
    pub(crate) fn new(
        app: Entity<AppState>,
        share: Share,
        for_selection: bool,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        // New Tasks, renamed ones and Projects change the rows.
        let subscriptions = vec![cx.observe(&app, |_, _, cx| cx.notify())];
        Self {
            app,
            share,
            selection: if for_selection {
                SelectionRead::Waiting
            } else {
                SelectionRead::NotAsked
            },
            query: String::new(),
            selected: 0,
            project: None,
            problem: None,
            _subscriptions: subscriptions,
        }
    }

    /// The rows for what the user typed.
    pub(crate) fn rows(&self, cx: &App) -> Vec<PickerRow> {
        let app = self.app.read(cx);
        rows(app.tasks(), app.projects(), &self.query)
    }

    /// The row Enter picks, within `count` rows.
    pub(crate) fn selected(&self, count: usize) -> usize {
        self.selected.min(count.saturating_sub(1))
    }

    /// Takes in what the user typed in the search field.
    pub(crate) fn set_query(&mut self, query: &str, cx: &mut Context<'_, Self>) {
        if self.query == query {
            return;
        }
        query.clone_into(&mut self.query);
        self.selected = 0;
        cx.notify();
    }

    /// Moves the selected row by `delta`, wrapping around the ends.
    pub(crate) fn move_selection(&mut self, delta: isize, cx: &mut Context<'_, Self>) {
        let Ok(count) = isize::try_from(self.rows(cx).len()) else {
            return;
        };
        if count == 0 {
            return;
        }
        let at = isize::try_from(self.selected).unwrap_or(0).min(count - 1);
        self.selected = usize::try_from((at + delta).rem_euclid(count)).unwrap_or(0);
        cx.notify();
    }

    /// Moves the Project a new Task goes in `step` places along: no
    /// Project, then each Project in the sidebar's order.
    pub(crate) fn cycle_project(&mut self, step: isize, cx: &mut Context<'_, Self>) {
        self.project = project_after(self.app.read(cx).projects(), self.project, step);
        cx.notify();
    }

    /// Adds what another app shared while the picker was open.
    pub(crate) fn add(&mut self, share: Share, cx: &mut Context<'_, Self>) {
        self.share = std::mem::take(&mut self.share).merged(share);
        self.problem = None;
        cx.notify();
    }

    /// Asks to read the selection again, as a second press of the shortcut
    /// does.
    pub(crate) fn read_selection_again(&mut self, cx: &mut Context<'_, Self>) {
        self.selection = SelectionRead::Waiting;
        cx.notify();
    }

    /// Reads the text selected on screen, or the clipboard's when nothing
    /// is selected, once, if the picker came for it. Call it when the
    /// picker has the keyboard.
    pub(crate) fn read_selection(&mut self, cx: &mut Context<'_, Self>) {
        if self.selection != SelectionRead::Waiting {
            return;
        }
        self.selection = SelectionRead::Done;
        let text = |item: Option<gpui::ClipboardItem>| {
            item.and_then(|item| item.text())
                .filter(|text| !text.trim().is_empty())
        };
        // Linux has a selection apart from the clipboard; macOS has only the
        // clipboard.
        #[cfg(target_os = "linux")]
        let selected = text(cx.read_from_primary());
        #[cfg(not(target_os = "linux"))]
        let selected = None;
        let read = selected.or_else(|| text(cx.read_from_clipboard()));
        match read {
            Some(read) => self.add(Share::new().with_text(&read), cx),
            None if self.share.is_empty() => {
                self.problem = Some(NO_SELECTION.to_string());
                cx.notify();
            }
            None => cx.notify(),
        }
    }

    /// Picks the selected row.
    pub(crate) fn pick_selected(&mut self, cx: &mut Context<'_, Self>) {
        let rows = self.rows(cx);
        if let Some(row) = rows.get(self.selected(rows.len())).copied() {
            self.pick(row, cx);
        }
    }

    /// Hands the Share to `row`'s Task, or to a new one, and says it was
    /// picked. Says why not instead when there is nothing to share or no
    /// Task can start now.
    pub(crate) fn pick(&mut self, row: PickerRow, cx: &mut Context<'_, Self>) {
        // A key pressed in the picker means it has the keyboard, whether or
        // not the desktop said so: read the selection, and let the user see
        // it before anything goes anywhere.
        if self.selection == SelectionRead::Waiting {
            self.read_selection(cx);
            return;
        }
        if self.share.is_empty() {
            self.problem = Some(NOTHING.to_string());
            cx.notify();
            return;
        }
        let share = self.share.clone();
        match row {
            PickerRow::NewTask => {
                if let Some(refusal) = self.app.read(cx).new_task_refusal() {
                    self.problem = Some(refusal.to_owned());
                    cx.notify();
                    return;
                }
                let project = self.project;
                self.app.update(cx, |app, cx| {
                    app.share_to_new_task(project, share, cx);
                });
            }
            PickerRow::Task(task) => {
                self.app
                    .update(cx, |app, cx| app.share_to_task(task, share, cx));
            }
        }
        cx.emit(Picked);
    }

    /// Says why the Share came back to the picker.
    pub(crate) fn refuse(&mut self, problem: String, cx: &mut Context<'_, Self>) {
        self.problem = Some(problem);
        cx.notify();
    }

    pub(crate) const fn share(&self) -> &Share {
        &self.share
    }

    pub(crate) const fn selection(&self) -> SelectionRead {
        self.selection
    }

    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use concierge_client::{ProjectInfo, TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, Share, TaskId};
    use gpui::{AppContext as _, ClipboardItem, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    #[cfg(target_os = "linux")]
    use super::SelectionRead;
    use super::{NO_SELECTION, Picked, SharePickerState};
    use crate::model::share::PickerRow;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};

    fn task(n: u8, title: &str, last_activity: u64) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: Some(title.to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    fn picker(
        share: Share,
        for_selection: bool,
        cx: &mut TestAppContext,
    ) -> (Entity<SharePickerState>, Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![
                    task(1, "Receipts", 20),
                    task(2, "Garden", 10),
                ])),
                cx,
            );
            app.projects_loaded(
                vec![ProjectInfo {
                    id: "0190f0e2-6c1e-7b1a-9f00-100000000001"
                        .parse::<ProjectId>()
                        .unwrap(),
                    name: "Taxes".to_owned(),
                    folders: Vec::new(),
                    read_only: Vec::new(),
                    conflicts: Vec::new(),
                    places: Vec::new(),
                    account: concierge_core::AccountChoice::ThisMachineOnly,
                    ensemblr_projects: Vec::new(),
                }],
                cx,
            );
        });
        let state = cx.new(|cx| SharePickerState::new(app.clone(), share, for_selection, cx));
        (state, app, runtime)
    }

    fn picked(state: &Entity<SharePickerState>, cx: &mut TestAppContext) -> Rc<Cell<bool>> {
        let heard = Rc::new(Cell::new(false));
        let hearing = heard.clone();
        cx.update(|cx| {
            cx.subscribe(state, move |_, _: &Picked, _| hearing.set(true))
                .detach();
        });
        heard
    }

    #[gpui::test]
    fn picking_a_task_hands_it_the_share_and_opens_it(cx: &mut TestAppContext) {
        let (state, app, _runtime) = picker(Share::new().with_text("hello"), false, cx);
        let heard = picked(&state, cx);
        let receipts = task(1, "", 0).id;

        state.update(cx, |state, cx| {
            state.set_query("receipts", cx);
            state.pick_selected(cx);
        });

        assert!(heard.get());
        app.update(cx, |app, _| {
            assert_eq!(app.selected(), Some(receipts));
            assert_eq!(app.take_draft(receipts).unwrap().text(), "hello");
        });
    }

    #[gpui::test]
    fn the_selection_wraps_and_typing_starts_it_over(cx: &mut TestAppContext) {
        let (state, _app, _runtime) = picker(Share::new().with_text("x"), false, cx);

        state.update(cx, |state, cx| {
            state.move_selection(-1, cx);
            let rows = state.rows(cx);
            assert_eq!(
                rows[state.selected(rows.len())],
                PickerRow::Task(task(2, "", 0).id)
            );
            state.set_query("garden", cx);
            assert_eq!(state.selected(state.rows(cx).len()), 0);
        });
    }

    #[gpui::test]
    fn tab_moves_a_new_tasks_project_along(cx: &mut TestAppContext) {
        let (state, _app, _runtime) = picker(Share::new().with_text("x"), false, cx);

        state.update(cx, |state, cx| {
            state.cycle_project(1, cx);
            assert!(state.project().is_some());
            state.cycle_project(1, cx);
            assert_eq!(state.project(), None);
        });
    }

    #[gpui::test]
    fn nothing_to_share_is_said_and_nothing_is_picked(cx: &mut TestAppContext) {
        let (state, app, _runtime) = picker(Share::new(), false, cx);
        let heard = picked(&state, cx);

        state.update(cx, |state, cx| {
            state.pick(PickerRow::Task(task(1, "", 0).id), cx);
        });

        assert!(!heard.get());
        state.read_with(cx, |state, _| assert!(state.problem().is_some()));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
    }

    #[cfg(target_os = "linux")]
    #[gpui::test]
    fn the_selection_is_read_once_the_picker_has_the_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.write_to_primary(ClipboardItem::new_string("selected words".to_owned()));
            cx.write_to_clipboard(ClipboardItem::new_string("copied".to_owned()));
        });
        let (state, _app, _runtime) = picker(Share::new(), true, cx);
        let heard = picked(&state, cx);

        // Enter before the selection is read does nothing.
        state.update(cx, SharePickerState::pick_selected);
        assert!(!heard.get());

        state.update(cx, |state, cx| {
            state.read_selection(cx);
            state.read_selection(cx);
        });

        state.read_with(cx, |state, _| {
            assert_eq!(state.selection(), SelectionRead::Done);
            assert_eq!(state.share().text(), "selected words");
        });
    }

    #[gpui::test]
    fn the_clipboard_stands_in_for_an_empty_selection(cx: &mut TestAppContext) {
        cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("copied".to_owned())));
        let (state, _app, _runtime) = picker(Share::new(), true, cx);

        state.update(cx, SharePickerState::read_selection);

        state.read_with(cx, |state, _| assert_eq!(state.share().text(), "copied"));
    }

    #[gpui::test]
    fn no_selection_and_an_empty_clipboard_say_so(cx: &mut TestAppContext) {
        let (state, _app, _runtime) = picker(Share::new(), true, cx);

        state.update(cx, SharePickerState::read_selection);

        state.read_with(cx, |state, _| {
            assert_eq!(state.problem(), Some(NO_SELECTION.get()));
        });
    }
}
