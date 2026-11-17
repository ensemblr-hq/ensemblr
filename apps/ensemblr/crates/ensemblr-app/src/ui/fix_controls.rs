//! The buttons and the progress of an Install or a Sign-in under a check
//! (phase 20 §D): the way to start one with the line that names what runs
//! and where it comes from, a run in progress with Stop and its output, the
//! code `gh` waits on, and a failure with its last lines, the command to
//! run by hand and a way to try again or clear it.
//!
//! What to show is [`crate::model::fix_row::plan`]'s choice; this draws it.
//! The buttons dispatch [`StartFix`] and [`StopFix`], which the Main window
//! answers (`command::fixes`).

use ensemblr_core::activity::Mark;
use ensemblr_core::setup::{FixKind, FixRun, Program, RunState};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::command::fixes::{StartFix, StopFix};
use crate::model::fix_row::{Choice, Plan};
use crate::state::prefs::Prefs;
use crate::strings::fixes as words;
use crate::ui::status_mark::status_mark;

/// The tallest the output grows before it scrolls.
const OUTPUT_HEIGHT: f32 = 180.;

/// `plan` drawn under the row `key` names; nothing for the Fixes the user
/// takes, which the row draws itself.
pub(crate) fn controls(plan: &Plan, key: &str, cx: &App) -> Option<AnyElement> {
    match plan {
        Plan::Taken => None,
        Plan::Offer {
            program,
            kind,
            choices,
        } => Some(offer(*program, *kind, choices, key, cx)),
        Plan::Run { run, copy } => Some(run_view(run, copy.as_deref(), key, cx)),
    }
}

/// Whether `plan` replaces the row's own Install and Sign-in buttons.
pub(crate) const fn replaces_buttons(plan: &Plan) -> bool {
    !matches!(plan, Plan::Taken)
}

/// The buttons that start one, and what the main way runs.
fn offer(program: Program, kind: FixKind, choices: &[Choice], key: &str, cx: &App) -> AnyElement {
    let buttons = choices.iter().enumerate().map(|(n, choice)| {
        let way = choice.way;
        let button = Button::new(SharedString::from(format!("{key}-start-{n}")))
            .dense()
            .label(choice.label.clone())
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(StartFix { program, kind, way }), cx);
            });
        if n == 0 {
            button.outline()
        } else {
            // A second choice says what it runs on hover.
            button
                .ghost()
                .tip(Tip::code(format!("{} ({})", choice.runs, choice.from)))
        }
    });
    v_flex()
        .gap_1()
        .child(h_flex().flex_wrap().gap_2().pt_0p5().children(buttons))
        .children(choices.first().map(|main| source(main, cx)))
        .into_any_element()
}

/// The line under the button: what runs, and where it comes from.
fn source(choice: &Choice, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_x_1()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(words::RUNS)
        .child(
            div()
                .min_w_0()
                .font_family(cx.theme().mono_font_family.clone())
                .child(choice.runs.clone()),
        )
        .child(format!("{} {}", words::FROM, choice.from))
        .into_any_element()
}

/// A run: going on, waiting on the user, or failed.
fn run_view(run: &FixRun, copy: Option<&str>, key: &str, cx: &App) -> AnyElement {
    let program = run.program;
    let open = Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).details_open(program));
    let body = match &run.state {
        RunState::Failed { message, lines } => failure(run, message, lines, copy, key, cx),
        RunState::Code { code, url } => waiting_on_code(run, code, url, key, cx),
        RunState::Running | RunState::WaitingForBrowser => progress(run, key, cx),
    };
    v_flex()
        .gap_1()
        .pt_0p5()
        .child(body)
        .when(open, |column| column.child(output(&run.details, key, cx)))
        .into_any_element()
}

/// "Installing…" with Stop, and the output's toggle.
fn progress(run: &FixRun, key: &str, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(status_mark(Mark::Working, cx))
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::working(run.program, run.kind, &run.state)),
        )
        .child(stop(run.program, key))
        .child(details_toggle(run, key, cx))
        .into_any_element()
}

