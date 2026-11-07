//! The Board's toolbar: the filter, the Project facet, the Backlog's
//! issue view (source facet, Assignee, sort, phase 14), the Linear team
//! facet, its freshness stamp and Refresh, and the one primary button, New
//! workspace. Under it, one banner per distinct source failure, its
//! sources folded. Below [`WIDE`] the stamp goes into Refresh's tooltip and
//! the filter narrows, so the toolbar fits the narrowest window.

use ensemblr_client::integrations::TrackerSource;
use ensemblr_core::ProjectId;
use ensemblr_ui::menu_fit;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::BoardView;
use crate::command::NewWorkspace;
use crate::command::integrations::RefreshIssues;
use crate::model::trackers::{self, AssigneeFilter, Banner, Filters, Sort, SourceFacet, Team};
use crate::strings::board as words;
use crate::strings::integrations::linear::ALL_TEAMS;
use crate::strings::integrations::trackers as said;
use crate::ui::avatar::project_avatar;

/// The filter's width.
const FILTER_WIDTH: f32 = 240.;

/// The filter's width below [`WIDE`].
const FILTER_NARROW: f32 = 180.;

/// The team facet's widest, so a key with its organization's name
/// truncates rather than pushing the toolbar off a narrow Board.
const TEAM_WIDEST: f32 = 160.;

/// The team facet's widest below [`WIDE`]: "All teams" fits, a longer
/// label truncates, with the whole label in its tooltip.
const TEAM_NARROW: f32 = 96.;

/// The Board's width from which the stamp shows beside Refresh.
const WIDE: f32 = 1000.;

/// The toolbar's height.
pub(super) const HEIGHT: f32 = 52.;

/// A banner's height.
const BANNER: f32 = 30.;

/// Between banners, and under the last.
const BANNER_GAP: f32 = 6.;

/// From the Board's top to its wells: the toolbar and the banners.
pub(super) fn height(view: &BoardView, cx: &App) -> f32 {
    let count = banners(view, cx).len();
    let count = f32::from(u16::try_from(count).unwrap_or(u16::MAX));
    HEIGHT + count * (BANNER + BANNER_GAP)
}

/// The toolbar.
pub(super) fn toolbar(
    view: &BoardView,
    filter: &Entity<InputState>,
    cx: &mut Context<'_, BoardView>,
) -> impl IntoElement {
    let wide = view.width.get() >= WIDE;
    h_flex()
        .flex_none()
        .h(px(HEIGHT))
        .gap_2()
        .px_4()
        .child(
            Input::new(filter)
                .dense()
                .w(px(if wide { FILTER_WIDTH } else { FILTER_NARROW }))
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).small()),
        )
        .child(facet_button(view, cx))
        .when(has_issues(view, cx), |bar| {
            bar.child(issue_view_button(view, cx))
        })
        .children(team_button(view, wide, cx))
        .child(h_flex().flex_1())
        .children(stamp(view, wide, cx))
        .child(refresh_button(view, wide, cx))
        .child(
            Button::new("board-new-workspace")
                .primary()
                .dense()
                .icon(IconName::Plus)
                .label(words::NEW_WORKSPACE)
                .on_click(|_, window, cx| window.dispatch_action(NewWorkspace.boxed_clone(), cx)),
        )
}

/// A Project in the facet: its id, name and GitHub remote, if it has one.
type Faceted = (ProjectId, SharedString, Option<String>);

