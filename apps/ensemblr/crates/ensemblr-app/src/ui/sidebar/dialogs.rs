//! The dialogs a Workspace's commands open: Rename… with its name ready to
//! edit, Archive… naming what it removes and keeps, Delete… naming what
//! goes for good, a Project's Delete repository…, and the keyboard
//! shortcuts. Cancel, Escape or a click outside does nothing; the frame
//! dims the window behind them (`docs/gpui.md` §Dialogs).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Task,
    Window, div,
};
use std::rc::Rc;

use ensemblr_ui::dialog::{self, Kind, Size};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, WindowExt as _, v_flex};

use crate::state::app::AppState;
use crate::strings::create_from as from;
use crate::strings::sidebar as words;

/// Asks for `workspace`'s new name and renames it. Answers its field, for
/// the tests.
pub(crate) fn rename(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let id = workspace.id;
    let was = workspace.name.as_str().to_owned();
    let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
    let shown = input.clone();
    let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
        let name = input_value(&shown, cx);
        // A Workspace needs a name: an empty one keeps the dialog up.
        if name.is_empty() {
            return false;
        }
        if name != was {
            let handle = Some(window.window_handle());
            app.update(cx, |app, cx| app.rename(id, name, handle, cx).detach());
        }
        true
    });
    let field = input.clone();
    dialog::open(Kind::Form, Size::Small, window, cx, move |dialog, _, cx| {
        let (on_ok, on_click) = (Rc::clone(&submit), Rc::clone(&submit));
        let ok = Button::new("rename-ok")
            .primary()
            .dense()
            .label(words::RENAME)
            .on_click(move |_, window, cx| {
                if on_click(window, cx) {
                    window.close_dialog(cx);
                }
            });
        let body = v_flex()
            .probe("rename-dialog")
            .gap_2()
            .child(Input::new(&field))
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::RENAME_NOTE),
            );
        (
            words::RENAME_TITLE.into(),
            dialog
                .child(body)
                .footer(dialog::footer(words::CANCEL, ok, false))
                .on_ok(move |_, window, cx| on_ok(window, cx)),
        )
    });
    // After opening: the dialog takes the keyboard for itself as it opens.
    input.update(cx, |input, cx| {
        input.focus(window, cx);
        input.select_all(window, cx);
    });
    input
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
    /// Its probe, so a snapshot scene can tell it from the others.
    probe: &'static str,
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
        probe: "archive-dialog",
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
        probe: "delete-dialog",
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
    let title = (asks.title)(workspace.name.as_str());
    let (body, ok, variant, probe) = (asks.body, asks.ok, asks.variant, asks.probe);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let app = app.clone();
        alert
            .probe(probe)
            .confirm()
            .title(title.clone())
            .description(body)
            .ok_text(ok)
            .ok_variant(variant)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| request(app, id, handle, cx).detach());
                true
            })
    });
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
        let title = from::delete_blocked_title(info.name.as_str());
        dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
            alert
                .probe("delete-repository-dialog")
                .title(title.clone())
                .description(why.clone())
                .ok_text(from::CLOSE)
        });
        return;
    }
    let body = from::delete_body(&path, archived);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let app = app.clone();
        alert
            .probe("delete-repository-dialog")
            .confirm()
            .title(title.clone())
            .description(body.clone())
            .ok_text(from::DELETE)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| {
                    app.remove_project(project, handle, cx).detach();
                });
                true
            })
    });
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
