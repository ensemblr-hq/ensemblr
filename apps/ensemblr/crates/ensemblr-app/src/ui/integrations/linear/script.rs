//! The Work on issue from Linear row in Settings → Integrations → Linear
//! (phase 26): what Linear's custom script file holds, and the button that
//! makes it open issues in Ensemblr.
use std::path::Path;

use ensemblr_client::integrations::LinearScriptKind;
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{note, row};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use crate::model::linear_script::ScriptRow;
use crate::state::app::AppState;
use crate::state::linear_script::{Asker, ReplaceQuestion};
use crate::strings::integrations::linear_script as words;

/// The row: its words for what the file holds, any path in them as plain
/// prose, and the button for the state.
///
/// `app` is the app's state, `cx` the app.
pub(crate) fn script_row(app: &Entity<AppState>, cx: &App) -> AnyElement {
    let script = &app.read(cx).linear().script;
    let kind = script.state.as_ref().map(|state| &state.kind);
    let description = script
        .state
        .as_ref()
        .map_or_else(|| words::CHECKING.get().to_owned(), words::line);
    div()
        .debug_selector(|| "linear-script-row".to_owned())
        .child(row(
            words::TITLE.get(),
            Some(description.into()),
            control(app, kind, script, cx),
            Some(below(script.failure.as_ref(), cx)),
            cx,
        ))
        .probe("linear-script-row")
        .into_any_element()
}

/// The button: its words by what the file holds, off while a request is on
/// its way, and absent while nothing is known or the file can't be written.
fn control(
    app: &Entity<AppState>,
    kind: Option<&LinearScriptKind>,
    script: &ScriptRow,
    cx: &App,
) -> AnyElement {
    let (writing, busy) = (script.writing, script.busy());
    let other = script.other_command().map(Path::to_path_buf);
    let Some(label) = kind.and_then(words::button) else {
        return h_flex().into_any_element();
    };
    let fresh = matches!(kind, Some(LinearScriptKind::Missing));
    let app = app.clone();
    let button = Button::new("linear-script-set-up")
        .when_else(
            fresh,
            |button: Button| button.primary_action(!busy, cx),
            |button| button.outline().disabled(busy),
        )
        .dense()
        .label(if writing { words::WORKING.get() } else { label })
        .on_click(move |_, window, cx| {
            let asker = Asker::Row(window.window_handle());
            match &other {
                Some(path) => replace_confirm(app.clone(), path, asker, window, cx),
                None => app.update(cx, |app, cx| app.set_up_linear_script(asker, false, cx)),
            }
        });
    div()
        .debug_selector(|| "linear-script-set-up".to_owned())
        .child(button)
        .into_any_element()
}

/// What goes under the row's words: why the last request failed, and that
/// Linear has its own switch.
fn below(failure: Option<&String>, cx: &App) -> AnyElement {
    v_flex()
        .gap_2()
        .children(failure.map(|failure| {
            note(failure.clone(), cx)
                .text_color(cx.theme().danger)
                .into_any_element()
        }))
        .child(turn_on(cx))
        .into_any_element()
}

/// The note that Custom script is also a switch in Linear's settings, and
/// the way there.
fn turn_on(cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .child(note(words::TURN_ON.get(), cx))
        .child(
            Button::new("linear-script-open-linear")
                .link()
                .label(words::OPEN_LINEAR.get())
                .tip(Tip::code(words::LINEAR_SETTINGS_URL))
                .on_click(|_, _, cx| cx.open_url(words::LINEAR_SETTINGS_URL)),
        )
        .into_any_element()
}

/// Opens the replace question in `window` whenever the state raises one for
/// a write that window asked for.
///
/// `app` is the app's state, `window` the window `cx`'s view lives in, `cx`
/// the view's context. Returns the subscription, which the view keeps for
/// as long as it lives.
pub(crate) fn ask_when_refused<V: 'static>(
    app: &Entity<AppState>,
    window: &Window,
    cx: &mut Context<'_, V>,
) -> Subscription {
    let handle = window.window_handle();
    cx.subscribe_in(
        app,
        window,
        move |_, app, question: &ReplaceQuestion, window, cx| {
            if question.asker.window() == handle {
                replace_confirm(app.clone(), &question.path, question.asker, window, cx);
            }
        },
    )
}

/// Asks before another program's command in Linear's file is replaced: the
/// file is copied to `coding-tools.json.bak` first, and the question names
/// the command's path. Writes with `replace` only when the user accepts.
///
/// `app` is the app's state, `path` the other command's path, `asker` who
/// asks for the write, `window` the window the question opens in, `cx` the
/// app.
pub(crate) fn replace_confirm(
    app: Entity<AppState>,
    path: &Path,
    asker: Asker,
    window: &mut Window,
    cx: &mut App,
) {
    ensemblr_ui::dialog::confirm(
        ensemblr_ui::dialog::Question {
            title: words::REPLACE_TITLE.into(),
            description: words::replace_body(path).into(),
            ok: words::REPLACE.into(),
            variant: gpui_component::button::ButtonVariant::Primary,
        },
        move |cx| app.update(cx, |app, cx| app.set_up_linear_script(asker, true, cx)),
        window,
        cx,
    );
}

#[cfg(test)]
mod script_tests;
