//! The buttons and the progress of an Install or a Sign-in under a check
//! (phase 20 §D): the way to start one with the line that says what it does
//! and where it comes from, a run in progress with Stop and its output, the
//! code `gh` or Muse Code waits on, and a failure with its last lines, the command to
//! run by hand and a way to try again or clear it. Commands, codes and
//! output are `ensemblr_ui::commands`' boxes, never prose.
//!
//! What to show is [`crate::model::fix_row::plan`]'s choice; this draws it.
//! The buttons dispatch [`StartFix`] and [`StopFix`], which the Main window
//! answers (`command::fixes`).

use ensemblr_core::HarnessId;
use ensemblr_core::activity::Mark;
use ensemblr_core::setup::{FixKind, FixRun, Program, RunState};
use ensemblr_ui::parts::{Dense as _, code_chip, command_chip, output_box};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use ensemblr_core::forge::Forge;

use crate::command::fixes::{RunInTerminal, StartFix, StopFix};
use crate::model::fix_row::{Choice, HostSignIn, Plan};
use crate::state::prefs::Prefs;
use crate::strings::fixes as words;
use crate::ui::status_mark::status_mark;

/// `plan` drawn under the row `key` names; nothing for the Fixes the user
/// takes, which the row draws itself.
pub(crate) fn controls(plan: &Plan, key: &str, cx: &App) -> Option<AnyElement> {
    controls_for(plan, key, false, cx)
}

/// [`controls`], with the main way's button the primary when `primary`: for
/// a place where starting it is the one thing to do.
pub(crate) fn controls_for(plan: &Plan, key: &str, primary: bool, cx: &App) -> Option<AnyElement> {
    controls_in(plan, key, (primary, Vec::new()), cx)
}

/// [`controls`] with `extra` buttons in the row of ways to start an Install:
/// another choice for the same need, such as a page of instructions, shaped
/// like the ways beside it. They draw only for a plan that offers ways.
pub(crate) fn controls_with(
    plan: &Plan,
    key: &str,
    extra: Vec<Button>,
    cx: &App,
) -> Option<AnyElement> {
    controls_in(plan, key, (false, extra), cx)
}

/// What [`controls_for`] and [`controls_with`] draw.
fn controls_in(
    plan: &Plan,
    key: &str,
    (primary, extra): (bool, Vec<Button>),
    cx: &App,
) -> Option<AnyElement> {
    match plan {
        Plan::Taken => None,
        Plan::Offer {
            program,
            kind,
            choices,
        } => Some(offer(*program, *kind, choices, (key, primary), extra, cx)),
        Plan::Terminal { hosts } => Some(terminal_hosts(hosts, key, cx)),
        Plan::Run { run, copy, update } => Some(run_view(run, copy.as_deref(), *update, key, cx)),
    }
}

/// One block a GitLab host: the line naming it, Run in a terminal when a
/// Workspace is open to run it in, and the command in a command box with its
/// own Copy. With no Workspace the line under the blocks says what to do.
fn terminal_hosts(hosts: &[HostSignIn], key: &str, cx: &App) -> AnyElement {
    let runnable =
        Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).terminal_workspace(cx).is_some());
    let blocks = hosts.iter().map(|sign_in| {
        let command = sign_in.command.clone();
        let head = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::sign_in_host(
                        sign_in.host.as_deref().unwrap_or(Forge::Gitlab.name()),
                    )),
            )
            .when(runnable, |head| {
                head.child(
                    Button::new(SharedString::from(format!(
                        "{key}-terminal-{}",
                        sign_in.command
                    )))
                    .outline()
                    .dense()
                    .label(crate::strings::setup::RUN_IN_TERMINAL)
                    .tip(Tip::new(words::SAYS_SIGN_IN_TERMINAL.get()))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(
                            Box::new(RunInTerminal {
                                command: command.clone(),
                            }),
                            cx,
                        );
                    }),
                )
            });
        v_flex().gap_1().child(head).child(command_chip(
            SharedString::from(format!("{key}-sign-in-{}", sign_in.command)),
            sign_in.command.clone(),
            cx,
        ))
    });
    v_flex()
        .gap_2()
        .pt_0p5()
        .children(blocks)
        .when(!runnable, |column| {
            column.child(says(words::TERMINAL_NEEDS_WORKSPACE.get(), cx))
        })
        .into_any_element()
}

/// Whether `plan` replaces the row's own Install and Sign-in buttons.
pub(crate) const fn replaces_buttons(plan: &Plan) -> bool {
    !matches!(plan, Plan::Taken)
}

/// Every way to start one in one row of buttons, and the one line under
/// the row that says what the main way does and where it comes from. A
/// second way's button says only how it differs; its tooltip says the rest.
fn offer(
    program: Program,
    kind: FixKind,
    choices: &[Choice],
    (key, primary): (&str, bool),
    extra: Vec<Button>,
    cx: &App,
) -> AnyElement {
    let buttons = choices.iter().enumerate().map(|(n, choice)| {
        let way = choice.way;
        let button = Button::new(SharedString::from(format!("{key}-start-{n}")))
            .dense()
            .label(choice.label.clone());
        let button = if n == 0 && primary {
            button.primary()
        } else {
            button.outline()
        };
        let button = button.on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(StartFix { program, kind, way }), cx);
        });
        if n == 0 {
            button.into_any_element()
        } else {
            button.tip(Tip::new(choice.says.clone())).into_any_element()
        }
    });
    v_flex()
        .gap_1()
        .pt_0p5()
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .children(buttons)
                .children(extra),
        )
        .children(choices.first().map(|main| says(&main.says, cx)))
        .into_any_element()
}

