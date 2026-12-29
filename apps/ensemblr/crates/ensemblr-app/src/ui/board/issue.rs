//! Tracker issue cards in the Backlog. They size to their content from the
//! same minimum as Workspace cards, with the issue identifier where a
//! Workspace has its activity mark, after a Linear issue's state mark
//! (ADR 0148) or GitHub's icon. A drag to In progress creates a Workspace. A drag to
//! Canceled dismisses the issue on this Machine.

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, TrackerIssue, TrackerKey};
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::menu::ContextMenuExt as _;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use super::BoardView;
use super::card::COMPACT_PITCH;
use crate::command::OpenWorkspace;
use crate::model::board::CARD_MIN_HEIGHT;
use crate::model::issue_mark::of_issue;
use crate::strings::board as board_words;
use crate::strings::integrations::trackers as words;
use crate::ui::forge_mark::forge_icon;

/// An issue being dragged from the Backlog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DraggedIssue {
    pub(super) key: TrackerKey,
    title: SharedString,
}

/// The Workspace whose pickup batch holds an issue.
#[derive(Clone)]
struct Holder {
    /// The Workspace to open; `None` while its Machine is away.
    workspace: Option<WorkspaceId>,
    name: SharedString,
}

impl Holder {
    /// Returns what the issue's card says about it.
    fn says(&self) -> SharedString {
        board_words::issue_held(&self.name).into()
    }
}

/// The values a card draws, detached from the Backlog borrow.
#[derive(Clone)]
struct Face {
    issue: TrackerIssue,
    origin: String,
    pending: bool,
    held: Option<Holder>,
}

/// Returns what the card of the Backlog's issue at `index` shows, read from
/// `view`'s app in `cx`; `None` once the Backlog no longer has it.
fn face(view: &BoardView, index: u32, cx: &App) -> Option<Face> {
    let app = view.app.read(cx);
    let backlog = &app.trackers.backlog;
    let index = usize::try_from(index).ok()?;
    let issue = backlog.issues().get(index)?.clone();
    let pending = backlog.pending.as_ref() == Some(&issue.key);
    let held = app.issue_holder(&issue, None).map(|workspace| Holder {
        workspace: app.store().workspace(workspace.id).map(|shown| shown.id),
        name: workspace.name.as_str().to_owned().into(),
    });
    Some(Face {
        held,
        origin: words::origin(&issue),
        issue,
        pending,
    })
}