/// `gh`'s code, to type on its page: Copy, Open and Stop.
fn waiting_on_code(run: &FixRun, code: &str, url: &str, key: &str, cx: &App) -> AnyElement {
    let (copied, opened) = (code.to_owned(), url.to_owned());
    v_flex()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::CODE_HEAD),
        )
        .child(
            div()
                .id(SharedString::from(format!("{key}-code")))
                .font_family(cx.theme().mono_font_family.clone())
                .text_heading()
                .font_weight(FontWeight::SEMIBOLD)
                .child(code.to_owned()),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("{key}-copy-code")))
                        .outline()
                        .dense()
                        .label(words::COPY_CODE)
                        .on_click(move |_, window, cx| {
                            crate::ui::setup::copy_text(&copied, window, cx);
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("{key}-open-page")))
                        .outline()
                        .dense()
                        .label(words::OPEN_PAGE)
                        .tip(Tip::code(url.to_owned()))
                        .on_click(move |_, _, cx| cx.open_url(&opened)),
                )
                .child(stop(run.program, key))
                .child(details_toggle(run, key, cx)),
        )
        .into_any_element()
}

/// What went wrong, the last lines and what to do: run it by hand, try
/// again, or clear it.
fn failure(
    run: &FixRun,
    message: &str,
    lines: &[String],
    copy: Option<&str>,
    key: &str,
    cx: &App,
) -> AnyElement {
    let (program, kind, way) = (run.program, run.kind, run.way);
    v_flex()
        .gap_1()
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().danger)
                .child(message.to_owned()),
        )
        .when(!lines.is_empty(), |column| {
            column.child(output(lines, &format!("{key}-last"), cx))
        })
        .children(copy.map(|command| {
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::RUN_YOURSELF),
                )
                .child(command_line(command, key, cx))
        }))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("{key}-again")))
                        .outline()
                        .dense()
                        .label(words::TRY_AGAIN)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(StartFix { program, kind, way }), cx);
                        }),
                )
                .child(details_toggle(run, key, cx))
                .child(
                    Button::new(SharedString::from(format!("{key}-dismiss")))
                        .ghost()
                        .dense()
                        .label(words::DISMISS)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(StopFix { program }), cx);
                        }),
                ),
        )
        .into_any_element()
}

/// A command in the code face with its Copy.
fn command_line(command: &str, key: &str, cx: &App) -> AnyElement {
    let copied = command.to_owned();
    h_flex()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px_2()
                .py_1()
                .rounded_md()
                .bg(cx.theme().muted)
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .child(command.to_owned()),
        )
        .child(
            Button::new(SharedString::from(format!("{key}-copy-command")))
                .ghost()
                .dense()
                .label(words::COPY_COMMAND)
                .on_click(move |_, window, cx| crate::ui::setup::copy_text(&copied, window, cx)),
        )
        .into_any_element()
}

/// Stop, for a run that goes on.
fn stop(program: Program, key: &str) -> Button {
    Button::new(SharedString::from(format!("{key}-stop")))
        .ghost()
        .dense()
        .label(words::STOP)
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(StopFix { program }), cx);
        })
}

/// Show details or Hide details, for a run with output.
fn details_toggle(run: &FixRun, key: &str, cx: &App) -> AnyElement {
    let program = run.program;
    let open = Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).details_open(program));
    Button::new(SharedString::from(format!("{key}-details")))
        .ghost()
        .dense()
        .label(if open {
            words::HIDE_DETAILS
        } else {
            words::SHOW_DETAILS
        })
        .on_click(move |_, _, cx| {
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| setup.toggle_details(program, cx));
            }
        })
        .into_any_element()
}

/// Lines a program printed, in the code face on the sunken step; it
/// scrolls when it grows tall.
fn output(lines: &[String], key: &str, cx: &App) -> AnyElement {
    let body = v_flex()
        .id(SharedString::from(format!("{key}-output")))
        .max_h(px(OUTPUT_HEIGHT))
        .overflow_y_scroll()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(cx.theme().muted)
        .font_family(cx.theme().mono_font_family.clone())
        .text_small();
    if lines.is_empty() {
        return body
            .text_color(cx.theme().muted_foreground)
            .child(words::NO_OUTPUT)
            .into_any_element();
    }
    body.children(lines.iter().map(|line| div().child(line.clone())))
        .into_any_element()
}
