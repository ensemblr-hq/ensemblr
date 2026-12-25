//! The dialogs a Workspace's commands open: Rename… with its name ready to
//! edit, Archive… naming what it removes and keeps, Delete… naming what
//! goes for good, a Project's Delete repository…, and the keyboard
//! shortcuts. Cancel, Escape or a click outside does nothing; the frame
//! dims the window behind them (`docs/gpui.md` §Dialogs).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div,
};

use ensemblr_ui::dialog::{self, Dialog, Question, Size};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::state::app::AppState;
use crate::strings::create_from as from;
use crate::strings::sidebar as words;

/// Asks for `workspace`'s new name and renames it. Answers its field, for
/// the tests.
///
/// The name is selected once the dialog has given its field the keyboard.
pub(crate) fn rename(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let id = workspace.id;
    let was = workspace.name.as_str().to_owned();
    let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
    let view = cx.new(|_| Rename {
        app,
        id,
        was,
        input: input.clone(),
    });
    dialog::open(Size::Small, &view, window, cx);
    let field = input.clone();
    window.defer(cx, move |window, cx| {
        field.update(cx, |input, cx| input.select_all(window, cx));
    });
    input
}

/// The Rename… dialog.
struct Rename {
    app: Entity<AppState>,
    id: WorkspaceId,
    /// The name it had as the dialog opened.
    was: String,
    input: Entity<InputState>,
}

impl Render for Rename {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .probe("rename-dialog")
            .gap_2()
            .child(Input::new(&self.input))
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::RENAME_NOTE),
            )
    }
}

impl Dialog for Rename {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::RENAME_TITLE.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::RENAME.into())
    }

    fn first(&self, cx: &App) -> Option<gpui::FocusHandle> {
        Some(self.input.focus_handle(cx))
    }

    /// A Workspace needs a name: an empty one keeps the dialog up.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let name = input_value(&self.input, cx);
        if name.is_empty() {
            return Task::ready(Ok(false));
        }
        if name != self.was {
            let (id, handle) = (self.id, Some(window.window_handle()));
            self.app
                .update(cx, |app, cx| app.rename(id, name, handle, cx).detach());
        }
        Task::ready(Ok(true))
    }
}

/// What a confirmation says, in `strings::sidebar`'s words.
struct Confirm {
    /// Its title, naming the Workspace.
    title: fn(&str) -> String,
    /// What follows.
    body: &'static str,
    /// Its button.
    ok: &'static str,
    /// The button's look: red only when the work goes for good.
    variant: ButtonVariant,
}

/// The request a confirmed dialog sends.
type Request = fn(
    &mut AppState,
    WorkspaceId,
    Option<AnyWindowHandle>,
    &mut Context<'_, AppState>,
) -> Task<bool>;

/// Asks before archiving `workspace`, then archives it.
pub(crate) fn archive(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) {
    let asks = Confirm {
        title: words::archive_title,
        body: words::ARCHIVE_BODY.get(),
        ok: words::ARCHIVE.get(),
        // The work is kept and History restores it, so nothing here is red.
        variant: ButtonVariant::Primary,
    };
    confirm(app, workspace, &asks, AppState::archive, window, cx);
}

/// Asks before deleting archived `workspace` for good, then deletes it.
pub(crate) fn delete(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) {
    confirm(app, workspace, &delete_asks(), AppState::delete, window, cx);
}

/// Asks as [`delete`] does, for the one ticked Workspace History's bar
/// deletes: the daemon refuses if it was locked after it was ticked.
pub(crate) fn delete_ticked(
    app: Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(summary) = app.read(cx).store().workspace(workspace).cloned() else {
        return;
    };
    let asks = delete_asks();
    confirm(app, &summary, &asks, AppState::delete_unlocked, window, cx);
}

/// What deleting one archived Workspace asks.
fn delete_asks() -> Confirm {
    Confirm {
        title: words::delete_title,
        body: words::DELETE_BODY.get(),
        ok: words::DELETE.get(),
        variant: ButtonVariant::Danger,
    }
}

/// Asks what `asks` says about `workspace`, its button in `asks`'s look, and sends
/// `request` once the user confirms.
fn confirm(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    asks: &Confirm,
    request: Request,
    window: &mut Window,
    cx: &mut App,
) {
    let id = workspace.id;
    let handle = Some(window.window_handle());
    dialog::confirm(
        Question {
            title: (asks.title)(workspace.name.as_str()).into(),
            description: asks.body.into(),
            ok: asks.ok.into(),
            variant: asks.variant,
        },
        move |cx| app.update(cx, |app, cx| request(app, id, handle, cx).detach()),
        window,
        cx,
    );
}

/// Asks before Ensemblr forgets `project`, its folder kept on disk. While
/// it has live Workspaces or locked archived ones, which the daemon
/// refuses, it says what to do first and offers nothing else.
pub(crate) fn delete_project(
    app: Entity<AppState>,
    project: ProjectId,
    window: &mut Window,
    cx: &mut App,
) {
    let state = app.read(cx);
    let Some(info) = state.store().project(project) else {
        return;
    };
    let title = from::delete_title(info.name.as_str());
    let path = info.path.display().to_string();
    let ours = state
        .store()
        .workspaces()
        .filter(|workspace| workspace.project == project);
    let (live, archived, locked) =
        ours.fold(
            (0, 0, 0),
            |(live, archived, locked), workspace| match workspace.lifecycle {
                Lifecycle::Live => (live + 1, archived, locked),
                Lifecycle::Archived => (live, archived + 1, locked + usize::from(workspace.locked)),
            },
        );
    let blocked = if live > 0 {
        Some(from::delete_blocked(live))
    } else {
        (locked > 0).then(|| from::delete_locked(locked))
    };
    if let Some(why) = blocked {
        let title = from::delete_blocked_title(info.name.as_str()).into();
        let view = cx.new(|_| Blocked {
            title,
            why: why.into(),
        });
        dialog::open(Size::Small, &view, window, cx);
        return;
    }
    let handle = Some(window.window_handle());
    let question = Question {
        title: title.into(),
        description: from::delete_body(&path, archived).into(),
        ok: from::DELETE.into(),
        variant: ButtonVariant::Danger,
    };
    dialog::confirm(
        question,
        move |cx| {
            app.update(cx, |app, cx| {
                app.remove_project(project, handle, cx).detach();
            });
        },
        window,
        cx,
    );
}

/// Why a Project can't be forgotten yet.
struct Blocked {
    title: SharedString,
    why: SharedString,
}

impl Render for Blocked {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .probe("delete-repository-dialog")
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(self.why.clone())
    }
}

impl Dialog for Blocked {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }
}

/// The trimmed text in `input`.
fn input_value(input: &Entity<InputState>, cx: &App) -> String {
    input.read(cx).value().trim().to_owned()
}

/// The keyboard shortcuts: the reference, every command's and binding's
/// keys by scope (phase 15, Builder B).
pub(crate) fn shortcuts(window: &mut Window, cx: &mut App) {
    crate::ui::shortcuts::show(None, window, cx);
}