/// The line under a button: what it does, in words.
fn says(text: &str, cx: &App) -> AnyElement {
    div()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
        .into_any_element()
}

/// `run` as its row shows it: going on, waiting on the user, or failed, with
/// `copy` the command to run by hand, `update` as [`words::working`] takes it
/// and `key` naming the row.
fn run_view(run: &FixRun, copy: Option<&str>, update: bool, key: &str, cx: &App) -> AnyElement {
    let program = run.program;
    let open = Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).details_open(program));
    let body = match &run.state {
        RunState::Failed {
            message,
            why,
            lines,
        } => {
            let said = ensemblr_ui::claude_sign_in::said(message, why.as_ref());
            failure(run, &said, lines, copy, key, cx)
        }
        RunState::Code { code, url } => waiting_on_code(run, code, url, key, cx),
        RunState::Running | RunState::WaitingForBrowser => progress(run, update, key, cx),
    };
    v_flex()
        .gap_1()
        .pt_0p5()
        .child(body)
        .when(
            open && prints(run) && matches!(run.state, RunState::Failed { .. }),
            |column| column.child(output(&run.details, key, cx)),
        )
        .into_any_element()
}

/// The output toggle of a run that goes on, on its own line, and the output
/// box right under it while it's open.
fn live_output(run: &FixRun, key: &str, cx: &App) -> AnyElement {
    let open = Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).details_open(run.program));
    v_flex()
        .gap_1()
        .child(h_flex().child(details_toggle(run, key, cx)))
        .when(open, |column| column.child(output(&run.details, key, cx)))
        .into_any_element()
}

/// Whether `run` can print anything: Muse Code's Sign-in goes over its
/// protocol, so its output would stay empty.
const fn prints(run: &FixRun) -> bool {
    !matches!(
        (run.program, run.kind),
        (Program::Harness(HarnessId::Muse), FixKind::SignIn)
    )
}

/// The working mark and what `run` waits for, `update` as [`words::working`]
/// takes it. A long line wraps beside its mark rather than past the card.
fn waiting_line(run: &FixRun, update: bool, cx: &App) -> AnyElement {
    h_flex()
        .gap_2()
        .child(status_mark(Mark::Working, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::working(run.program, run.kind, &run.state, update)),
        )
        .into_any_element()
}

/// "Installing…", or "Updating…" when `update`, over the output's toggle
/// on its own line, then Stop.
fn progress(run: &FixRun, update: bool, key: &str, cx: &App) -> AnyElement {
    v_flex()
        .gap_2()
        .child(waiting_line(run, update, cx))
        .when(prints(run), |column| {
            column.child(live_output(run, key, cx))
        })
        .child(h_flex().flex_wrap().gap_2().child(stop(run.program, key)))
        .into_any_element()
}

/// `gh`'s or Muse Code's code in a code box, to type on its page, over the
/// output's toggle where there is output, then Open page and Stop.
fn waiting_on_code(run: &FixRun, code: &str, url: &str, key: &str, cx: &App) -> AnyElement {
    let opened = url.to_owned();
    v_flex()
        .gap_2()
        .child(waiting_line(run, false, cx))
        .child(code_chip(
            SharedString::from(format!("{key}-code")),
            code.to_owned(),
            cx,
        ))
        .when(prints(run), |column| {
            column.child(live_output(run, key, cx))
        })
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("{key}-open-page")))
                        .outline()
                        .dense()
                        .label(words::OPEN_PAGE)
                        .tip(Tip::code(url.to_owned()))
                        .on_click(move |_, _, cx| cx.open_url(&opened)),
                )
                .child(stop(run.program, key)),
        )
        .into_any_element()
}

/// What went wrong, the last lines and what to do: run it by hand, try
/// again, or clear it.
///
/// Details keeps an inline step of its own after Try again: the disclosure
/// is pulled out by its padding, which would lay its hover fill against
/// Try again's border.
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
                .child(command_chip(
                    SharedString::from(format!("{key}-command")),
                    command.to_owned(),
                    cx,
                ))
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
                .when(prints(run), |row| {
                    row.child(
                        div()
                            .ml(px(ensemblr_ui::space::INLINE))
                            .child(details_toggle(run, key, cx)),
                    )
                })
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

/// Stop, for a run that goes on.
fn stop(program: Program, key: &str) -> Button {
    Button::new(SharedString::from(format!("{key}-stop")))
        .outline()
        .dense()
        .label(words::STOP)
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(StopFix { program }), cx);
        })
}

/// The shared disclosure of `run`, a run with output, labelled for what it
/// opens ("Sign-in output" for a sign-in, "Details" otherwise): its chevron
/// toggles the run's output box. `key` names its element, and `cx` supplies the
/// setup preferences that say whether the box is open, and the theme. Returns
/// it.
fn details_toggle(run: &FixRun, key: &str, cx: &App) -> AnyElement {
    let program = run.program;
    let open = Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).details_open(program));
    ensemblr_ui::settings_parts::disclosure(
        SharedString::from(format!("{key}-details")),
        open,
        match run.kind {
            FixKind::SignIn => crate::strings::chat::problems::SIGN_IN_OUTPUT,
            FixKind::Install => crate::strings::chat::problems::DETAILS,
        },
        cx,
    )
    .on_click(move |_, _, cx| {
        if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
            setup.update(cx, |setup, cx| setup.toggle_details(program, cx));
        }
    })
    .into_any_element()
}

/// Lines a program printed: `ensemblr_ui`'s output box.
fn output(lines: &[String], key: &str, cx: &App) -> AnyElement {
    output_box(
        SharedString::from(format!("{key}-output")),
        lines.iter().cloned(),
        words::NO_OUTPUT.get(),
        cx,
    )
}
