//! The Work on issue from Linear row in Settings → Integrations → Linear
//! (phase 26): what Linear's custom script file holds, and the button that
//! makes it open issues in Ensemblr.
use ensemblr_client::integrations::{LinearScriptKind, LinearScriptState};
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{note, row};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use crate::model::linear_script::ScriptRow;
use crate::state::app::AppState;
use crate::strings::integrations::linear_script as words;

/// What Linear runs once Ensemblr's entry is in its file, as the command
/// box shows it.
const OPEN_COMMAND: &str = "ensemblr linear open";

/// What a terminal runs to write the entry by hand.
const SETUP_COMMAND: &str = "ensemblr linear setup-script";

/// The row: its words for what the file holds, the command in a command
/// box, and the button for the state.
///
/// `app` is the app's state, `cx` the app.
pub(crate) fn script_row(app: &Entity<AppState>, cx: &App) -> AnyElement {
    let script = &app.read(cx).linear().script;
    let kind = script.state.as_ref().map(|state| &state.kind);
    let description = kind.map_or_else(|| words::CHECKING.get(), words::line);
    div()
        .debug_selector(|| "linear-script-row".to_owned())
        .child(row(
            words::TITLE.get(),
            Some(description.into()),
            control(app, kind, script, cx),
            Some(below(script.state.as_ref(), script.failure.as_ref(), cx)),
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
    let (writing, busy, replaces) = (script.writing, script.busy(), script.confirms());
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
            if replaces {
                replace_confirm(app.clone(), window, cx);
            } else {
                app.update(cx, |app, cx| app.set_up_linear_script(None, cx));
            }
        });
    div()
        .debug_selector(|| "linear-script-set-up".to_owned())
        .child(button)
        .into_any_element()
}

/// What goes under the row's words: the command, why the last request
/// failed, and that Linear has its own switch.
fn below(state: Option<&LinearScriptState>, failure: Option<&String>, cx: &App) -> AnyElement {
    v_flex()
        .gap_2()
        .children(state.map(|state| command_box(state, cx)))
        .children(failure.map(|failure| {
            note(failure.clone(), cx)
                .text_color(cx.theme().danger)
                .into_any_element()
        }))
        .child(turn_on(cx))
        .into_any_element()
}

/// The command box: the terminal command that sets the file up, what
/// Linear runs once it is set up, the other command now there, or the file
/// that can't be read.
fn command_box(state: &LinearScriptState, cx: &App) -> AnyElement {
    let shown: SharedString = match &state.kind {
        LinearScriptKind::Missing => SETUP_COMMAND.into(),
        LinearScriptKind::Ensemblr => OPEN_COMMAND.into(),
        LinearScriptKind::OtherEnsemblr { path } | LinearScriptKind::Other { path } => {
            path.display().to_string().into()
        }
        LinearScriptKind::Unreadable => state.path.display().to_string().into(),
    };
    ensemblr_ui::parts::command_chip("linear-script-command", shown, cx)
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

/// Asks before another command in Linear's file is replaced: the old file
/// is copied to `coding-tools.json.bak` first.
pub(crate) fn replace_confirm(app: Entity<AppState>, window: &mut Window, cx: &mut App) {
    ensemblr_ui::dialog::confirm(
        ensemblr_ui::dialog::Question {
            title: words::REPLACE_TITLE.into(),
            description: words::REPLACE_BODY.into(),
            ok: words::REPLACE.into(),
            variant: gpui_component::button::ButtonVariant::Primary,
        },
        move |cx| app.update(cx, |app, cx| app.set_up_linear_script(None, cx)),
        window,
        cx,
    );
}

#[cfg(test)]
mod script_tests;
