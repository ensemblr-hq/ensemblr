//! The Board's toolbar: the filter, the Project facet, the Backlog's
//! issue view (source facet, Assignee, sort, phase 14), the Linear team
//! facet, its freshness stamp and Refresh, and the one primary button, New
//! workspace. Under it, one banner per distinct source failure, its
//! sources folded. Below [`WIDE`] the stamp goes into Refresh's tooltip and
//! the filter narrows, so the toolbar fits the narrowest window.

use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
use ensemblr_core::{BoardColumn, ProjectId};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::settings_parts::choices::{Lead, PickRow, pick_button};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action, Anchor, AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use std::rc::Rc;

use super::BoardView;
use crate::command::NewWorkspace;
use crate::command::integrations::{IntegrationsCommand, RefreshIssues};
use crate::model::trackers::{self, AssigneeFilter, Banner, Filters, Sort, SourceFacet, Team};
use crate::state::app::AppState;
use crate::strings::board as words;
use crate::strings::integrations::linear::{ALL_TEAMS, TEAM};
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

/// Below this Board width the issue view, the team facet and the column
/// navigator fold into one Filters menu, so the filter keeps its width.
const ROOMY: f32 = 1100.;

/// The least the filter takes, at any width: it gives way down to this
/// when a language's buttons run longer than the toolbar has room for.
const FILTER_LEAST: f32 = 120.;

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
    let roomy = view.width.get() >= ROOMY;
    h_flex()
        .flex_none()
        .h(px(HEIGHT))
        .gap_2()
        .px_4()
        .child(
            Input::new(filter)
                .dense()
                .w(px(if wide { FILTER_WIDTH } else { FILTER_NARROW }))
                .min_w(px(FILTER_LEAST))
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).small()),
        )
        .child(facet_button(view, cx))
        .when(roomy, |bar| {
            bar.when(overflowing(view), |bar| bar.child(columns_button(view, cx)))
                .when(has_issues(view, cx), |bar| {
                    bar.child(issue_view_button(view, cx))
                })
                .children(team_button(view, wide, cx))
        })
        .children(filters_button(view, roomy, cx))
        .child(h_flex().flex_1())
        .children(stamp(view, wide, cx))
        .child(refresh_button(view, wide, cx))
        .child(new_workspace_button(view, cx))
}

