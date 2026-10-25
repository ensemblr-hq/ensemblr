//! What the open tab shows (plan §5.5): a script's header (its state, its
//! command and what its state offers: Run setup script, Run, Restart,
//! Stop, Open :PORT), its output on the terminal's sunken ground or its
//! empty state; a Shell's notices (restored from the last session, ended)
//! over the terminal.

use ensemblr_client::{StartTerminal, TerminalInfo};
use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::RunScript;
use ensemblr_core::terminal::{TerminalKind, offered_locally, script_label};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::{DockView, EDGE, prompt, run_icon};
use crate::command::DisabledReason;
use crate::model::dock::{self, DockFacts, RunActions, SetupAction, Shown};
use crate::state::app::AppState;
use crate::state::dock::{After, start, stop};
use crate::state::layout::Layout;
use crate::strings::commands::reason;
use crate::strings::terminals as words;
use crate::ui::terminal::palette::{ColourSet, hsla, palette};

/// A script's header, and an ended Shell's.
const HEADER: f32 = 32.;

/// A restored Shell's notice.
const NOTICE: f32 = 24.;

/// The pane the open tab shows.
pub(super) fn pane(
    view: &DockView,
    shown: Option<&(DockFacts, Shown)>,
    window: &Window,
    cx: &Context<'_, DockView>,
) -> AnyElement {
    let ground = hsla(palette(cx.theme().is_dark(), ColourSet::default()).bg, 1.);
    let body = v_flex().relative().flex_1().min_h_0().w_full().bg(ground);
    let column = v_flex().flex_1().min_h_0().w_full();
    let line = px(1. / window.scale_factor());
    let Some((facts, shown)) = shown else {
        return column.child(body).into_any_element();
    };
    let ctx = Pane {
        app: &view.app,
        layout: &view.layout,
        workspace: facts.workspace,
        line,
    };
    let info = dock::terminal_of(facts, *shown);
    let output = |body: Div| match (info, &view.terminal) {
        (Some(_), Some(terminal)) => body
            .child(terminal.clone())
            .when_some(view.prompt.as_ref(), |body, field| {
                body.child(prompt::field(field, cx))
            }),
        _ => body,
    };
    let column = match shown {
        Shown::Setup if facts.scripts.setup.is_none() => {
            column.child(empty(body, words::NO_SETUP_SCRIPT, cx))
        }
        Shown::Setup => column
            .child(setup_header(&ctx, facts, info, cx))
            .child(match info {
                Some(_) => output(body),
                None => sentence(body, words::SETUP_NOT_RUN_BODY, cx),
            }),
        Shown::Run => match dock::run_actions(facts) {
            RunActions::SetUp => column.child(empty(body, words::NO_RUN_SCRIPTS, cx)),
            actions => column
                .child(run_header(&ctx, facts, info, &actions, cx))
                .child(match (info, &actions) {
                    (Some(_), _) => output(body),
                    (None, RunActions::Run { script }) => {
                        sentence(body, &words::not_running(&script.name), cx)
                    }
                    (None, _) => body,
                }),
        },
        Shown::Terminal(_) => column
            .when_some(info.filter(|info| info.restored), |column, _| {
                column.child(notice(&ctx, cx))
            })
            .when_some(info.filter(|info| !dock::runs(info)), |column, info| {
                column.child(ended(&ctx, info, cx))
            })
            .child(output(body)),
        Shown::NewShell => column.child(body),
    };
    column.into_any_element()
}

/// What a header's buttons need.
struct Pane<'a> {
    app: &'a Entity<AppState>,
    layout: &'a Entity<Layout>,
    workspace: WorkspaceId,
    /// A device pixel, for the hairline under a header.
    line: gpui::Pixels,
}

