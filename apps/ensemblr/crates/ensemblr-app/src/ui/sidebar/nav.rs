//! The sidebar's top: New project and search, raised off the chrome as
//! Concierge's are, the filter field while searching, then Board, History,
//! Linear while an account is connected, and Needs you, the one row with
//! colour (the design language, §3.5).

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action, AnyElement, App, Context, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::{Escape, Input, InputState};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::Sidebar;
use crate::command::integrations::ShowLinear;
use crate::command::settings::{OpenGithubProject, OpenGitlabProject, QuickStartProject};
use crate::command::{CommandId, JumpToNeedsYou, OpenProject, ShowBoard, ShowHistory, find};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::strings::commands::chord;
use crate::strings::sidebar as words;
use crate::ui::forge_mark::forge_icon;
use crate::ui::status_mark::status_mark;
use ensemblr_core::forge::Forge;

/// Lucide's `history`, which gpui-kit's bundle leaves out (ISC licence).
pub(crate) const HISTORY_ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/></svg>"##;

/// `id`'s global chord, as the keyboard names it.
pub(crate) fn chord_of(id: CommandId) -> Option<String> {
    find(id)?.keys.global().map(chord)
}

/// `label` as a tooltip, with the chord of `id` where it has one, in its
/// key context or none.
pub(crate) fn tip_with_keys(label: impl Into<gpui::SharedString>, id: CommandId) -> Tip {
    let tip = Tip::new(label);
    match find(id).and_then(|command| command.keys.any()) {
        Some(keys) => tip.shortcut(chord(keys)),
        None => tip,
    }
}

/// New project and search, and the filter while searching. A new
/// Workspace comes from its Project's header, which names where it goes.
pub(super) fn top(
    sidebar: &Sidebar,
    filter: &Entity<InputState>,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    // Without the daemon there is no Project to open and nothing to search.
    let live = sidebar.app.read(cx).connection() == Connection::Ready;
    // A block box, so the menu's trigger stretches across the row.
    let new = div().flex_1().min_w_0().probe("new-project").child(
        ensemblr_ui::chrome::raised(Button::new("new-project"), cx)
            .w_full()
            .icon(IconName::Plus)
            .label(words::NEW_PROJECT)
            .disabled(!live)
            .dropdown_menu(|menu, window, cx| {
                Menu::new()
                    .row(
                        Row::new(words::OPEN_PROJECT_ITEM)
                            .icon(IconName::FolderOpen)
                            .shortcut(OpenProject.boxed_clone()),
                    )
                    .row(
                        Row::new(words::OPEN_GITHUB_PROJECT)
                            .icon(forge_icon(Some(Forge::Github)))
                            .shortcut(OpenGithubProject.boxed_clone()),
                    )
                    .row(
                        Row::new(words::OPEN_GITLAB_PROJECT)
                            .icon(forge_icon(Some(Forge::Gitlab)))
                            .shortcut(OpenGitlabProject.boxed_clone()),
                    )
                    .row(
                        Row::new(words::QUICK_START)
                            .icon(Icon::default().path("icons/folder-plus.svg"))
                            .shortcut(QuickStartProject.boxed_clone()),
                    )
                    .build(menu, window, cx)
            }),
    );
    let search = ensemblr_ui::chrome::raised(Button::new("search-workspaces"), cx)
        .icon(IconName::Search)
        .tip(words::SEARCH)
        .disabled(!live)
        .probe("search-workspaces")
        .when(sidebar.searching, |button| {
            button.bg(Fill::Selected.on_sidebar(cx))
        })
        .on_click(cx.listener(|this, _, window, cx| {
            if this.searching {
                this.clear_filter(window, cx);
            } else {
                this.focus_filter(window, cx);
            }
        }));
    v_flex()
        .flex_none()
        .gap_2()
        .px_3()
        .pt_1()
        .pb_2()
        .child(h_flex().gap_1().child(new).child(search))
        .when(sidebar.searching, |top| {
            top.child(
                div()
                    .on_action(
                        cx.listener(|this, _: &Escape, window, cx| this.clear_filter(window, cx)),
                    )
                    .child(
                        Input::new(filter)
                            .bg(ensemblr_ui::chrome::raised_fill_color(cx))
                            .border_color(ensemblr_ui::chrome::raised_edge(cx))
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).small()),
                    ),
            )
        })
}

