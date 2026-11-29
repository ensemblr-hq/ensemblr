//! What the centre shows: the selected Workspace's chat tabs (phase 8),
//! the Board or History, each a cached region, and, before there is
//! anything to show, the empty, loading and error states (the design
//! language, §4.1): the frame stays, and one sentence says what is going
//! on, with the one thing to do next.

use ensemblr_core::activity::Mark;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, ClipboardItem, Context, ElementId, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex, v_flex};

use super::{MainWindow, region};
use crate::command::settings::SettingsCommand;
use crate::command::{self, CommandId, Ctx};
use crate::model::layout::TIMELINE_MAX;
use crate::model::onboarding::Start;
use crate::model::{Connection, View};
use crate::strings::{onboarding, shell};
use crate::ui::chat::tabs::STRIP_HEIGHT;
use crate::ui::lockup;
use crate::ui::status_mark::status_mark;

impl MainWindow {
    /// The centre, for where the connection stands and what the user
    /// chose.
    pub(super) fn centre(&self, ctx: &Ctx, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        match app.connection() {
            Connection::Connecting => skeleton(cx).into_any_element(),
            Connection::Unreachable => {
                let tail = app.daemon_log_tail();
                let log = app.daemon_down().log().map(std::path::Path::to_path_buf);
                let words = shell::down(app.daemon_down(), tail);
                let report = shell::diagnostics(&words, log.as_deref(), tail);
                let mut actions = log_actions(log.clone(), report);
                actions.extend(recovery_help(words.store.clone()));
                let path = words.path.map(|path| Shown {
                    // The log's own path needs no Copy path: Open log and
                    // Copy diagnostics carry it.
                    copy: (Some(&path) != log.as_ref()).then_some(shell::COPY_PATH.get()),
                    text: path.display().to_string().into(),
                    copied: shell::PATH_COPIED.get(),
                    command: false,
                });
                let details = Details {
                    open: self.log_details,
                    main: cx.entity().downgrade(),
                };
                failure(
                    (words.what.into(), words.next.into()),
                    path,
                    (tail, Some(details)),
                    actions,
                    ctx,
                    cx,
                )
                .into_any_element()
            }
            // This app is the older side: nothing to restart, only to update.
            Connection::Incompatible if app.own_older() == Some(ensemblr_client::Older::App) => {
                crate::ui::environments::mismatch::panel(
                    crate::strings::environments::THIS_MACHINE.get(),
                    Some(ensemblr_client::Older::App),
                    {
                        let app = self.app.clone();
                        move |_, cx| app.update(cx, crate::state::app::AppState::retry)
                    },
                    cx,
                )
            }
            Connection::Incompatible => failure(
                (shell::INCOMPATIBLE.into(), shell::INCOMPATIBLE_NEXT.into()),
                Some(Shown {
                    text: shell::STOP_OLD_DAEMON.into(),
                    copy: None,
                    copied: "",
                    command: true,
                }),
                (&[], None),
                Vec::new(),
                ctx,
                cx,
            )
            .into_any_element(),
            Connection::Ready => match app.view() {
                View::Board => region(self.board.clone()),
                View::History => region(self.history.clone()),
                View::Linear => region(self.linear.clone()),
                View::Workspace if app.selected().is_none() => {
                    let first = app.store().projects().next().is_none();
                    self.welcome(first, ctx, cx).into_any_element()
                }
                View::Workspace => region(self.chat.clone()),
                // Full-window views cover the body, centre and all.
                View::Cutover | View::Settings(_) | View::Onboarding => {
                    gpui::Empty.into_any_element()
                }
            },
        }
    }
}

/// Space for one sentence and its action, centred in the centre.
fn middle() -> gpui::Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
}