/// The one primary button: New Workspace, or, while a Tracker issue is
/// selected on the Board that no Workspace holds, Create Workspace from Issue,
/// which runs what Enter on the card runs.
fn new_workspace_button(view: &BoardView, cx: &App) -> Button {
    let (label, action) = primary_action(view, cx);
    Button::new("board-new-workspace")
        .primary()
        .dense()
        .icon(IconName::Plus)
        .label(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// What the primary button of `view` says and dispatches, from the
/// Backlog's selection in `cx`: New Workspace, or, with a Tracker issue
/// selected that no Workspace holds, the label and action of Create Workspace
/// from Issue.
pub(super) fn primary_action(view: &BoardView, cx: &App) -> (&'static str, Box<dyn Action>) {
    if view.app.read(cx).free_issue().is_some() {
        let id = IntegrationsCommand::CreateWorkspaceFromIssue;
        (
            crate::strings::integrations::label(id),
            crate::command::integrations::action(id),
        )
    } else {
        (words::NEW_WORKSPACE.get(), NewWorkspace.boxed_clone())
    }
}

/// Whether the wells run past either edge of the Board.
fn overflowing(view: &BoardView) -> bool {
    let (left, right) = super::column::overflow(view);
    left || right
}

/// The column navigator: each column's name and how many cards it holds;
/// picking one scrolls its well wholly into view. Only where the wells
/// don't all fit.
fn columns_button(view: &BoardView, cx: &Context<'_, BoardView>) -> impl IntoElement {
    let counts = column_counts(view);
    let board = cx.entity().downgrade();
    Button::new("board-columns-nav")
        .outline()
        .dense()
        .label(words::COLUMNS)
        .dropdown_caret(true)
        .tip(words::COLUMNS_TIP)
        .probe("board-columns-nav")
        .dropdown_menu(move |menu, window, cx| {
            column_rows(Menu::new(), &counts, &board).build(menu, window, cx)
        })
}

/// Each column and how many cards it holds.
fn column_counts(view: &BoardView) -> Vec<(BoardColumn, usize)> {
    view.columns
        .iter()
        .map(|column| (column.kind, column.cards.len()))
        .collect()
}

/// The column navigator's rows: picking one pages its well into view.
fn column_rows(
    rows: Menu,
    counts: &[(BoardColumn, usize)],
    board: &gpui::WeakEntity<BoardView>,
) -> Menu {
    counts.iter().fold(rows, |rows, (kind, count)| {
        let (board, kind, count) = (board.clone(), *kind, *count);
        rows.item_with_icon(
            PopupMenuItem::element(move |_, cx| {
                h_flex()
                    .w_full()
                    .gap_4()
                    .justify_between()
                    .child(words::column(kind))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(count.to_string()),
                    )
            })
            .on_click(move |_, _, cx| {
                let _gone = board.update(cx, |board, cx| board.reveal_column(kind, cx));
            }),
        )
    })
}

/// The Filters menu of a Board that is `roomy` or not, read through `cx`:
/// which Workspaces `view` shows, once a pickup started one, and below
/// [`ROOMY`] also the issue view, the team facet and the column navigator,
/// each under its heading. None when none applies.
fn filters_button(
    view: &BoardView,
    roomy: bool,
    cx: &Context<'_, BoardView>,
) -> Option<AnyElement> {
    let state = view.app.read(cx);
    let backlog = &state.trackers.backlog;
    let pickups_only = backlog.board.pickups;
    let pickups = pickups_only
        || state
            .store()
            .live()
            .any(|workspace| workspace.pickup.is_some());
    let filters = backlog.board.clone();
    let issues = !roomy && has_issues(view, cx);
    let people = trackers::assignees(backlog.issues());
    let facets = source_facets(backlog.freshness(), filters.source);
    let teams = trackers::teams(backlog.issues());
    let teams = (!roomy && trackers::offers_teams(&teams, &filters)).then_some(teams);
    let counts = (!roomy && overflowing(view)).then(|| column_counts(view));
    if !pickups && !issues && teams.is_none() && counts.is_none() {
        return None;
    }
    let board = cx.entity().downgrade();
    Some(
        Button::new("board-filters")
            .outline()
            .dense()
            .label(if pickups_only {
                words::FILTERS_PICKUPS
            } else {
                words::FILTERS
            })
            .dropdown_caret(true)
            .probe("board-filters")
            .dropdown_menu(move |menu, window, cx| {
                let mut rows = Menu::new();
                if pickups {
                    rows = workspace_rows(rows, &filters, &board);
                }
                if issues {
                    rows = issue_view_rows(rows, &filters, &people, &facets, &board);
                }
                if let Some(teams) = &teams {
                    rows = team_rows(rows.heading(TEAM), &filters, teams, &board);
                }
                if let Some(counts) = &counts {
                    rows = column_rows(rows.heading(words::COLUMNS), counts, &board);
                }
                rows.build(menu, window, cx)
            })
            .into_any_element(),
    )
}

/// The Workspaces section of the Filters menu: every one, or those pickups
/// started, the one `filters` has on checked.
fn workspace_rows(rows: Menu, filters: &Filters, board: &gpui::WeakEntity<BoardView>) -> Menu {
    [
        (words::WORKSPACES_ALL, false),
        (words::WORKSPACES_PICKUPS, true),
    ]
    .into_iter()
    .fold(rows.heading(words::WORKSPACES), |rows, (label, only)| {
        let board = board.clone();
        let change = Filters {
            pickups: only,
            ..filters.clone()
        };
        rows.row(
            Row::new(label)
                .checked(filters.pickups == only)
                .on_click(move |_, _, cx| {
                    let change = change.clone();
                    let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
                }),
        )
    })
}

/// A Project in the facet: its id, name and GitHub remote, if it has one.
type Faceted = (ProjectId, SharedString, Option<String>);

/// The Project facet, each Project with its owner's avatar.
fn facet_button(view: &BoardView, cx: &mut Context<'_, BoardView>) -> impl IntoElement {
    let app = view.app.read(cx);
    // One entry for each Project, whichever Environments hold a clone.
    let projects: Vec<Faceted> = crate::model::project::merge(app.project_stores())
        .into_iter()
        .map(|project| {
            let name = project.name.as_str().to_owned().into();
            let remote = app
                .store()
                .project(project.rep())
                .and_then(|info| info.remote.clone());
            (project.rep(), name, remote)
        })
        .collect();
    let facet = view.app.read(cx).trackers.backlog.board_project;
    let chosen = facet.and_then(|facet| projects.iter().find(|(id, ..)| *id == facet));
    let (shown, avatar) = match chosen {
        Some((id, name, _)) => (
            name.clone(),
            Some(project_avatar(&view.app, *id, px(FACET_MARK), cx)),
        ),
        None => (words::ALL_PROJECTS.into(), None),
    };
    let choices: Vec<Option<Faceted>> = std::iter::once(None)
        .chain(projects.into_iter().map(Some))
        .collect();
    let (board, app) = (cx.entity().downgrade(), view.app.clone());
    pick_button(
        Button::new("board-facet")
            .outline()
            .dense()
            .probe("board-facet")
            .children(avatar.map(|avatar| div().mr_1().child(avatar))),
        shown,
        Anchor::TopLeft,
        false,
        choices,
        move |index, project, _| {
            let (name, checked) = match project {
                Some((id, name, _)) => (name.clone(), facet == Some(*id)),
                None => (words::ALL_PROJECTS.into(), facet.is_none()),
            };
            PickRow {
                lead: Some(facet_lead(&app, project.as_ref().map(|(id, ..)| *id))),
                separate: index == 1,
                ..PickRow::plain(name, checked)
            }
        },
        move |project, _, cx| {
            let id = project.as_ref().map(|(id, ..)| *id);
            let _gone = board.update(cx, |board, cx| board.set_facet(id, cx));
        },
    )
}

/// The mark leading a Project facet row: `project`'s avatar, or the Board's
/// mark for every Project. `app` reads the avatar.
fn facet_lead(app: &Entity<AppState>, project: Option<ProjectId>) -> Lead {
    let app = app.clone();
    Lead {
        width: FACET_MARK,
        draw: Rc::new(move |_, cx| match project {
            Some(id) => project_avatar(&app, id, px(FACET_MARK), cx).into_any_element(),
            None => Icon::new(IconName::LayoutDashboard)
                .size(px(FACET_MARK))
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        }),
    }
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
    let facets = source_facets(backlog.freshness(), filters.source);
    let board = cx.entity().downgrade();
    Button::new("board-issue-view")
        .outline()
        .dense()
        .label(said::source(filters.source))
        .dropdown_caret(true)
        .probe("board-issue-view")
        .dropdown_menu(move |menu, window, cx| {
            issue_view_rows(Menu::new(), &filters, &people, &facets, &board).build(menu, window, cx)
        })
}

/// The source facets the issue view offers: `All`, then one per tracker the
/// freshness list carries, and the facet already chosen even when its
/// source has gone, so its row stays visible.
fn source_facets(freshness: &[SourceFreshness], chosen: SourceFacet) -> Vec<SourceFacet> {
    let mut facets = vec![SourceFacet::All];
    for facet in [
        SourceFacet::Linear,
        SourceFacet::Kaneo,
        SourceFacet::Github,
        SourceFacet::Gitlab,
    ] {
        let carried = freshness.iter().any(|fresh| {
            matches!(
                (&fresh.source, facet),
                (TrackerSource::Linear { .. }, SourceFacet::Linear)
                    | (TrackerSource::Kaneo { .. }, SourceFacet::Kaneo)
                    | (TrackerSource::Github { .. }, SourceFacet::Github)
                    | (TrackerSource::Gitlab { .. }, SourceFacet::Gitlab)
            )
        });
        if carried || chosen == facet {
            facets.push(facet);
        }
    }
    facets
}

/// The issue view's rows: a section each for source, Assignee and sort,
/// each under its heading.
fn issue_view_rows(
    rows: Menu,
    filters: &Filters,
    people: &[ensemblr_core::integrations::Person],
    facets: &[SourceFacet],
    board: &gpui::WeakEntity<BoardView>,
) -> Menu {
    let row = |label: SharedString, checked: bool, change: Filters| {
        let board = board.clone();
        Row::new(label).checked(checked).on_click(move |_, _, cx| {
            let change = change.clone();
            let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
        })
    };
    let with = |change: &dyn Fn(&mut Filters)| {
        let mut next = filters.clone();
        change(&mut next);
        next
    };
    let mut rows = rows.heading(said::SOURCE);
    for &facet in facets {
        rows = rows.row(row(
            said::source(facet).into(),
            filters.source == facet,
            filters.with_source(facet),
        ));
    }
    rows = rows.heading(said::ASSIGNEE);
    let fixed = [
        (said::ANYONE, AssigneeFilter::Anyone),
        (said::ME, AssigneeFilter::Me),
        (said::UNASSIGNED, AssigneeFilter::Unassigned),
    ];
    for (label, assignee) in fixed {
        let checked = filters.assignee == assignee;
        rows = rows.row(row(
            label.into(),
            checked,
            with(&|next| next.assignee = assignee.clone()),
        ));
    }
    for person in people {
        let assignee = AssigneeFilter::Person(person.id.clone());
        let checked = filters.assignee == assignee;
        rows = rows.row(row(
            person.name.clone().into(),
            checked,
            with(&|next| next.assignee = assignee.clone()),
        ));
    }
    rows = rows.heading(said::SORT_BY);
    for sort in [Sort::Priority, Sort::Updated] {
        rows = rows.row(row(
            said::sort(sort).into(),
            filters.sort == sort,
            with(&|next| next.sort = sort),
        ));
    }
    rows
}

/// The Linear team facet, built as the Project facet is: on a Board with
/// two teams or more ([`trackers::offers_teams`]). Only a label longer than
/// "All teams" can be cut, so only that one has a tooltip.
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
        .map_or(ALL_TEAMS.get(), |team| team.label.as_str())
        .to_owned()
        .into();
    let board = cx.entity().downgrade();
    let button = Button::new("board-team")
        .outline()
        .dense()
        .max_w(px(if wide { TEAM_WIDEST } else { TEAM_NARROW }))
        .when(label.len() > ALL_TEAMS.len(), |button| {
            button.tip(label.clone())
        })
        .probe("board-team");
    let choices = team_options(&teams);
    let shown_filters = filters.clone();
    Some(
        pick_button(
            button,
            label,
            Anchor::TopLeft,
            false,
            choices,
            move |index, team, _| PickRow {
                separate: index == 1,
                ..PickRow::plain(team_name(team.as_ref()), is_chosen(&filters, team.as_ref()))
            },
            move |team, _, cx| {
                let change = shown_filters.with_team(team.clone());
                let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
            },
        )
        .into_any_element(),
    )
}