/// What leads a card's line: a Linear issue's state mark, the one the
/// Issues view draws, or the forge's mark: GitHub's or GitLab's.
fn lead(issue: &TrackerIssue, cx: &App) -> AnyElement {
    let forge = match issue.key.source() {
        IssueSource::Kaneo => {
            return gpui_component::Icon::default()
                .path("icons/kaneo.svg")
                .small()
                .into_any_element();
        }
        IssueSource::Linear => {
            return ensemblr_ui::status_mark::issue_mark(of_issue(issue), cx);
        }
        IssueSource::Github => Forge::Github,
        IssueSource::Gitlab => Forge::Gitlab,
    };
    forge_icon(Some(forge))
        .small()
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

/// Returns the full card's surface for `face`, drawn in `cx`'s theme: the
/// tracker's icon and the number above the title, where the issue comes from
/// at the line's end, then the footer. Priority and assignee each keep a slot
/// of their own there: the assignee takes what's left and is the one cut,
/// never dropped for the other. A held issue's footer names its holder
/// instead of both.
fn surface(face: &Face, cx: &App) -> Div {
    let muted = ensemblr_ui::ink::meta(cx);
    let assignee = face
        .issue
        .assignee
        .as_ref()
        .map_or(words::UNASSIGNED.get(), |person| person.name.as_str());
    let quiet = || div().text_small().text_color(muted);
    let footer = if face.pending {
        h_flex().child(quiet().child(words::CREATING))
    } else if let Some(holder) = &face.held {
        h_flex()
            .min_w_0()
            .child(quiet().min_w_0().truncate().child(holder.says()))
    } else {
        h_flex()
            .min_w_0()
            .gap_3()
            .child(
                quiet()
                    .flex_none()
                    .child(words::priority(face.issue.priority)),
            )
            .child(
                quiet()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(assignee.to_owned()),
            )
    };
    v_flex()
        .min_h(px(CARD_MIN_HEIGHT))
        .justify_center()
        .gap(px(ensemblr_ui::space::TIGHT))
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
        .child(
            h_flex()
                .min_w_0()
                .gap_2()
                .text_small()
                .text_color(muted)
                .child(lead(&face.issue, cx))
                .child(
                    div()
                        .flex_none()
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(face.issue.identifier.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .child(face.origin.clone()),
                ),
        )
        .child(
            div()
                .flex_none()
                .min_w_0()
                .line_clamp(2)
                .text_ellipsis()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(face.issue.title.clone()),
        )
        .child(footer)
}

/// Returns the full Tracker issue card at `index` in `view`, with actions routed by `cx`.
pub(super) fn card(view: &BoardView, index: u32, cx: &Context<'_, BoardView>) -> AnyElement {
    let Some(face) = face(view, index, cx) else {
        return div().h(px(CARD_MIN_HEIGHT)).into_any_element();
    };
    let selected = view.app.read(cx).trackers.backlog.selected.as_ref() == Some(&face.issue.key);
    let dragged = DraggedIssue {
        key: face.issue.key.clone(),
        title: face.issue.title.clone().into(),
    };
    let area = surface(&face, cx)
        .id(SharedString::from(format!("issue-{:?}", dragged.key)))
        .probe(format!("issue-{}", face.issue.identifier))
        .cursor_pointer()
        .hover(|style| style.border_color(cx.theme().input))
        .when(selected, |card| {
            card.bg(Fill::Hover.on(cx.theme().background, cx))
                .shadow(super::card::selected_edge(cx))
        });
    div()
        .child(bound(area, dragged, face.held, view, cx))
        .into_any_element()
}

/// Returns the compact Tracker issue card at `index` in `view`, with actions
/// routed by `cx`. The entire row takes clicks to meet the hit target floor.
pub(super) fn compact(view: &BoardView, index: u32, cx: &Context<'_, BoardView>) -> AnyElement {
    let Some(face) = face(view, index, cx) else {
        return div().h(px(COMPACT_PITCH)).into_any_element();
    };
    let dragged = DraggedIssue {
        key: face.issue.key.clone(),
        title: face.issue.title.clone().into(),
    };
    let selected = view.app.read(cx).trackers.backlog.selected.as_ref() == Some(&dragged.key);
    let area = h_flex()
        .id(SharedString::from(format!(
            "compact-issue-{:?}",
            dragged.key
        )))
        .h(px(COMPACT_PITCH))
        .gap_2()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .when(!selected, |row| {
            row.hover(|style| style.bg(Fill::Hover.color(cx)))
        })
        .when(selected, |row| {
            row.bg(Fill::Selected.color(cx))
                .shadow(super::card::selected_edge(cx))
        })
        .child(lead(&face.issue, cx))
        .child(
            div()
                .flex_none()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().link)
                .child(face.issue.identifier),
        )
        .child(match &face.held {
            Some(holder) => div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(holder.says()),
            None => div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_body()
                .child(face.issue.title),
        });
    div()
        .h(px(COMPACT_PITCH))
        .child(bound(area, dragged, face.held, view, cx))
        .into_any_element()
}

/// Returns `area`, a card's or a row's hit area, bound to the issue
/// `dragged` carries, as `view` routes it through `cx`: its tooltip, its
/// selection and creation, the drag and the menu. An issue `held` by a
/// Workspace opens that one instead, and can't be dragged or started again;
/// while the holder's Machine is away it is only selected.
fn bound(
    area: Stateful<Div>,
    dragged: DraggedIssue,
    held: Option<Holder>,
    view: &BoardView,
    cx: &Context<'_, BoardView>,
) -> AnyElement {
    let key = dragged.key.clone();
    let focus = view.focus.clone();
    let menu_app = view.app.clone();
    let issue_source = key.source();
    let tip = match &held {
        Some(holder) => Tip::new(dragged.title.clone()).detail(holder.says()),
        None => Tip::new(words::ISSUE_CARD_TIP.get()),
    };
    let area = area
        .tip(tip)
        .on_click(activate(&key, held.as_ref(), cx))
        .on_action(create_on_enter(&key, held.as_ref(), cx));
    let area = if held.is_some() {
        area
    } else {
        area.on_drag(dragged, move |dragged, _, window, cx| {
            window.focus(&focus, cx);
            cx.new(|_| dragged.clone())
        })
    };
    area.reachable()
        .taking_focus()
        .context_menu(move |menu, window, cx| {
            issue_menu(
                menu,
                &menu_app,
                &key,
                held.as_ref(),
                issue_source,
                window,
                cx,
            )
        })
        .into_any_element()
}

/// Selects `key` on click and opens its creation flow on Enter or double
/// click; a `held` issue's click opens its holder, or only selects it while
/// the holder's Machine is away.
fn activate(
    key: &TrackerKey,
    held: Option<&Holder>,
    cx: &Context<'_, BoardView>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let key = key.clone();
    let holder = held.map(|holder| holder.workspace);
    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
        if let Some(Some(workspace)) = holder {
            this.app.update(cx, |app, cx| app.select(workspace, cx));
            return;
        }
        this.select_issue(key.clone(), cx);
        if holder.is_none() && crate::ui::integrations::trackers::confirms(event) {
            crate::ui::integrations::trackers::choose(&this.app, Some(key.clone()), window, cx);
        }
    })
}