impl Pane<'_> {
    /// A header's row: the mark, then what it holds, a hairline under it.
    fn header(&self, height: f32, cx: &App) -> Div {
        h_flex()
            .h(px(height))
            .flex_none()
            .w_full()
            .px(px(EDGE))
            .gap_2()
            .border_b(self.line)
            .border_color(cx.theme().border)
    }

    /// A button that starts `start`, its tab selected.
    fn starts(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        start: StartTerminal,
    ) -> Button {
        let (app, layout, workspace) = (self.app.clone(), self.layout.clone(), self.workspace);
        Button::new(id)
            .outline()
            .small()
            .icon(icon)
            .label(label)
            .on_click(move |_, window, cx| {
                self::start(
                    &app,
                    &layout,
                    workspace,
                    start.clone(),
                    After::Select,
                    window.window_handle(),
                    cx,
                );
            })
    }

    /// A button that stops `info`, closing its tab with `close`.
    fn stops(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        info: &TerminalInfo,
        close: bool,
    ) -> Button {
        let (app, terminal) = (self.app.clone(), info.id);
        Button::new(id)
            .outline()
            .small()
            .icon(icon)
            .label(label)
            .on_click(move |_, window, cx| stop(&app, terminal, close, window.window_handle(), cx))
    }
}

/// A header's state, beside its mark.
fn state(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// A script's command, cut short to fit.
fn command(text: &str, cx: &App) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .truncate()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(12.))
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
}

/// The setup header: its state and command, Run setup script or Stop.
fn setup_header(ctx: &Pane<'_>, facts: &DockFacts, info: Option<&TerminalInfo>, cx: &App) -> Div {
    let said = info.map_or_else(|| words::SETUP_NOT_RUN.to_owned(), words::state);
    let action = match (dock::setup_action(facts), info) {
        (SetupAction::Stop, Some(info)) => {
            ctx.stops("setup-stop", words::STOP, IconName::Square, info, false)
        }
        _ => ctx.starts(
            "setup-run",
            words::RUN_SETUP,
            IconName::Play,
            StartTerminal::Setup,
        ),
    };
    ctx.header(HEADER, cx)
        .child(state(said))
        .child(command(
            facts.scripts.setup.as_deref().unwrap_or_default(),
            cx,
        ))
        .child(action)
}

/// The run header: the script and its picker, its state and command, and
/// Open :PORT, Restart and Stop while it runs, Run while it doesn't.
fn run_header(
    ctx: &Pane<'_>,
    facts: &DockFacts,
    info: Option<&TerminalInfo>,
    actions: &RunActions,
    cx: &App,
) -> Div {
    let Some(script) = dock::current_script(facts) else {
        return ctx.header(HEADER, cx);
    };
    let said = info.map_or_else(String::new, words::state);
    let header = ctx
        .header(HEADER, cx)
        .child(picker(ctx, facts, script, info.is_some_and(dock::runs)))
        .when(!said.is_empty(), |header| header.child(state(said)))
        .child(command(&script.command, cx));
    if let (RunActions::Running { port, .. }, Some(info)) = (actions, info) {
        let restart = StartTerminal::Run {
            script: Some(script.name.clone()),
            restart: true,
        };
        return header
            .when_some(*port, |header, port| header.child(open_port(port)))
            .child(ctx.starts("run-restart", words::RESTART, IconName::RotateCw, restart))
            .child(ctx.stops("run-stop", words::STOP, IconName::Square, info, false));
    }
    let offered = offered_locally(script);
    let run = StartTerminal::Run {
        script: Some(script.name.clone()),
        restart: false,
    };
    header.child(
        ctx.starts("run-run", words::RUN, IconName::Play, run)
            .disabled(!offered)
            .when(!offered, |button| button.tooltip(words::NOT_AVAILABLE_HERE)),
    )
}

