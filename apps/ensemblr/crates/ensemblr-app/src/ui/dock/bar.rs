//! The dock's tab bar (the design language, §3.1 and §4.1; Ensemblr 0.2's
//! dock): every control at the tab pill's height on one centre line, with
//! even room above and below (`ensemblr_ui::nested`). The dock's toggle at
//! its start, then each tab, a pill with its 14 px icon (Setup's wrench,
//! the run script's own, a terminal), which turns into a spinner while it
//! works and a glyph in the needs or failed hue when it waits or failed,
//! and a Shell's × laid over its end under the pointer, its label's tail
//! fading under it as a chat tab's does; the open tab's label in ink over
//! the shared strip's 2 px accent underline. More tabs than the bar holds
//! scroll sideways, the open one scrolled into view. New Terminal right
//! after the last tab; at the bar's end Open :PORT while the run script
//! listens, and the run button, both outlined at the bar's height.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::nested::{self, InBar as _, Inner};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tab_strip;
use ensemblr_ui::tooltip::{Tip, Tipped};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::{BAR, DockView, run_button, run_icon};
use crate::command::terminals::TerminalCommand;
use crate::command::{CommandId, find};
use crate::model::dock::{self, DockFacts, Shown, Tab, TabIcon};
use crate::state::dock::{select, stop};
use crate::state::layout::Region;
use crate::strings::commands::chord;
use crate::strings::terminals as words;
use crate::ui::status_mark::tab_icon;

/// A tab's pill: every control in the bar is this tall.
const TAB: f32 = nested::BAR_CONTROL;

/// A tab's padding: where its icon's ink reads as far in as its ×'s.
const TAB_PAD: f32 = nested::PILL_PAD;

/// The widest a tab's label runs before it is cut short.
const LABEL_MAX: f32 = 220.;

/// The narrowest a tab's label shrinks to when the bar is short of room: a
/// readable start before its ellipsis. Below the tabs' sum of these the strip
/// scrolls instead. Narrower than any label's natural width, so a bar with
/// room is unchanged.
const LABEL_MIN: f32 = 20.;

/// The narrowest a whole tab shrinks to: its padding, its 14 px icon, the 8 px
/// gap and `LABEL_MIN`. The tab and its pill give way to this floor, not to
/// their content, which a label's measured width would otherwise hold open.
const TAB_MIN: f32 = 2. * TAB_PAD + 14. + 8. + LABEL_MIN;

/// `label`'s tooltip, with the chord `id` is bound to muted at its right.
fn with_chord(label: &str, id: CommandId) -> Tip {
    let tip = Tip::new(label.to_owned());
    match find(id).and_then(|command| command.keys.global()) {
        Some(keys) => tip.shortcut(chord(keys)),
        None => tip,
    }
}

/// Returns `view`'s bar, drawn with `cx`: its `tabs`, and the buttons for
/// the dock and tab in `shown`. `open` says whether the dock is open.
///
/// Tabs the bar can't hold scroll, under the wheel too, so New Terminal and
/// the run button never leave the bar. New Terminal's listener holds the
/// view already: reading it again through its entity panics.
pub(super) fn bar(
    view: &DockView,
    shown: Option<&(DockFacts, Shown)>,
    tabs: Vec<Tab>,
    open: bool,
    cx: &Context<'_, DockView>,
) -> impl IntoElement {
    let workspace = shown.map(|(facts, _)| facts.workspace);
    let selected = shown.map(|(_, shown)| *shown);
    let theme = cx.theme();
    let toggle_label = words::toggle(open);
    h_flex()
        .debug_selector(|| "dock-bar".to_owned())
        .h(px(BAR))
        .flex_none()
        .w_full()
        .px_1()
        .gap_1()
        .items_center()
        .child(
            Inner::icon(
                "dock-toggle",
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                },
                TAB,
            )
            .selector("dock-toggle")
            .tip(with_chord(toggle_label, CommandId::ToggleDock))
            .on_click(cx.listener(|this, _, window, cx| {
                let Some(workspace) = this.app.read(cx).selected() else {
                    return;
                };
                let width = window.viewport_size().width;
                this.layout.update(cx, |layout, cx| {
                    layout.toggle(Region::Dock(workspace), width, cx);
                });
            })),
        )
        .child(
            h_flex()
                .id("dock-tabs")
                .debug_selector(|| "dock-tabs".to_owned())
                .h_full()
                .min_w_0()
                .gap_1()
                .overflow_x_scroll()
                .track_scroll(&view.tabs_scroll)
                .children(tabs.into_iter().enumerate().map(|(at, tab)| {
                    let current = Some(tab.shown) == selected;
                    tab_pill(view, workspace, at, &tab, current, open, cx)
                })),
        )
        .when_some(workspace, |row, workspace| {
            row.child(
                Inner::icon("dock-new-terminal", IconName::Plus, TAB)
                    .selector("dock-new-terminal")
                    .tip(with_chord(
                        words::label(TerminalCommand::NewTerminal),
                        CommandId::Terminal(TerminalCommand::NewTerminal),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_shell(workspace, cx))),
            )
        })
        .child(div().flex_1())
        .when_some(
            shown.and_then(|(facts, _)| Some((facts.workspace, dock::listening(facts)?))),
            |row, (workspace, port)| {
                let remote = view.app.read(cx).port_remote_of(workspace);
                row.child(open_port(port, dock::listening_address(&remote, port)))
            },
        )
        .when_some(
            shown.filter(|(facts, shown)| dock::bar_shows_run_button(facts, *shown, open)),
            |row, (facts, _)| row.child(run_button::run_button(view, facts, open, cx)),
        )
        .text_color(theme.muted_foreground)
}

