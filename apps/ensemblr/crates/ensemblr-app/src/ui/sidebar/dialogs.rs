//! The dialogs a Workspace's commands open: Rename… with its name ready to
//! edit, Archive… naming what it removes and keeps, Delete… naming what
//! goes for good, a Project's Delete repository…, and the keyboard
//! shortcuts. Cancel, Escape or a click outside does nothing; the frame
//! dims the window behind them (`docs/gpui.md` §Dialogs).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Task,
    Window, div,
};
use gpui_component::button::ButtonVariant;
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
    window.open_alert_dialog(cx, move |alert, window, cx| {
        let (app, input, was) = (app.clone(), shown.clone(), was.clone());
        alert
            .confirm()
            .width(ensemblr_ui::dialog::width(
                ensemblr_ui::dialog::Size::Small,
                window,
            ))
            .title(words::RENAME_TITLE)
            .description(
                v_flex().gap_2().child(Input::new(&input)).child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::RENAME_NOTE),
                ),
            )
            .ok_text(words::RENAME)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let name = input.read(cx).value().trim().to_owned();
                // A Workspace needs a name: an empty one keeps the dialog up.
                if name.is_empty() {
                    return false;
                }
                if name != was {
                    let handle = Some(window.window_handle());
                    app.update(cx, |app, cx| app.rename(id, name, handle, cx).detach());
                }
                true
            })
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
    /// Its red button.
    ok: &'static str,
}

/// The request a confirmed dialog sends.
type Request =
    fn(&AppState, WorkspaceId, Option<AnyWindowHandle>, &mut Context<'_, AppState>) -> Task<bool>;

/// Asks before archiving `workspace`, then archives it.
pub(crate) fn archive(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) {
    let asks = Confirm {
        title: words::archive_title,
        body: words::ARCHIVE_BODY,
        ok: words::ARCHIVE,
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
    let asks = Confirm {
        title: words::delete_title,
        body: words::DELETE_BODY,
        ok: words::DELETE,
    };
    confirm(app, workspace, &asks, AppState::delete, window, cx);
}

/// Asks what `asks` says about `workspace`, its button red, and sends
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
    let (body, ok) = (asks.body, asks.ok);
    window.open_alert_dialog(cx, move |alert, window, _| {
        let app = app.clone();
        alert
            .confirm()
            .width(ensemblr_ui::dialog::width(
                ensemblr_ui::dialog::Size::Small,
                window,
            ))
            .title(title.clone())
            .description(body)
            .ok_text(ok)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| request(app, id, handle, cx).detach());
                true
            })
    });
}

/// Asks before Ensemblr forgets `project`, its folder kept on disk. While
/// it has live Workspaces, which the daemon refuses, it says to archive
/// them first and offers nothing else.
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
    let (live, archived) = ours.fold((0, 0), |(live, archived), workspace| {
        match workspace.lifecycle {
            Lifecycle::Live => (live + 1, archived),
            Lifecycle::Archived => (live, archived + 1),
        }
    });
    if live > 0 {
        window.open_alert_dialog(cx, move |alert, window, _| {
            alert
                .width(ensemblr_ui::dialog::width(
                    ensemblr_ui::dialog::Size::Small,
                    window,
                ))
                .title(title.clone())
                .description(from::delete_blocked(live))
                .ok_text(from::CLOSE)
        });
        return;
    }
    let body = from::delete_body(&path, archived);
    window.open_alert_dialog(cx, move |alert, window, _| {
        let app = app.clone();
        alert
            .confirm()
            .width(ensemblr_ui::dialog::width(
                ensemblr_ui::dialog::Size::Small,
                window,
            ))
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

/// The keyboard shortcuts: the reference, every command's and binding's
/// keys by scope (phase 15, Builder B).
pub(crate) fn shortcuts(window: &mut Window, cx: &mut App) {
    crate::ui::shortcuts::show(None, window, cx);
}