impl MainWindow {
    /// The welcome screen, while no Workspace shows: the brand's lockup
    /// (ADR 0137), one line, and the three ways to add a Project (ADR
    /// 0128). `first` says there is no Project yet.
    fn welcome(&self, first: bool, ctx: &Ctx, cx: &App) -> impl IntoElement {
        let (width, height) = lockup::extent();
        let mark = AnyView::from(self.lockup.clone())
            .cached(StyleRefinement::default().w(px(width)).h(px(height)));
        middle()
            .gap_0()
            .child(mark)
            .child(
                div()
                    .pt_6()
                    .pb_8()
                    .text_reading()
                    .text_color(cx.theme().muted_foreground)
                    .child(if first {
                        shell::WELCOME_FIRST
                    } else {
                        shell::WELCOME_AGAIN
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .max_w(px(CARDS_MAX))
                    .items_stretch()
                    .gap_3()
                    .children(Start::ALL.map(|start| start_card(start, ctx, cx))),
            )
    }
}

/// The widest the start cards' row runs.
const CARDS_MAX: f32 = 680.;

/// The command a start runs: the same ones the menus and the palette do.
const fn start_command(start: Start) -> CommandId {
    match start {
        Start::Folder => CommandId::OpenProject,
        Start::Github => CommandId::Settings(SettingsCommand::OpenGithubProject),
        Start::New => CommandId::Settings(SettingsCommand::QuickStartProject),
    }
}

/// One way to add a Project, as a card that runs its command; a title
/// longer than the card wraps under itself.
fn start_card(start: Start, ctx: &Ctx, cx: &App) -> AnyElement {
    let command = start_command(start);
    let why = match command::availability(command, ctx) {
        command::Availability::Live => None,
        command::Availability::Disabled(why) => Some(crate::strings::commands::reason(why)),
    };
    let live = why.is_none();
    let icon = match start {
        Start::Folder => IconName::FolderOpen,
        Start::Github => IconName::Github,
        Start::New => IconName::Plus,
    };
    let card = v_flex()
        .id(ElementId::from(SharedString::from(format!(
            "welcome-{start:?}"
        ))))
        .flex_1()
        .min_w_0()
        .gap_2()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .when(live, |card| {
            card.cursor_pointer()
                .hover(|style| {
                    style
                        .border_color(cx.theme().input)
                        .bg(Fill::Hover.on(cx.theme().background, cx))
                })
                .on_click(move |_, window, cx| {
                    window.dispatch_action(command::action(command), cx);
                })
        })
        // A card that can't run now says why.
        .when_some(why, |card, why| card.opacity(0.5).tip(why))
        // The icon sits before the title, not over it: three cards topped
        // by icons read as a template's feature row.
        .child(
            h_flex()
                .gap_2()
                .child(
                    Icon::new(icon)
                        .size(px(16.))
                        .flex_none()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(onboarding::start(start)),
                ),
        )
        .child(
            div()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(onboarding::start_line(start)),
        );
    // A live card takes the keyboard: Tab reaches it, Enter runs it.
    if live {
        ensemblr_ui::focus::Reach::reachable(card).into_any_element()
    } else {
        card.into_any_element()
    }
}

/// The daemon can't serve the window: what failed, in the block it failed
/// in, what happens next, and Retry (the design language, §4.1: never a
/// banner across the window). Its buttons wrap when they outrun the pane.
fn failure(
    (what, next): (SharedString, SharedString),
    recovery: Option<Shown>,
    (log, details): (&[String], Option<Details>),
    actions: Vec<AnyElement>,
    ctx: &Ctx,
    cx: &App,
) -> impl IntoElement {
    // The log's last lines, under Details: the sentence above says what
    // happened in words, the raw lines are for a report.
    let open = details.as_ref().is_none_or(|details| details.open);
    let toggle = details.filter(|_| !log.is_empty()).map(details_toggle);
    let tail = (!log.is_empty() && open).then(|| {
        v_flex()
            .debug_selector(|| "failure-log".to_owned())
            .mt_1()
            .px_2()
            .py_2()
            .gap_1()
            .rounded_md()
            .bg(cx.theme().secondary)
            .font_family(cx.theme().mono_font_family.clone())
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .children(
                log.iter()
                    .map(|line| div().child(SharedString::from(line.clone()))),
            )
    });
    let live = command::availability(CommandId::Retry, ctx).is_live();
    let shown = recovery.as_ref().map(|recovery| recovery_box(recovery, cx));
    let copy = recovery.and_then(|recovery| {
        let Shown {
            text, copy, copied, ..
        } = recovery;
        let copy = copy?;
        Some(
            Button::new("copy-recovery-command")
                .outline()
                .label(copy)
                .tip(Tip::code(text.clone()))
                .on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                    window.push_notification(Notification::info(copied), cx);
                }),
        )
    });
    middle().child(
        h_flex()
            .items_start()
            .gap_2()
            .w_full()
            .max_w(px(FAILURE_MAX))
            .child(div().flex_none().mt(px(4.)).child(status_mark(
                Mark::Failed {
                    failure: TurnFailure::Disconnected,
                },
                cx,
            )))
            .child(
                // It shrinks to the block, so a long path or log line wraps
                // instead of running off the window.
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(what),
                    )
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(next),
                    )
                    .children(shown)
                    .children(toggle.map(|toggle| h_flex().w_full().justify_start().child(toggle)))
                    .children(tail)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .pt_1()
                            .gap_2()
                            .children(copy)
                            .children(actions)
                            .child(
                                Button::new("retry-connecting")
                                    .primary_action(live, cx)
                                    .label(shell::RETRY)
                                    .on_click(|_, window, cx| {
                                        window
                                            .dispatch_action(command::action(CommandId::Retry), cx);
                                    }),
                            ),
                    ),
            ),
    )
}

