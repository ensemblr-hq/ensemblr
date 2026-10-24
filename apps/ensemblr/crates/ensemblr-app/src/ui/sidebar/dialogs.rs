//! The dialogs a Workspace's commands open: Rename… with its name ready to
//! edit, Archive… naming what it removes and keeps, Delete… naming what
//! goes for good, and the keyboard shortcuts. Cancel, Escape or a click
//! outside does nothing; the frame dims the window behind them
//! (`docs/gpui.md` §Dialogs).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::WorkspaceId;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _,
    Styled as _, Task, Window, div, px,
};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};

use crate::command::{COMMANDS, Keys};
use crate::state::app::AppState;
use crate::strings::commands::{chord, label};
use crate::strings::sidebar as words;

/// A small dialog's width.
const WIDTH: f32 = 440.;

/// Asks for `workspace`'s new name and renames it.
pub(crate) fn rename(
    app: Entity<AppState>,
    workspace: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) {
    let id = workspace.id;
    let was = workspace.name.as_str().to_owned();
    let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
    input.update(cx, |input, cx| {
        input.focus(window, cx);
        input.select_all(window, cx);
    });
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let (app, input, was) = (app.clone(), input.clone(), was.clone());
        alert
            .confirm()
            .width(px(WIDTH))
            .title(words::RENAME_TITLE)
            .description(
                v_flex().gap_2().child(Input::new(&input)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(words::RENAME_NOTE),
                ),
            )
            .ok_text(words::RENAME)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let name = input.read(cx).value().trim().to_owned();
                if !name.is_empty() && name != was {
                    let handle = Some(window.window_handle());
                    app.update(cx, |app, cx| app.rename(id, name, handle, cx).detach());
                }
                true
            })
    });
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
    window.open_alert_dialog(cx, move |alert, _, _| {
        let app = app.clone();
        alert
            .confirm()
            .width(px(WIDTH))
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

/// Every command with a chord that means one thing app-wide, and its keys.
pub(crate) fn shortcuts(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, cx| {
        let rows = COMMANDS.iter().filter_map(|command| match command.keys {
            Keys::Global(keys) => Some(
                h_flex()
                    .h(px(26.))
                    .gap_3()
                    .justify_between()
                    .text_sm()
                    .child(label(command.id))
                    .child(ensemblr_ui::parts::keycap(chord(keys), cx)),
            ),
            Keys::None | Keys::Context(..) => None,
        });
        alert
            .width(px(WIDTH))
            .title(words::SHORTCUTS_TITLE)
            .description(v_flex().children(rows).into_any_element())
            .ok_text(words::CLOSE)
    });
}