/// What the team facet offers: every team, then each of `teams`.
fn team_options(teams: &[Team]) -> Vec<Option<Team>> {
    std::iter::once(None)
        .chain(teams.iter().cloned().map(Some))
        .collect()
}

/// What the team facet calls `team`, `None` being every team.
fn team_name(team: Option<&Team>) -> SharedString {
    team.map_or_else(|| ALL_TEAMS.into(), |team| team.label.clone().into())
}

/// Whether `filters` show `team`, `None` being every team.
fn is_chosen(filters: &Filters, team: Option<&Team>) -> bool {
    filters.team.as_ref().map(|team| &team.id) == team.map(|team| &team.id)
}

/// The team facet's rows in the combined Filters menu.
fn team_rows(
    rows: Menu,
    filters: &Filters,
    teams: &[Team],
    board: &gpui::WeakEntity<BoardView>,
) -> Menu {
    team_options(teams).into_iter().fold(rows, |rows, team| {
        let (board, checked, name) = (
            board.clone(),
            is_chosen(filters, team.as_ref()),
            team_name(team.as_ref()),
        );
        let change = filters.with_team(team);
        rows.row(Row::new(name).checked(checked).on_click(move |_, _, cx| {
            let change = change.clone();
            let _gone = board.update(cx, |board, cx| board.set_issue_filters(change, cx));
        }))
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
        || said::NEVER_UPDATED.to_string(),
        |at| {
            let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
            said::updated(
                &crate::strings::review::ago(at, now),
                trackers::stale(backlog.freshness()),
            )
        },
    )
}

/// Refresh: its icon turns until every source has answered.
fn refresh_button(view: &BoardView, wide: bool, cx: &Context<'_, BoardView>) -> impl IntoElement {
    let backlog = &view.app.read(cx).trackers.backlog;
    let tooltip: SharedString = if wide || backlog.freshness().is_empty() {
        said::REFRESH.into()
    } else {
        said::refresh_stamped(&stamp_text(view, cx)).into()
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
        TrackerSource::Github { repo, project } | TrackerSource::Gitlab { repo, project } => {
            repo.clone().unwrap_or_else(|| {
                store
                    .project(*project)
                    .map(|project| project.name.as_str().to_owned())
                    .unwrap_or_default()
            })
        }
        TrackerSource::Kaneo { account } => account.to_string(),
        TrackerSource::Linear { account } => account.to_string(),
    })
}