/// Opens creation for `key`, or a `held` issue's holder, using the Board's
/// existing Enter binding; while the holder's Machine is away Enter only
/// selects the issue.
fn create_on_enter(
    key: &TrackerKey,
    held: Option<&Holder>,
    cx: &Context<'_, BoardView>,
) -> impl Fn(&OpenWorkspace, &mut Window, &mut App) + 'static {
    let key = key.clone();
    let holder = held.map(|holder| holder.workspace);
    cx.listener(move |this, _: &OpenWorkspace, window, cx| {
        cx.stop_propagation();
        if let Some(Some(workspace)) = holder {
            this.app.update(cx, |app, cx| app.select(workspace, cx));
            return;
        }
        this.select_issue(key.clone(), cx);
        if holder.is_none() {
            crate::ui::integrations::trackers::choose(&this.app, Some(key.clone()), window, cx);
        }
    })
}

/// Builds the menu for `key` and `source` using `app`, `window` and `cx`.
/// Returns the populated `menu`, including the tracker’s browser action; a
/// `held` issue's offers its holder in place of a new Workspace, and neither
/// while the holder's Machine is away.
fn issue_menu(
    menu: gpui_component::menu::PopupMenu,
    app: &gpui::Entity<crate::state::app::AppState>,
    key: &TrackerKey,
    held: Option<&Holder>,
    source: IssueSource,
    window: &Window,
    cx: &App,
) -> gpui_component::menu::PopupMenu {
    let open_app = app.clone();
    let open_key = key.clone();
    let create_app = app.clone();
    let create_key = key.clone();
    let dismiss_app = app.clone();
    let dismiss_key = key.clone();
    let open_label = match source {
        IssueSource::Linear => Some(words::OPEN_IN_LINEAR.to_string()),
        IssueSource::Kaneo => Some(words::OPEN_IN_KANEO.to_string()),
        IssueSource::Github | IssueSource::Gitlab => Some(words::open_in_forge(source)),
    };
    let start = match held {
        Some(holder) => holder.workspace.map(|workspace| {
            let app = app.clone();
            Row::new(board_words::issue_open(&holder.name))
                .icon(IconName::ArrowRight)
                .on_click(move |_, _, cx| app.update(cx, |app, cx| app.select(workspace, cx)))
        }),
        None => Some(
            Row::new(words::CREATE_WORKSPACE)
                .icon(IconName::Plus)
                .on_click(move |_, window, cx| {
                    crate::ui::integrations::trackers::choose(
                        &create_app,
                        Some(create_key.clone()),
                        window,
                        cx,
                    );
                }),
        ),
    };
    Menu::new()
        .rows(open_label.map(|label| {
            Row::new(label)
                .icon(IconName::ExternalLink)
                .on_click(move |_, _, cx| {
                    if let Some(issue) = open_app.read(cx).trackers.backlog.issue(&open_key) {
                        cx.open_url(&issue.url);
                    }
                })
        }))
        .rows(start)
        .separator()
        .row(
            Row::new(words::DISMISS)
                .icon(IconName::EyeOff)
                .on_click(move |_, window, cx| {
                    crate::state::trackers::dismiss(
                        &dismiss_app,
                        dismiss_key.clone(),
                        Some(window.window_handle()),
                        cx,
                    );
                }),
        )
        .build(menu, window, cx)
}

impl Render for DraggedIssue {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .w(px(240.))
            .gap_1()
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            // Drawn at the window's root, so it inherits no ink.
            .text_color(cx.theme().foreground)
            .shadow_lg()
            .child(
                div()
                    .text_small()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::CREATE_WORKSPACE),
            )
    }
}
