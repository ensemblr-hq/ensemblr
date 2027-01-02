//! What the open tab shows (plan §5.5): a script's header, as tall as the
//! bar with its controls at the bar's height (its state, its command, and
//! Run setup script or Stop for setup; a run script's Run, Stop and Open
//! :PORT are the bar's), its output on the terminal's sunken ground or its
//! empty state; a Shell's notices (restored from the last session, one
//! that couldn't start) over the terminal.

use ensemblr_client::{StartTerminal, TerminalInfo};
use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::Mark;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::terminal::script_label;
use ensemblr_ui::commands::one_line;
use ensemblr_ui::nested::{self, InBar as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::{BAR, DockView, EDGE, prompt, run_icon};
use crate::command::settings::open_repo;
use crate::model::dock::{self, DockFacts, RunActions, SetupAction, Shown};
use crate::state::app::AppState;
use crate::state::dock::{After, start, stop};
use crate::state::layout::Layout;
use crate::strings::terminals as words;
use crate::ui::terminal::palette::{ColourSet, hsla, palette};

/// A script's header, and an ended Shell's: the bar's height, so the
/// dock's rows line up.
const HEADER: f32 = BAR;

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
        Shown::Setup if dock::pane_offers_set_up(facts, *shown) => {
            column.child(empty(&ctx, body, words::NO_SETUP_SCRIPT.get(), cx))
        }
        Shown::Setup => column
            .child(setup_header(&ctx, facts, info, cx))
            .child(match info {
                Some(_) => output(body),
                None => sentence(body, words::SETUP_NOT_RUN_BODY.get(), cx),
            }),
        Shown::Run => match dock::run_actions(facts) {
            RunActions::SetUp => column.child(empty(&ctx, body, words::NO_RUN_SCRIPTS.get(), cx)),
            actions => {
                column
                    .child(run_header(&ctx, facts, info, cx))
                    .child(match (info, &actions) {
                        (Some(_), _) => output(body),
                        (None, RunActions::Run { script }) => {
                            sentence(body, &words::not_running(&script.name), cx)
                        }
                        (None, _) => body,
                    })
            }
        },
        Shown::Terminal(_) => column
            .when_some(info.filter(|info| info.restored), |column, _| {
                column.child(notice(&ctx, cx))
            })
            .when_some(
                info.filter(|info| info.kind.takes_input() && !dock::runs(info)),
                |column, info| column.child(ended(&ctx, info, cx)),
            )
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
    /// A header's row: the mark, then what it holds, a hairline under it;
    /// its controls end where the bar's do.
    fn header(&self, height: f32, cx: &App) -> Div {
        h_flex()
            .h(px(height))
            .flex_none()
            .w_full()
            .pl(px(EDGE))
            .pr_1()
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
    ) -> impl IntoElement {
        let (app, layout, workspace) = (self.app.clone(), self.layout.clone(), self.workspace);
        control(id, label, icon, move |_, window, cx| {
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
    ) -> impl IntoElement {
        let (app, terminal) = (self.app.clone(), info.id);
        control(id, label, icon, move |_, window, cx| {
            stop(&app, terminal, close, window.window_handle(), cx);
        })
    }
}

/// A header's control: outlined at the bar's height as the bar's run
/// button, its click on the zone that reaches the 28 px floor.
fn control(
    id: &'static str,
    label: &'static str,
    icon: IconName,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    nested::hit_zone(
        SharedString::from(format!("{id}-zone")),
        nested::BAR_CONTROL,
    )
    .on_click(on_click)
    .child(
        Button::new(id)
            .outline()
            .in_bar()
            .icon(icon)
            .label(label)
            .debug_selector(move || id.to_owned()),
    )
}

/// A header's state, muted beside its name, in the failed hue when the
/// terminal failed.
fn state(info: Option<&TerminalInfo>, text: impl Into<SharedString>, cx: &App) -> Div {
    let ink = match dock::mark(info) {
        Mark::Failed { .. } => failed(cx),
        _ => cx.theme().muted_foreground,
    };
    div()
        .flex_none()
        .text_body()
        .text_color(ink)
        .child(text.into())
}

/// A header's name: the script's, in ink.
fn name(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// A script's command on the header's one line, cut short to fit, the whole of
/// it in its tooltip. `text` is the command as written; empty draws nothing.
fn command(text: &str, cx: &App) -> Stateful<Div> {
    let shown = one_line(text);
    div()
        .id("dock-command")
        .when(!shown.is_empty(), |line| {
            line.tip(Tip::code(text.trim().to_owned()))
        })
        .min_w_0()
        .flex_1()
        .truncate()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(shown)
}

/// The setup header: its state and command, Run setup script or Stop.
fn setup_header(ctx: &Pane<'_>, facts: &DockFacts, info: Option<&TerminalInfo>, cx: &App) -> Div {
    let said = info.map_or_else(|| String::from(words::SETUP_NOT_RUN), words::state);
    let action = match (dock::setup_action(facts), info) {
        (SetupAction::Stop, Some(info)) => ctx
            .stops(
                "setup-stop",
                words::STOP.get(),
                IconName::Square,
                info,
                false,
            )
            .into_any_element(),
        _ => ctx
            .starts(
                "setup-run",
                words::RUN_SETUP.get(),
                IconName::Play,
                StartTerminal::Setup,
            )
            .into_any_element(),
    };
    ctx.header(HEADER, cx)
        .child(name(words::SETUP_NAME))
        .child(state(info, said, cx))
        .child(command(
            facts.scripts.setup.as_deref().unwrap_or_default(),
            cx,
        ))
        .child(action)
}

/// The run header: the script, its state and its command. Run, Stop,
/// Open :PORT and the other scripts are the bar's.
fn run_header(ctx: &Pane<'_>, facts: &DockFacts, info: Option<&TerminalInfo>, cx: &App) -> Div {
    let Some(script) = dock::current_script(facts) else {
        return ctx.header(HEADER, cx);
    };
    let said = info.map_or_else(String::new, words::state);
    ctx.header(HEADER, cx)
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .child(Icon::default().path(run_icon(script.icon)).size(px(14.)))
                .child(name(script_label(&script.name))),
        )
        .when(!said.is_empty(), |header| {
            header.child(state(info, said, cx))
        })
        .child(command(&script.command, cx))
}

/// An empty pane: one sentence naming the settings file in the code face,
/// and the action that would fill it, the Repository's Scripts pane
/// (phase 15), as a button under the message; the bar then leaves it out.
fn empty(ctx: &Pane<'_>, body: Div, said: &'static str, cx: &App) -> Div {
    let (app, workspace) = (ctx.app.clone(), ctx.workspace);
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
            .child(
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
            ),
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

/// Over a Shell that ended and stayed: one that couldn't start (one whose
/// program exited closes its tab). How, Restart and Close.
fn ended(ctx: &Pane<'_>, info: &TerminalInfo, cx: &App) -> Div {
    let again = StartTerminal::Shell;
    let (app, terminal) = (ctx.app.clone(), info.id);
    let (layout, workspace) = (ctx.layout.clone(), ctx.workspace);
    let restart = control(
        "shell-restart",
        words::RESTART.get(),
        IconName::RotateCw,
        move |_, window, cx| {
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
        },
    );
    ctx.header(HEADER, cx)
        .child(state(Some(info), words::state(info), cx))
        .child(div().flex_1())
        .child(restart)
        .child(ctx.stops(
            "shell-close",
            words::CLOSE.get(),
            IconName::Close,
            info,
            true,
        ))
}

/// A colour for text that failed (the design language, §2.3).
pub(super) fn failed(cx: &App) -> Hsla {
    crate::ui::status_mark::color(crate::model::status::Tone::Failed, cx)
}