/// Opens `address`, where the run script listens on `port`, outlined as the
/// run button beside it; its click on the zone that reaches the 28 px floor.
fn open_port(port: u16, address: String) -> impl IntoElement {
    nested::hit_zone("dock-open-port-zone", TAB)
        .on_click({
            let address = address.clone();
            move |_, _, cx| cx.open_url(&address)
        })
        .child(
            Button::new("dock-open-port")
                .outline()
                .in_bar()
                .icon(IconName::ExternalLink)
                .label(words::open_port(port))
                .tip(Tip::code(address))
                .debug_selector(|| "dock-open-port".to_owned()),
        )
}

/// What a tab's icon shows at rest.
fn identity(icon: TabIcon) -> Icon {
    let path: SharedString = match icon {
        TabIcon::Setup => "icons/wrench.svg".into(),
        // The Run tab keeps the play triangle whatever the script's own
        // icon: the run button carries that.
        TabIcon::Run(_) => run_icon(ensemblr_core::settings::RunIcon::Play),
        TabIcon::Shell => "icons/terminal.svg".into(),
    };
    Icon::default().path(path)
}

/// One tab of `view`'s strip: `tab`, at index `at`, for `workspace`, drawn
/// as the current one when `current`, underlined when the dock is `open`. Its
/// tooltip names it whole, since a strip that shares its width may cut the
/// label: the tab's name, its Child worktree's included, with the title a
/// Shell's program set on a line below it. Returns the tab's element.
fn tab_pill(
    view: &DockView,
    workspace: Option<WorkspaceId>,
    at: usize,
    tab: &Tab,
    current: bool,
    open: bool,
    cx: &Context<'_, DockView>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let group: SharedString = format!("dock-tab-{at}").into();
    let label = words::tab_in(&tab.label, tab.worktree.as_deref());
    let shown = tab.shown;
    let close = match (tab.closes, shown) {
        (true, Shown::Terminal(terminal)) => Some(terminal),
        _ => None,
    };
    let ink = if current {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let radius = theme.radius;
    div()
        .id(group.clone())
        .probe(group.clone())
        .relative()
        .h_full()
        .flex()
        .items_center()
        .min_w(px(TAB_MIN))
        .group(group.clone())
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(workspace) = workspace {
                this.pick(workspace, shown, cx);
            }
        }))
        .reachable()
        .tip(match &tab.tip {
            Some(title) => format!("{label}\n{title}"),
            None => label.clone(),
        })
        .child(
            h_flex()
                .id(SharedString::from(format!("dock-pill-{at}")))
                .debug_selector({
                    let name = format!("dock-pill-{at}");
                    move || name
                })
                .relative()
                .h(px(TAB))
                .min_w_0()
                .px(px(TAB_PAD))
                .gap_2()
                .rounded(radius)
                .group_hover(group.clone(), |pill| pill.bg(Fill::Hover.color(cx)))
                .group_active(group.clone(), |pill| pill.bg(Fill::Pressed.color(cx)))
                .child(tab_icon(
                    identity(tab.icon),
                    tab.mark,
                    ink,
                    (
                        tab_strip::Under::pill(theme.background, cx),
                        Some(group.clone()),
                    ),
                    cx,
                ))
                .child(
                    div()
                        .max_w(px(LABEL_MAX))
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(ink)
                        // One weight in every state, as the shared strip's.
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .when_some(close, |pill, terminal| {
                    let app = view.app.clone();
                    // Under the pointer, or while the keyboard is on the ×
                    // itself: it lies over the label's faded tail, as a chat
                    // tab's does.
                    pill.child(
                        tab_strip::Close::new(
                            SharedString::from(format!("dock-close-{at}")),
                            group.clone(),
                            tab_strip::Under::pill(theme.background, cx),
                            words::label(TerminalCommand::CloseTerminal),
                            move |_, window, cx| {
                                stop(&app, terminal, true, window.window_handle(), cx);
                            },
                        )
                        .parent(TAB)
                        .corner(radius),
                    )
                }),
        )
        // The shared strip's accent underline, as under the chat tab in
        // front.
        .when(current && open, |tab| tab.child(tab_strip::underline(cx)))
}

impl DockView {
    /// A tab, clicked: it shows, and the dock opens on it.
    fn pick(&self, workspace: WorkspaceId, shown: Shown, cx: &mut App) {
        if shown == Shown::NewShell {
            self.new_shell(workspace, cx);
            return;
        }
        select(&self.layout, workspace, shown, cx);
        self.layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.set_dock_open(workspace, true), cx);
        });
    }
}
