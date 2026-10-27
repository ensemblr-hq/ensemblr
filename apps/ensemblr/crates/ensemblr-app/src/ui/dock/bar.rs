//! The dock's tab bar (the design language, §3.1 and §4.1): 28 px, each
//! tab a 24 px pill with its 12 px mark, the Run tab with its script's
//! icon, a Shell's close on hover; the open tab's label in ink over a 2 px
//! ink underline; New Terminal and the dock's toggle at its end.

use ensemblr_core::WorkspaceId;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

use super::{BAR, DockView, EDGE, run_icon};
use crate::command::terminals::TerminalCommand;
use crate::command::{CommandId, find};
use crate::model::dock::{self, DockFacts, Shown, Tab};
use crate::state::dock::{select, stop};
use crate::state::layout::Region;
use crate::strings::commands::chord;
use crate::strings::terminals as words;
use crate::ui::status_mark::status_mark;

/// A tab's pill.
const TAB: f32 = 24.;

/// A tab's padding, so its mark sits on the dock's left edge.
const TAB_PAD: f32 = 8.;

/// The widest a tab's label runs before it is cut short.
const LABEL_MAX: f32 = 220.;

/// `label`, with the chord `id` is bound to, for a tooltip.
fn with_chord(label: &str, id: CommandId) -> SharedString {
    let chord = find(id)
        .and_then(|command| command.keys.global())
        .map(chord);
    match chord {
        Some(chord) => format!("{label} ({chord})").into(),
        None => label.to_owned().into(),
    }
}

/// The bar, for the dock on screen and its tab.
pub(super) fn bar(
    view: &DockView,
    shown: Option<&(DockFacts, Shown)>,
    open: bool,
    cx: &Context<'_, DockView>,
) -> impl IntoElement {
    let tabs = shown.map_or_else(dock::idle_tabs, |(facts, _)| dock::tabs(facts));
    let workspace = shown.map(|(facts, _)| facts.workspace);
    let selected = shown.map(|(_, shown)| *shown);
    let theme = cx.theme();
    let toggle_label = words::toggle(open);
    h_flex()
        .h(px(BAR))
        .flex_none()
        .w_full()
        .pl(px(EDGE - TAB_PAD))
        .pr_1()
        .gap_0p5()
        .children(tabs.into_iter().enumerate().map(|(at, tab)| {
            let current = Some(tab.shown) == selected;
            tab_pill(view, workspace, at, &tab, current, open, cx)
        }))
        .child(div().flex_1())
        .when_some(workspace, |row, workspace| {
            row.child(
                Button::new("dock-new-terminal")
                    .debug_selector(|| "dock-new-terminal".to_owned())
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(with_chord(
                        words::label(TerminalCommand::NewTerminal),
                        CommandId::Terminal(TerminalCommand::NewTerminal),
                    ))
                    // The listener holds the view already: reading it again
                    // through its entity panics.
                    .on_click(cx.listener(move |this, _, _, cx| this.new_shell(workspace, cx))),
            )
        })
        .child(
            Button::new("dock-toggle")
                .ghost()
                .xsmall()
                .icon(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                })
                .tooltip(with_chord(toggle_label, CommandId::ToggleDock))
                .on_click(cx.listener(|this, _, window, cx| {
                    let width = window.viewport_size().width;
                    this.layout
                        .update(cx, |layout, cx| layout.toggle(Region::Dock, width, cx));
                })),
        )
        .text_color(theme.muted_foreground)
}

/// One tab.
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
    let label = words::tab(&tab.label);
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
    div()
        .id(group.clone())
        .relative()
        .h_full()
        .flex()
        .items_center()
        .flex_none()
        .group(group.clone())
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(workspace) = workspace {
                this.pick(workspace, shown, cx);
            }
        }))
        .child(
            h_flex()
                .h(px(TAB))
                .px(px(TAB_PAD))
                .gap_1p5()
                .rounded_md()
                .group_hover(group.clone(), |pill| pill.bg(theme.list_hover))
                .child(status_mark(tab.mark, cx))
                .when_some(tab.icon, |pill, icon| {
                    pill.child(
                        Icon::default()
                            .path(run_icon(icon))
                            .size(px(14.))
                            .text_color(ink),
                    )
                })
                .child(
                    div()
                        .max_w(px(LABEL_MAX))
                        .truncate()
                        .text_sm()
                        .text_color(ink)
                        .when(current, |text| text.font_weight(FontWeight::MEDIUM))
                        .child(label),
                )
                .when_some(close, |pill, terminal| {
                    let app = view.app.clone();
                    pill.child(
                        div()
                            // The open tab's shows while the dock is open; the
                            // others' on hover.
                            .when(!(current && open), |close| {
                                close
                                    .invisible()
                                    .group_hover(group.clone(), gpui::Styled::visible)
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(SharedString::from(format!("dock-close-{at}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Close)
                                    .tooltip(words::label(TerminalCommand::CloseTerminal))
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        stop(&app, terminal, true, window.window_handle(), cx);
                                    }),
                            ),
                    )
                }),
        )
        .when(current && open, |tab| {
            tab.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_1()
                    .right_1()
                    .h(px(2.))
                    .bg(theme.foreground),
            )
        })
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
            layout.update(|saved| saved.open.dock = true, cx);
        });
    }
}