/// The Project facet, each Project with its owner's avatar.
fn facet_button(view: &BoardView, cx: &mut Context<'_, BoardView>) -> impl IntoElement {
    let store = view.app.read(cx).store();
    let projects: Vec<Faceted> = store
        .projects()
        .map(|project| {
            let name = project.name.as_str().to_owned().into();
            (project.id, name, project.remote.clone())
        })
        .collect();
    let facet = view.facet;
    let chosen = facet.and_then(|facet| projects.iter().find(|(id, ..)| *id == facet));
    let label = match chosen {
        Some((_, name, remote)) => h_flex()
            .gap_2()
            .child(project_avatar(
                &view.app,
                remote.as_deref(),
                px(FACET_MARK),
                cx,
            ))
            .child(name.clone()),
        None => h_flex().child(words::ALL_PROJECTS),
    };
    let (board, app) = (cx.entity().downgrade(), view.app.clone());
    Button::new("board-facet")
        .outline()
        .dense()
        .child(label)
        .dropdown_caret(true)
        .probe("board-facet")
        .dropdown_menu(move |menu, window, _| {
            let all = {
                let board = board.clone();
                PopupMenuItem::element(|_, cx| {
                    h_flex()
                        .gap_2()
                        .child(
                            Icon::new(IconName::LayoutDashboard)
                                .size(px(FACET_MARK))
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(words::ALL_PROJECTS)
                })
                .checked(facet.is_none())
                .on_click(move |_, _, cx| {
                    let _gone = board.update(cx, |board, cx| board.set_facet(None, cx));
                })
            };
            projects.iter().fold(
                menu_fit::fit(
                    menu,
                    menu_fit::Rows {
                        items: 1 + projects.len(),
                        separators: usize::from(!projects.is_empty()),
                    },
                    window,
                )
                .item(all)
                .separator(),
                |menu, (id, name, remote)| {
                    let (board, id) = (board.clone(), *id);
                    let (app, name, remote) = (app.clone(), name.clone(), remote.clone());
                    menu.item(
                        PopupMenuItem::element(move |_, cx| {
                            h_flex()
                                .gap_2()
                                .child(project_avatar(&app, remote.as_deref(), px(FACET_MARK), cx))
                                .child(name.clone())
                        })
                        .checked(facet == Some(id))
                        .on_click(move |_, _, cx| {
                            let _gone = board.update(cx, |board, cx| board.set_facet(Some(id), cx));
                        }),
                    )
                },
            )
        })
}

/// A facet entry's mark's side.
const FACET_MARK: f32 = 16.;

/// Whether the Backlog has a tracker to show: an issue or a source.
fn has_issues(view: &BoardView, cx: &App) -> bool {
    let backlog = &view.app.read(cx).trackers.backlog;
    !backlog.issues().is_empty() || !backlog.freshness().is_empty()
}

/// The issue view: which trackers, whose issues, in what order, in one
/// menu labelled by the source shown.
fn issue_view_button(view: &BoardView, cx: &Context<'_, BoardView>) -> impl IntoElement {
    let backlog = &view.app.read(cx).trackers.backlog;
    let filters = backlog.board.clone();
    let people = trackers::assignees(backlog.issues());
    let board = cx.entity().downgrade();
    Button::new("board-issue-view")
        .outline()
        .dense()
        .label(said::source(filters.source))
        .dropdown_caret(true)
        .probe("board-issue-view")
        .dropdown_menu(move |menu, window, _| {
            issue_view_menu(menu, &filters, &people, &board, window)
        })
}

/// The issue view's menu: a section each for source, Assignee and sort.
fn issue_view_menu(
    menu: PopupMenu,
    filters: &Filters,
    people: &[ensemblr_core::integrations::Person],
    board: &gpui::WeakEntity<BoardView>,
    window: &Window,
) -> PopupMenu {
    let item = |label: SharedString, checked: bool, change: Filters| {
        let board = board.clone();
        PopupMenuItem::new(label)
            .checked(checked)
            .on_click(move |_, _, cx| {
                let change = change.clone();
                let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
            })
    };
    let with = |change: &dyn Fn(&mut Filters)| {
        let mut next = filters.clone();
        change(&mut next);
        next
    };
    // Three sources, the Assignee label, three fixed assignees, the people
    // and two sorts, between two separators.
    let rows = menu_fit::Rows {
        items: 9 + people.len(),
        separators: 2,
    };
    let mut menu = menu_fit::fit(menu, rows, window);
    for facet in [SourceFacet::All, SourceFacet::Linear, SourceFacet::Github] {
        menu = menu.item(item(
            said::source(facet).into(),
            filters.source == facet,
            filters.with_source(facet),
        ));
    }
    menu = menu.separator().label(said::ASSIGNEE);
    let fixed = [
        (said::ANYONE, AssigneeFilter::Anyone),
        (said::ME, AssigneeFilter::Me),
        (said::UNASSIGNED, AssigneeFilter::Unassigned),
    ];
    for (label, assignee) in fixed {
        let checked = filters.assignee == assignee;
        menu = menu.item(item(
            label.into(),
            checked,
            with(&|next| next.assignee = assignee.clone()),
        ));
    }
    for person in people {
        let assignee = AssigneeFilter::Person(person.id.clone());
        let checked = filters.assignee == assignee;
        menu = menu.item(item(
            person.name.clone().into(),
            checked,
            with(&|next| next.assignee = assignee.clone()),
        ));
    }
    menu = menu.separator();
    for sort in [Sort::Priority, Sort::Updated] {
        menu = menu.item(item(
            said::sort(sort).into(),
            filters.sort == sort,
            with(&|next| next.sort = sort),
        ));
    }
    menu
}

/// The Linear team facet, built as the Project facet is: on a Board with
/// two teams or more ([`trackers::offers_teams`]).
fn team_button(view: &BoardView, wide: bool, cx: &Context<'_, BoardView>) -> Option<AnyElement> {
    let backlog = &view.app.read(cx).trackers.backlog;
    let filters = backlog.board.clone();
    let teams = trackers::teams(backlog.issues());
    if !trackers::offers_teams(&teams, &filters) {
        return None;
    }
    let label: SharedString = filters
        .team
        .as_ref()
        .map_or(ALL_TEAMS, |team| team.label.as_str())
        .to_owned()
        .into();
    let board = cx.entity().downgrade();
    Some(
        Button::new("board-team")
            .outline()
            .dense()
            .label(label.clone())
            .max_w(px(if wide { TEAM_WIDEST } else { TEAM_NARROW }))
            // Only a label longer than "All teams" can truncate.
            .when(label.len() > ALL_TEAMS.len(), |button| button.tip(label))
            .dropdown_caret(true)
            .probe("board-team")
            .dropdown_menu(move |menu, window, _| team_menu(menu, &filters, &teams, &board, window))
            .into_any_element(),
    )
}

/// The team facet's menu: every team, then each team by key.
fn team_menu(
    menu: PopupMenu,
    filters: &Filters,
    teams: &[Team],
    board: &gpui::WeakEntity<BoardView>,
    window: &Window,
) -> PopupMenu {
    let item = |label: SharedString, team: Option<Team>| {
        let board = board.clone();
        let checked =
            filters.team.as_ref().map(|team| &team.id) == team.as_ref().map(|team| &team.id);
        let change = filters.with_team(team);
        PopupMenuItem::new(label)
            .checked(checked)
            .on_click(move |_, _, cx| {
                let change = change.clone();
                let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
            })
    };
    let rows = menu_fit::Rows {
        items: 1 + teams.len(),
        separators: usize::from(!teams.is_empty()),
    };
    let menu = menu_fit::fit(menu, rows, window)
        .item(item(ALL_TEAMS.into(), None))
        .separator();
    teams.iter().fold(menu, |menu, team| {
        menu.item(item(team.label.clone().into(), Some(team.clone())))
    })
}

/// "Updated 4 min ago", tinted when a source's rows are stale: on a wide
/// Board only.
fn stamp(view: &BoardView, wide: bool, cx: &App) -> Option<AnyElement> {
    let backlog = &view.app.read(cx).trackers.backlog;
    if !wide || backlog.freshness().is_empty() {
        return None;
    }
    let stale = trackers::stale(backlog.freshness());
    Some(
        div()
            .flex_none()
            .text_small()
            .text_color(if stale {
                cx.theme().warning
            } else {
                cx.theme().muted_foreground
            })
            .child(stamp_text(view, cx))
            .into_any_element(),
    )
}

/// The stamp's words.
fn stamp_text(view: &BoardView, cx: &App) -> String {
    let backlog = &view.app.read(cx).trackers.backlog;
    trackers::stamp(backlog.freshness()).map_or_else(
        || said::NEVER_UPDATED.to_owned(),
        |at| {
            let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
            said::updated(&crate::strings::review::ago(at, now))
        },
    )
}

/// Refresh: its icon turns until every source has answered.
fn refresh_button(view: &BoardView, wide: bool, cx: &Context<'_, BoardView>) -> impl IntoElement {
    let backlog = &view.app.read(cx).trackers.backlog;
    let tooltip: SharedString = if wide || backlog.freshness().is_empty() {
        said::REFRESH.into()
    } else {
        format!("{} · {}", said::REFRESH, stamp_text(view, cx)).into()
    };
    Refresh::new("board-refresh", backlog.refreshing)
        .map(|button| button.ghost().dense().tip(tooltip))
        .on_click(|_, window, cx| window.dispatch_action(RefreshIssues.boxed_clone(), cx))
}

/// The banners: one per distinct failure.
fn banners(view: &BoardView, cx: &App) -> Vec<Banner> {
    let app = view.app.read(cx);
    let store = app.store();
    trackers::banners(app.trackers.backlog.freshness(), |source| match source {
        TrackerSource::Github { repo, project } => repo.clone().unwrap_or_else(|| {
            store
                .project(*project)
                .map(|project| project.name.as_str().to_owned())
                .unwrap_or_default()
        }),
        TrackerSource::Linear { account } => account.to_string(),
    })
}

/// The banners under the toolbar, if any source failed.
pub(super) fn failures(view: &BoardView, cx: &Context<'_, BoardView>) -> Option<AnyElement> {
    let banners = banners(view, cx);
    if banners.is_empty() {
        return None;
    }
    let warning = cx.theme().warning;
    Some(
        v_flex()
            .flex_none()
            .px_4()
            .pb(px(BANNER_GAP))
            .gap(px(BANNER_GAP))
            .children(banners.iter().enumerate().map(|(at, banner)| {
                h_flex()
                    .id(("board-banner", at))
                    .h(px(BANNER))
                    .gap_2()
                    .px_3()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(warning.opacity(0.45))
                    .bg(warning.opacity(0.08))
                    .text_small()
                    .text_color(cx.theme().foreground)
                    .tip(said::banner_sources(banner))
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(warning),
                    )
                    .child(div().min_w_0().truncate().child(said::banner(banner)))
            }))
            .into_any_element(),
    )
}