/// The script the Run tab is about, its icon and name; with more than one
/// script, a menu of them that starts the one picked, in place of the one
/// running.
fn picker(ctx: &Pane<'_>, facts: &DockFacts, script: &RunScript, running: bool) -> AnyElement {
    let icon = Icon::default().path(run_icon(script.icon));
    let label = script_label(&script.name);
    if facts.scripts.run.len() < 2 {
        return h_flex()
            .flex_none()
            .gap_1p5()
            .text_sm()
            .child(icon.size(px(14.)))
            .child(label)
            .into_any_element();
    }
    let scripts = facts.scripts.run.clone();
    let (app, layout, workspace) = (ctx.app.clone(), ctx.layout.clone(), ctx.workspace);
    Button::new("run-picker")
        .ghost()
        .small()
        .icon(icon)
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            scripts.iter().fold(menu.scrollable(true), |menu, script| {
                let (app, layout) = (app.clone(), layout.clone());
                let name = script.name.clone();
                menu.item(
                    PopupMenuItem::new(script_label(&script.name))
                        .disabled(!offered_locally(script))
                        .on_click(move |_, window, cx| {
                            let run = StartTerminal::Run {
                                script: Some(name.clone()),
                                restart: running,
                            };
                            start(
                                &app,
                                &layout,
                                workspace,
                                run,
                                After::Select,
                                window.window_handle(),
                                cx,
                            );
                        }),
                )
            })
        })
        .into_any_element()
}

/// Opens the address a run script listens on.
fn open_port(port: u16) -> Button {
    Button::new("run-open-port")
        .ghost()
        .small()
        .icon(IconName::ExternalLink)
        .label(words::open_port(port))
        .on_click(move |_, _, cx| cx.open_url(&format!("http://localhost:{port}")))
}

/// An empty pane: one sentence, and the action that would fill it, which
/// Settings brings (phase 15).
fn empty(body: Div, said: &'static str, cx: &App) -> Div {
    body.child(
        v_flex()
            .items_start()
            .gap_1()
            .px(px(EDGE))
            .py_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(said),
            )
            .child(
                Button::new("set-up-scripts")
                    .link()
                    .small()
                    .label(words::SET_UP_SCRIPTS)
                    .disabled(true)
                    .tooltip(reason(DisabledReason::NotYet)),
            ),
    )
}

/// A pane with nothing to show yet: one sentence.
fn sentence(body: Div, said: &str, cx: &App) -> Div {
    body.child(
        div()
            .px(px(EDGE))
            .py_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(said.to_owned()),
    )
}

/// Over a Shell that came back after a daemon restart.
fn notice(ctx: &Pane<'_>, cx: &App) -> Div {
    ctx.header(NOTICE, cx)
        .text_size(px(12.))
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(IconName::Info).size(px(14.)))
        .child(words::RESTORED)
}

/// Over a Shell or a Terminal agent that ended: how, Restart and Close.
fn ended(ctx: &Pane<'_>, info: &TerminalInfo, cx: &App) -> Div {
    let again = match info.kind {
        TerminalKind::Agent { harness } => StartTerminal::Agent { harness },
        TerminalKind::Shell { .. } | TerminalKind::Setup | TerminalKind::Run { .. } => {
            StartTerminal::Shell
        }
    };
    let (app, terminal) = (ctx.app.clone(), info.id);
    let (layout, workspace) = (ctx.layout.clone(), ctx.workspace);
    let restart = Button::new("shell-restart")
        .outline()
        .small()
        .icon(IconName::RotateCw)
        .label(words::RESTART)
        .on_click(move |_, window, cx| {
            let handle = window.window_handle();
            start(
                &app,
                &layout,
                workspace,
                again.clone(),
                After::Select,
                handle,
                cx,
            );
            stop(&app, terminal, true, handle, cx);
        });
    ctx.header(HEADER, cx)
        .child(state(words::state(info)))
        .child(div().flex_1())
        .child(restart)
        .child(ctx.stops("shell-close", words::CLOSE, IconName::Close, info, true))
}

/// A colour for text that failed (the design language, §2.3).
pub(super) fn failed(cx: &App) -> Hsla {
    crate::ui::status_mark::color(crate::model::status::Tone::Failed, cx)
}