/// The command or path a failure shows: a command in a command box, a path
/// in a code box.
fn recovery_box(recovery: &Shown, cx: &App) -> gpui::Div {
    let command = recovery.command.then(|| {
        ensemblr_ui::parts::command_chip("failure-command-box", recovery.text.clone(), cx)
    });
    div()
        .debug_selector(|| "failure-command".to_owned())
        .mt_1()
        .when(command.is_none(), |path| {
            path.px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(ensemblr_ui::settings_parts::code(recovery.text.clone(), cx))
        })
        .children(command)
}

/// The widest a failure's block runs: room for a log line's start.
const FAILURE_MAX: f32 = 560.;

/// A command a failure shows in a command box, with its Copy inside, or a
/// path in a code box, with the button that copies it when it needs one of
/// its own.
struct Shown {
    text: SharedString,
    copy: Option<&'static str>,
    copied: &'static str,
    /// A command to run, not a path.
    command: bool,
}

/// Whether the no-daemon screen shows the log's lines, and the window
/// that keeps that.
struct Details {
    open: bool,
    main: gpui::WeakEntity<MainWindow>,
}

/// Details or Hide details over the log's lines; the window keeps which.
fn details_toggle(details: Details) -> Button {
    let Details { open, main } = details;
    Button::new("failure-details")
        .ghost()
        .dense()
        .icon(if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .label(if open {
            shell::HIDE_DETAILS
        } else {
            shell::DETAILS
        })
        .on_click(move |_, _, cx| {
            main.update(cx, |main, cx| {
                main.log_details = !main.log_details;
                cx.notify();
            })
            .ok();
        })
}

/// Recovery help, when the daemon couldn't open its database: shows the
/// file in the file manager, to move aside.
fn recovery_help(store: Option<std::path::PathBuf>) -> Vec<AnyElement> {
    store
        .map(|store| {
            Button::new("recovery-help")
                .outline()
                .label(shell::RECOVERY_HELP)
                .tip(Tip::code(store.display().to_string()))
                .on_click(move |_, _, cx| cx.reveal_path(&store))
                .into_any_element()
        })
        .into_iter()
        .collect()
}

/// Open log and Copy diagnostics, when the daemon left a log.
fn log_actions(log: Option<std::path::PathBuf>, report: String) -> Vec<AnyElement> {
    let Some(log) = log else {
        return Vec::new();
    };
    vec![
        Button::new("open-daemon-log")
            .outline()
            .label(shell::OPEN_LOG)
            .tip(Tip::code(log.display().to_string()))
            .on_click(move |_, _, cx| cx.open_with_system(&log))
            .into_any_element(),
        Button::new("copy-diagnostics")
            .outline()
            .label(shell::COPY_DIAGNOSTICS)
            .on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(report.clone()));
                window.push_notification(Notification::info(shell::DIAGNOSTICS_COPIED), cx);
            })
            .into_any_element(),
    ]
}

/// The centre while the app connects: the chat tabs' frame, a strip with
/// flat bars for two tabs and the composer's box with bars for its line
/// and toolbar, so nothing moves when the Workspace's chat lands (the
/// design language, §4.1: no shimmer).
fn skeleton(cx: &App) -> impl IntoElement {
    let bar = |width: f32, height: f32| {
        div()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded_md()
            .bg(cx.theme().skeleton)
    };
    let tab = |width: f32| {
        h_flex()
            .h_full()
            .px_3()
            .gap_2()
            .child(bar(12., 12.))
            .child(bar(width, 11.))
    };
    v_flex()
        .size_full()
        .child(
            h_flex()
                .h(px(STRIP_HEIGHT))
                .flex_none()
                .px_2()
                .gap_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(tab(120.))
                .child(tab(96.)),
        )
        .child(div().flex_1())
        .child(
            div()
                .w_full()
                .max_w(px(TIMELINE_MAX + 48.))
                .mx_auto()
                .px_6()
                .pb_4()
                .child(
                    v_flex()
                        .w_full()
                        .gap_3()
                        .px_3()
                        .pt_3()
                        .pb_3()
                        .rounded_xl()
                        .border_1()
                        .border_color(cx.theme().input)
                        .bg(cx.theme().background)
                        .child(bar(260., 13.))
                        .child(h_flex().gap_2().child(bar(16., 16.)).child(bar(96., 11.))),
                ),
        )
}