/// Board, History, Linear while an account is connected, and, while any
/// waits, Needs you.
pub(super) fn nav(app: &AppState, cx: &App) -> impl IntoElement {
    let view = app.view();
    let live = app.connection() == Connection::Ready;
    let waiting = app.store().needs_you();
    let history = Icon::default().data(HISTORY_ICON);
    ensemblr_ui::nav_row::list()
        .flex_none()
        .px_2()
        .pb_2()
        .child(nav_row(
            "nav-board",
            Icon::new(IconName::LayoutDashboard),
            words::BOARD.get(),
            (view == View::Board, live),
            ShowBoard.boxed_clone(),
            cx,
        ))
        .child(nav_row(
            "nav-history",
            history,
            words::HISTORY.get(),
            (view == View::History, live),
            ShowHistory.boxed_clone(),
            cx,
        ))
        .when(app.linear().connected(), |nav| {
            nav.child(nav_row(
                "nav-linear",
                Icon::default().path("icons/linear.svg"),
                words::LINEAR.get(),
                (view == View::Linear, live),
                ShowLinear.boxed_clone(),
                cx,
            ))
        })
        .when(waiting > 0, |nav| nav.child(needs_you(waiting, cx)))
}

/// One nav row: a 16 px icon and its label, the 7% pill when it shows.
pub(super) fn nav_row(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    (active, enabled): (bool, bool),
    action: Box<dyn Action>,
    cx: &App,
) -> AnyElement {
    row(id, active, enabled, action, cx)
        .child(icon.size(px(16.)).text_color(cx.theme().muted_foreground))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .into_any_element()
}

/// Needs you: the diamond, the count in the needs colour, and ⌘J.
fn needs_you(count: u32, cx: &App) -> AnyElement {
    let mark = Mark::NeedsYou {
        why: NeedsYou::Approval,
    };
    row(
        "nav-needs-you",
        false,
        true,
        JumpToNeedsYou.boxed_clone(),
        cx,
    )
    .child(
        div()
            .flex_none()
            .w(px(16.))
            .flex()
            .justify_center()
            .child(status_mark(mark, cx)),
    )
    .child(div().flex_1().min_w_0().truncate().child(words::NEEDS_YOU))
    .child(
        div()
            .flex_none()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ensemblr_ui::theme::hues(cx).attention_text)
            .child(count.to_string()),
    )
    .when_some(chord_of(CommandId::JumpToNeedsYou), |row, keys| {
        row.child(ensemblr_ui::parts::keycap(keys, cx))
    })
    .into_any_element()
}

/// A nav row's frame, the shared `nav_row`'s, which dispatches `action`
/// when clicked.
fn row(
    id: &'static str,
    active: bool,
    enabled: bool,
    action: Box<dyn Action>,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let hover = ensemblr_ui::nav_row::hover_bg(cx);
    ensemblr_ui::nav_row::frame(active, cx)
        .id(ElementId::from(id))
        .probe(id)
        .flex_none()
        .when(active, |row| {
            row.font_weight(ensemblr_ui::nav_row::SELECTED_WEIGHT)
        })
        // Without the daemon there is nothing to show: the row says so by
        // its look and takes no click.
        .when(!enabled, |row| {
            row.opacity(ensemblr_ui::state::DISABLED_OPACITY)
        })
        .when(enabled, |row| {
            row.cursor_pointer()
                .when(!active, |row| row.hover(move |style| style.bg(hover)))
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        })
}