/// The banners under the toolbar, if any source failed.
///
/// They are `view`'s, drawn with `cx`.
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
                    .children(
                        match &banner.problem {
                            SourceProblem::GhNotAuthenticated => {
                                Some(crate::strings::review::GH_SIGN_IN.get().to_owned())
                            }
                            SourceProblem::GlabNotAuthenticated { host } => {
                                Some(crate::strings::review::glab_sign_in(
                                    (!host.is_empty()).then_some(host.as_str()),
                                ))
                            }
                            _ => None,
                        }
                        .map(|command| {
                            ensemblr_ui::parts::command_chip(
                                ("board-banner-command", at),
                                command,
                                cx,
                            )
                        }),
                    )
            }))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::workspaces::testing::project_id;

    fn fresh(source: TrackerSource) -> SourceFreshness {
        SourceFreshness {
            source,
            fetched_at: None,
            refreshing: false,
            failure: None,
            failure_since: None,
        }
    }

    #[test]
    fn a_github_only_user_is_offered_no_gitlab_facet() {
        let github = fresh(TrackerSource::Github {
            project: project_id(1),
            repo: None,
        });
        assert_eq!(
            source_facets(&[github], SourceFacet::All),
            vec![SourceFacet::All, SourceFacet::Github]
        );
    }

    #[test]
    fn the_chosen_facet_stays_offered_without_its_source() {
        assert_eq!(
            source_facets(&[], SourceFacet::Gitlab),
            vec![SourceFacet::All, SourceFacet::Gitlab]
        );
    }

    /// A connected Kaneo source offers its own Board facet.
    #[test]
    fn kaneo_source_offers_its_facet() {
        let kaneo = fresh(TrackerSource::Kaneo {
            account: ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(
                30,
            )),
        });
        assert_eq!(
            source_facets(&[kaneo], SourceFacet::All),
            vec![SourceFacet::All, SourceFacet::Kaneo]
        );
    }
}
