//! What the open tab shows (plan §5.5): a script's header (its state, its
//! command and what its state offers: Run setup script or Stop for setup,
//! Open :PORT and Restart for a run script, whose Run and Stop are the
//! bar's), its output on the terminal's sunken ground or its
//! empty state; a Shell's notices (restored from the last session, ended)
//! over the terminal.

use ensemblr_client::{StartTerminal, TerminalInfo};
use ensemblr_core::WorkspaceId;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::terminal::{TerminalKind, script_label};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::{DockView, EDGE, prompt, run_icon};
use crate::command::settings::open_repo;
use crate::model::dock::{self, DockFacts, RunActions, SetupAction, Shown};
use crate::state::app::AppState;
use crate::state::dock::{After, start, stop};
use crate::state::layout::Layout;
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
        // Cached: the terminal notifies itself when its screen changes, so a
        // spinner turning in the bar doesn't lay its grid out again.
        (Some(_), Some(terminal)) => body
            .child(
                gpui::AnyView::from(terminal.clone())
                    .cached(gpui::StyleRefinement::default().size_full()),
            )
            .when_some(view.prompt.as_ref(), |body, field| {
                body.child(prompt::field(field, cx))
            }),
        _ => body,
    };
    let column = match shown {
        Shown::Setup if facts.scripts.setup.is_none() => {
            column.child(empty(&ctx, facts, body, words::NO_SETUP_SCRIPT, cx))
        }
        Shown::Setup => column
            .child(setup_header(&ctx, facts, info, cx))
            .child(match info {
                Some(_) => output(body),
                None => sentence(body, words::SETUP_NOT_RUN_BODY, cx),
            }),
        Shown::Run => match dock::run_actions(facts) {
            RunActions::SetUp => column.child(empty(&ctx, facts, body, words::NO_RUN_SCRIPTS, cx)),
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
            .dense()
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
            .dense()
            .icon(icon)
            .label(label)
            .on_click(move |_, window, cx| stop(&app, terminal, close, window.window_handle(), cx))
    }
}

/// A header's state, beside its mark.
fn state(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_body()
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
        .text_small()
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

/// The run header: the script, its state and command, and Open :PORT and
/// Restart while it runs. Run, Stop and the other scripts are the bar's.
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
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .text_body()
                .child(Icon::default().path(run_icon(script.icon)).size(px(14.)))
                .child(script_label(&script.name)),
        )
        .when(!said.is_empty(), |header| header.child(state(said)))
        .child(command(&script.command, cx));
    let RunActions::Running { port, .. } = actions else {
        // Stopped: start it here, as the Setup pane runs its script.
        let start = StartTerminal::Run {
            script: Some(script.name.clone()),
            restart: false,
        };
        let offered = ensemblr_core::terminal::offered_locally(script);
        return header.child(
            ctx.starts("run-start", words::START, IconName::Play, start)
                .debug_selector(|| "run-start".to_owned())
                .disabled(!offered)
                .when(!offered, |button| button.tip(words::NOT_AVAILABLE_HERE)),
        );
    };
    let restart = StartTerminal::Run {
        script: Some(script.name.clone()),
        restart: true,
    };
    header
        .when_some(*port, |header, port| header.child(open_port(port)))
        .child(ctx.starts("run-restart", words::RESTART, IconName::RotateCw, restart))
}

/// Opens the address a run script listens on.
fn open_port(port: u16) -> Button {
    Button::new("run-open-port")
        .ghost()
        .dense()
        .icon(IconName::ExternalLink)
        .label(words::open_port(port))
        .on_click(move |_, _, cx| cx.open_url(&format!("http://localhost:{port}")))
}

/// An empty pane: one sentence naming the settings file in the code face,
/// and the action that would fill it, the Repository's Scripts pane
/// (phase 15), unless the bar already offers it.
fn empty(ctx: &Pane<'_>, facts: &DockFacts, body: Div, said: &'static str, cx: &App) -> Div {
    let (app, workspace) = (ctx.app.clone(), ctx.workspace);
    let offered = dock::empty_pane_offers_set_up(facts);
    body.child(
        v_flex()
            .items_start()
            .gap_2()
            .px(px(EDGE))
            .py_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_1()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(said)
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_small()
                            .text_color(cx.theme().foreground)
                            .child(format!("{}.", words::SETTINGS_FILE)),
                    ),
            )
            .when(offered, |pane| {
                pane.child(
                    Button::new("set-up-scripts")
                        .debug_selector(|| "set-up-scripts".to_owned())
                        .outline()
                        .dense()
                        .icon(IconName::Settings)
                        .label(words::SET_UP_SCRIPTS)
                        .on_click(move |_, window, cx| {
                            let app = app.clone();
                            window.defer(cx, move |_, cx| {
                                open_repo(&app, workspace, SettingsPane::RepoScripts, cx);
                            });
                        }),
                )
            }),
    )
}

/// A pane with nothing to show yet: one sentence.
fn sentence(body: Div, said: &str, cx: &App) -> Div {
    body.child(
        div()
            .px(px(EDGE))
            .py_3()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(said.to_owned()),
    )
}

/// Over a Shell that came back after a daemon restart.
fn notice(ctx: &Pane<'_>, cx: &App) -> Div {
    ctx.header(NOTICE, cx)
        .text_small()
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
        .dense()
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
