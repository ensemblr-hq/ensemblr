//! The dock's tab bar (the design language, §3.1 and §4.1; Ensemblr 0.2's
//! dock): 28 px, the dock's toggle at its start, then each tab, a 24 px
//! pill with its 14 px icon (Setup's wrench, the run script's own, a
//! terminal), which turns into a spinner while it works and a glyph in the
//! needs or failed hue when it waits or failed, and a Shell's close on
//! hover; the open tab's label in ink over a 2 px ink underline. New
//! Terminal and the run button at its end.

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::TuiHarness;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::{BAR, DockView, run_button, run_icon};
use crate::command::terminals::TerminalCommand;
use crate::command::{CommandId, find};
use crate::model::dock::{self, DockFacts, Shown, Tab, TabIcon};
use crate::state::dock::{select, stop};
use crate::state::layout::Region;
use crate::strings::commands::chord;
use crate::strings::terminals as words;
use crate::ui::reveal::Reveal;
use crate::ui::status_mark::tab_icon;

/// A tab's pill.
const TAB: f32 = 24.;

/// A tab's padding.
const TAB_PAD: f32 = 8.;

/// The widest a tab's label runs before it is cut short.
const LABEL_MAX: f32 = 220.;

/// `label`'s tooltip, with the chord `id` is bound to muted at its right.
fn with_chord(label: &str, id: CommandId) -> Tip {
    let tip = Tip::new(label.to_owned());
    match find(id).and_then(|command| command.keys.global()) {
        Some(keys) => tip.shortcut(chord(keys)),
        None => tip,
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
        .px_1()
        .gap_1()
        .child(
            Button::new("dock-toggle")
                .ghost()
                .dense()
                .icon(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                })
                .tip(with_chord(toggle_label, CommandId::ToggleDock))
                .on_click(cx.listener(|this, _, window, cx| {
                    let width = window.viewport_size().width;
                    this.layout
                        .update(cx, |layout, cx| layout.toggle(Region::Dock, width, cx));
                })),
        )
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
                    .dense()
                    .icon(IconName::Plus)
                    .tip(with_chord(
                        words::label(TerminalCommand::NewTerminal),
                        CommandId::Terminal(TerminalCommand::NewTerminal),
                    ))
                    // The listener holds the view already: reading it again
                    // through its entity panics.
                    .on_click(cx.listener(move |this, _, _, cx| this.new_shell(workspace, cx))),
            )
        })
        .when_some(shown, |row, (facts, _)| {
            row.child(run_button::run_button(view, facts, open, cx))
        })
        .text_color(theme.muted_foreground)
}

/// What a tab's icon shows at rest.
fn identity(icon: TabIcon) -> Icon {
    let path: SharedString = match icon {
        TabIcon::Setup => "icons/wrench.svg".into(),
        TabIcon::Run(icon) => run_icon(icon),
        TabIcon::Agent(TuiHarness::Claude) => "icons/claude.svg".into(),
        TabIcon::Agent(TuiHarness::Codex) => "icons/codex.svg".into(),
        TabIcon::Shell | TabIcon::Agent(_) => "icons/terminal.svg".into(),
    };
    Icon::default().path(path)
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
        .probe(group.clone())
        .relative()
        .h_full()
        .flex()
        .items_center()
        .flex_none()
        .group(group.clone())
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(workspace) = workspace {
                this.pick(workspace, shown, cx);
            }
        }))
        .reachable()
        // A program's title can run past LABEL_MAX; the tooltip reads it
        // whole.
        .when(matches!(tab.label, dock::Label::Title(_)), |tab| {
            tab.tip(label.clone())
        })
        .child(
            h_flex()
                .id(SharedString::from(format!("dock-pill-{at}")))
                .h(px(TAB))
                .px(px(TAB_PAD))
                .gap_2()
                .rounded_md()
                .group_hover(group.clone(), |pill| pill.bg(Fill::Hover.color(cx)))
                .group_active(group.clone(), |pill| pill.bg(Fill::Pressed.color(cx)))
                .child(tab_icon(identity(tab.icon), tab.mark, ink, cx))
                .child(
                    div()
                        .max_w(px(LABEL_MAX))
                        .truncate()
                        .text_body()
                        .text_color(ink)
                        .when(current, |text| text.font_weight(FontWeight::MEDIUM))
                        .child(label),
                )
                .when_some(close, |pill, terminal| {
                    let app = view.app.clone();
                    // The open tab's shows while the dock is open; the others'
                    // on hover, or while the keyboard is on it.
                    let button = div()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new(SharedString::from(format!("dock-close-{at}")))
                                .ghost()
                                .dense()
                                .icon(IconName::Close)
                                .tip(words::label(TerminalCommand::CloseTerminal))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    stop(&app, terminal, true, window.window_handle(), cx);
                                }),
                        );
                    pill.child(
                        Reveal::new(
                            SharedString::from(format!("dock-close-slot-{at}")),
                            group.clone(),
                            button,
                        )
                        .always(current && open),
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
