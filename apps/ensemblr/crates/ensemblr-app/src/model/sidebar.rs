//! The sidebar's rows from the summaries: the pinned group, the Projects in
//! the user's order (under their own header while the pinned group shows),
//! their Workspaces, collapse, the filter and the Needs you count (phase 7,
//! Builder B).
//!
//! Rows hold ids only, so a Workspace whose mark or last line changed keeps
//! its row and the list re-lays out that one row ([`splice`]). They are
//! worked out when the store's revision, the layout or the filter change,
//! never while drawing (`docs/gpui.md` §Lists).

use std::ops::Range;

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::{ProjectId, WorkspaceId};

use crate::model::project::{AppProject, ProjectKey};
use crate::model::workspaces::Store;
use crate::state::layout::SavedLayout;

/// A Project header's height.
pub(crate) const HEADER_HEIGHT: f32 = 28.;

/// A Workspace row's height: two lines.
pub(crate) const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// One row of the sidebar's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Row {
    /// The pinned group's header.
    PinnedHeader,
    /// The Projects' header, which sets them apart from the pinned group
    /// above; listed only below one.
    ProjectsHeader,
    /// A Project's header.
    ProjectHeader {
        /// The Project.
        id: ProjectId,
        /// How many of its Workspaces it lists, or would when unfolded.
        count: u32,
        /// Its Workspaces are folded away.
        collapsed: bool,
    },
    /// A Workspace, under the pinned header or its Project's.
    Workspace {
        /// The Workspace.
        id: WorkspaceId,
        /// Whether it sits in the pinned group.
        pinned: bool,
    },
}

/// Whether `workspace` matches `filter`: its name, branch or Project's
/// name holds the filter's text, any case. An empty filter matches all.
pub(crate) fn matches(store: &Store, workspace: &WorkspaceSummary, filter: &str) -> bool {
    text_matches(workspace.name.as_str(), filter)
        || text_matches(workspace.branch.as_str(), filter)
        || store
            .project(workspace.project)
            .is_some_and(|project| text_matches(project.name.as_str(), filter))
}

/// Whether `text` holds `filter`, any case; an empty filter holds in all.
fn text_matches(text: &str, filter: &str) -> bool {
    let filter = filter.trim();
    filter.is_empty() || text.to_lowercase().contains(&filter.to_lowercase())
}

/// Where a Workspace's row is listed, and so the order it moves in: the
/// pinned group, or its Project (by the clone that stands for it,
/// [`AppProject::rep`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// The pinned group.
    Pinned,
    /// A Project, its unpinned Workspaces, on every Environment.
    Project(ProjectId),
}

/// The Project `rep` stands for.
fn project_of(projects: &[AppProject], rep: ProjectId) -> Option<&AppProject> {
    projects.iter().find(|project| project.rep() == rep)
}

/// The group `workspace`'s row is listed in.
pub(crate) fn group_of(
    store: &Store,
    projects: &[AppProject],
    workspace: WorkspaceId,
) -> Option<Group> {
    let summary = store.workspace(workspace)?;
    Some(if summary.pinned {
        Group::Pinned
    } else {
        let project = projects
            .iter()
            .find(|project| project.holds(summary.project))?;
        Group::Project(project.rep())
    })
}

/// `group`'s live Workspaces in the user's order; one the order doesn't
/// hold goes last, by creation.
pub(crate) fn members(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
    group: Group,
) -> Vec<WorkspaceId> {
    let (listed, kept): (Vec<WorkspaceId>, &[WorkspaceId]) = match group {
        Group::Pinned => (
            store.live().filter(|w| w.pinned).map(|w| w.id).collect(),
            &layout.pinned_order,
        ),
        Group::Project(rep) => {
            let Some(project) = project_of(projects, rep) else {
                return Vec::new();
            };
            (
                store
                    .live()
                    .filter(|w| project.holds(w.project) && !w.pinned)
                    .map(|w| w.id)
                    .collect(),
                layout.order_of(project),
            )
        }
    };
    in_order(listed, kept)
}

/// `listed` in `kept`'s order; what `kept` doesn't hold follows, in the
/// order it was listed.
fn in_order<T: Copy + PartialEq>(listed: Vec<T>, kept: &[T]) -> Vec<T> {
    let mut ordered: Vec<T> = kept
        .iter()
        .copied()
        .filter(|item| listed.contains(item))
        .collect();
    let rest: Vec<T> = listed
        .into_iter()
        .filter(|item| !ordered.contains(item))
        .collect();
    ordered.extend(rest);
    ordered
}

/// `project`'s live, unpinned Workspaces in the user's order; one the
/// order doesn't hold goes last, by creation.
pub(crate) fn workspaces_of(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
    project: ProjectId,
) -> Vec<WorkspaceId> {
    members(store, projects, layout, Group::Project(project))
}

/// `order` with `moved` taken out and put in `onto`'s place: dropped on a
/// row below it lands after that row, on one above it before, so a drag
/// reaches every place, the first and the last too. `None` when either
/// isn't in `order`, or they are the same.
pub(crate) fn placed<T: Copy + PartialEq>(order: &[T], moved: T, onto: T) -> Option<Vec<T>> {
    let from = order.iter().position(|item| *item == moved)?;
    let to = order.iter().position(|item| *item == onto)?;
    if from == to {
        return None;
    }
    let mut order = order.to_vec();
    let item = order.remove(from);
    order.insert(to, item);
    Some(order)
}

/// The Projects' order with `moved` dropped on `onto`.
pub(crate) fn projects_placed(
    projects: &[AppProject],
    moved: ProjectId,
    onto: ProjectId,
) -> Option<Vec<ProjectKey>> {
    let reps: Vec<ProjectId> = projects.iter().map(AppProject::rep).collect();
    let order = placed(&reps, moved, onto)?;
    Some(
        order
            .into_iter()
            .filter_map(|rep| project_of(projects, rep).map(|project| project.key.clone()))
            .collect(),
    )
}

/// The order of `moved`'s group with it dropped on `onto`; `None` when
/// `onto` is in another group, since a drag doesn't pin, unpin or move a
/// Workspace to another Project.
pub(crate) fn workspace_placed(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
    moved: WorkspaceId,
    onto: WorkspaceId,
) -> Option<(Group, Vec<WorkspaceId>)> {
    let group = group_of(store, projects, moved)?;
    if group_of(store, projects, onto)? != group {
        return None;
    }
    let order = placed(&members(store, projects, layout, group), moved, onto)?;
    Some((group, order))
}

/// Keeps `order` as `group`'s order.
pub(crate) fn keep(
    saved: &mut SavedLayout,
    projects: &[AppProject],
    (group, order): (Group, Vec<WorkspaceId>),
) {
    match group {
        Group::Pinned => saved.pinned_order = order,
        Group::Project(rep) => {
            if let Some(project) = project_of(projects, rep) {
                saved.set_order_of(project, order);
            }
        }
    }
}

/// The sidebar's rows: the pinned group, then each Project with its
/// Workspaces unless folded, under the Projects' header when the pinned
/// group is listed. While filtering, folding is ignored, and only
/// matching Workspaces and the Projects that hold one are listed.
pub(crate) fn rows(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
    filter: &str,
) -> Vec<Row> {
    let filtering = !filter.trim().is_empty();
    let mut rows = Vec::new();
    let pinned: Vec<WorkspaceId> = members(store, projects, layout, Group::Pinned)
        .into_iter()
        .filter(|id| {
            store
                .workspace(*id)
                .is_some_and(|workspace| matches(store, workspace, filter))
        })
        .collect();
    let pinned_listed = !pinned.is_empty();
    if pinned_listed {
        rows.push(Row::PinnedHeader);
        rows.extend(
            pinned
                .into_iter()
                .map(|id| Row::Workspace { id, pinned: true }),
        );
    }
    let projects_start = rows.len();
    for project in projects {
        let listed: Vec<WorkspaceId> = workspaces_of(store, projects, layout, project.rep())
            .into_iter()
            .filter(|id| {
                store
                    .workspace(*id)
                    .is_some_and(|workspace| matches(store, workspace, filter))
            })
            .collect();
        // A Project whose own name matches stays listed, even with no Workspace.
        let named = filtering && text_matches(project.name.as_str(), filter);
        if filtering && listed.is_empty() && !named {
            continue;
        }
        let collapsed = !filtering && layout.is_collapsed(project);
        rows.push(Row::ProjectHeader {
            id: project.rep(),
            count: u32::try_from(listed.len()).unwrap_or(u32::MAX),
            collapsed,
        });
        if !collapsed {
            rows.extend(
                listed
                    .into_iter()
                    .map(|id| Row::Workspace { id, pinned: false }),
            );
        }
    }
    if pinned_listed && rows.len() > projects_start {
        rows.insert(projects_start, Row::ProjectsHeader);
    }
    rows
}

/// The Workspaces in the order the sidebar lists them, folded ones
/// included: what Next and Previous Workspace step through.
pub(crate) fn order(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
) -> Vec<WorkspaceId> {
    members(store, projects, layout, Group::Pinned)
        .into_iter()
        .chain(
            projects
                .iter()
                .flat_map(|project| workspaces_of(store, projects, layout, project.rep())),
        )
        .collect()
}

pub(crate) use super::step;

/// The order of `workspace`'s group, the pinned one or its Project's,
/// with it moved one place up or down; `None` when it can't go further,
/// or isn't there.
pub(crate) fn moved(
    store: &Store,
    projects: &[AppProject],
    layout: &SavedLayout,
    workspace: WorkspaceId,
    down: bool,
) -> Option<(Group, Vec<WorkspaceId>)> {
    let group = group_of(store, projects, workspace)?;
    let mut order = members(store, projects, layout, group);
    let at = order.iter().position(|id| *id == workspace)?;
    let to = if down {
        at.checked_add(1)?
    } else {
        at.checked_sub(1)?
    };
    if to >= order.len() {
        return None;
    }
    order.swap(at, to);
    Some((group, order))
}

/// The one range of `old` to replace, and how many rows of `new` take its
/// place, so the list keeps every row outside it; `None` when nothing
/// changed. `changed` is a Workspace whose row stays but whose inside
/// changed: its row is re-laid out alone. A range that reaches `old`'s
/// end takes the row before it too, since the last row is laid out with
/// room below it that the row taking its place at the end must gain and
/// it must lose.
pub(crate) fn splice(
    old: &[Row],
    new: &[Row],
    changed: Option<WorkspaceId>,
) -> Option<(Range<usize>, usize)> {
    if old == new {
        let at = changed.and_then(|changed| {
            new.iter()
                .position(|row| matches!(row, Row::Workspace { id, .. } if *id == changed))
        })?;
        return Some((at..at + 1, 1));
    }
    let prefix = old
        .iter()
        .zip(new)
        .take_while(|(one, two)| one == two)
        .count();
    let (old_rest, new_rest) = (old.get(prefix..)?, new.get(prefix..)?);
    let suffix = old_rest
        .iter()
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(|(one, two)| one == two)
        .count();
    let (start, end) = (prefix, old.len() - suffix);
    let count = new.len() - prefix - suffix;
    if end == old.len() && start > 0 {
        return Some((start - 1..end, count + 1));
    }
    Some((start..end, count))
}

/// The row ↑ or ↓ moves the keyboard to from row `from`: the next one,
/// or the one before, that takes it (a Project's header or a Workspace;
/// the pinned group's and the Projects' headers don't). `None` at either
/// end.
pub(crate) fn next_stop(rows: &[Row], from: usize, forward: bool) -> Option<usize> {
    let reachable = |at: &usize| {
        !matches!(
            rows.get(*at),
            Some(Row::PinnedHeader | Row::ProjectsHeader) | None
        )
    };
    if forward {
        (from + 1..rows.len()).find(reachable)
    } else {
        (0..from.min(rows.len())).rev().find(reachable)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;

    use super::{Group, Row, next_stop, placed, splice, step};
    use crate::model::project::{AppProject, ProjectKey, of_store};
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::model::workspaces::{Everything, Store};
    use crate::state::layout::SavedLayout;
    use ensemblr_core::{ProjectId, WorkspaceId};

    /// What a layout from before phase 19 holds for Project `n`.
    fn old(n: u128) -> ProjectKey {
        project_id(n).to_string().parse().expect("a bare id reads")
    }
    fn projects_of(store: &Store, layout: &SavedLayout) -> Vec<AppProject> {
        crate::model::project::ordered(of_store(store), layout)
    }
    fn rows(store: &Store, layout: &SavedLayout, filter: &str) -> Vec<Row> {
        super::rows(store, &projects_of(store, layout), layout, filter)
    }
    fn order(store: &Store, layout: &SavedLayout) -> Vec<WorkspaceId> {
        super::order(store, &projects_of(store, layout), layout)
    }
    fn moved(
        store: &Store,
        layout: &SavedLayout,
        workspace: WorkspaceId,
        down: bool,
    ) -> Option<(Group, Vec<WorkspaceId>)> {
        super::moved(store, &projects_of(store, layout), layout, workspace, down)
    }
    fn projects_placed(
        store: &Store,
        layout: &SavedLayout,
        moved: ProjectId,
        onto: ProjectId,
    ) -> Option<Vec<ProjectKey>> {
        super::projects_placed(&projects_of(store, layout), moved, onto)
    }
    fn workspace_placed(
        store: &Store,
        layout: &SavedLayout,
        moved: WorkspaceId,
        onto: WorkspaceId,
    ) -> Option<(Group, Vec<WorkspaceId>)> {
        super::workspace_placed(store, &projects_of(store, layout), layout, moved, onto)
    }
    fn keep(store: &Store, layout: &mut SavedLayout, placed: (Group, Vec<WorkspaceId>)) {
        let projects = projects_of(store, layout);
        super::keep(layout, &projects, placed);
    }

    fn store() -> Store {
        let mut pinned = workspace(4, 2, "Pinned one");
        pinned.pinned = true;
        let mut archived = workspace(5, 2, "Archived");
        archived.lifecycle = ensemblr_core::Lifecycle::Archived;
        let mut store = Store::default();
        store.reset(Everything {
            projects: vec![project(1, "ensemblr"), project(2, "concierge")],
            workspaces: vec![
                workspace(1, 1, "Sidebar rows"),
                workspace(2, 1, "Board drag"),
                workspace(3, 2, "Tray menu"),
                pinned,
                archived,
            ],
            ..Everything::default()
        });
        store
    }

    fn ws(n: u128) -> Row {
        Row::Workspace {
            id: workspace_id(n),
            pinned: false,
        }
    }

    fn header(n: u128, count: u32, collapsed: bool) -> Row {
        Row::ProjectHeader {
            id: project_id(n),
            count,
            collapsed,
        }
    }

    #[test]
    fn rows_flatten_pinned_then_projects_by_creation() {
        let rows = rows(&store(), &SavedLayout::default(), "");
        assert_eq!(
            rows,
            [
                Row::PinnedHeader,
                Row::Workspace {
                    id: workspace_id(4),
                    pinned: true
                },
                Row::ProjectsHeader,
                header(1, 2, false),
                ws(1),
                ws(2),
                header(2, 1, false),
                ws(3),
            ]
        );
    }

    #[test]
    fn the_projects_header_shows_only_below_the_pinned_group() {
        let mut store = store();
        let unpinned = workspace(4, 2, "Pinned one");
        store.apply(WorkspacesEvent::WorkspaceChanged(unpinned));

        let rows = rows(&store, &SavedLayout::default(), "");

        assert_eq!(rows[0], header(1, 2, false));
        assert!(!rows.contains(&Row::ProjectsHeader), "{rows:?}");
    }

    #[test]
    fn the_projects_header_goes_when_the_filter_leaves_no_project() {
        let rows = rows(&store(), &SavedLayout::default(), "pinned one");
        assert_eq!(rows, [Row::PinnedHeader, pinned_row(4)]);
    }

    #[test]
    fn a_project_matching_the_filter_lists_all_its_workspaces() {
        let rows = rows(&store(), &SavedLayout::default(), "ENSEMB");
        assert_eq!(rows, [header(1, 2, false), ws(1), ws(2)]);
    }

    #[test]
    fn a_project_matching_the_filter_lists_even_with_no_workspace() {
        let mut store = store();
        store.apply(WorkspacesEvent::ProjectChanged(project(3, "Quiet repo")));
        let rows = rows(&store, &SavedLayout::default(), "quiet");
        assert_eq!(rows, [header(3, 0, false)]);
    }

    #[test]
    fn a_workspace_match_lists_only_the_matching_workspaces_of_its_project() {
        let rows = rows(&store(), &SavedLayout::default(), "drag");
        assert_eq!(rows, [header(1, 1, false), ws(2)]);
    }

    #[test]
    fn a_project_with_no_match_and_no_matching_workspace_hides() {
        let rows = rows(&store(), &SavedLayout::default(), "tray");
        assert_eq!(rows, [header(2, 1, false), ws(3)]);
    }

    #[test]
    fn the_users_order_and_folding_hold() {
        let layout = SavedLayout {
            project_order: vec![old(2)],
            workspace_order: [(old(1), vec![workspace_id(2)])].into(),
            collapsed: [old(2)].into(),
            ..SavedLayout::default()
        };

        let rows = rows(&store(), &layout, "");

        assert_eq!(
            rows[2..],
            [
                Row::ProjectsHeader,
                header(2, 1, true),
                header(1, 2, false),
                ws(2),
                ws(1)
            ]
        );
    }

    #[test]
    fn the_filter_keeps_matches_and_their_projects_and_unfolds() {
        let mut layout = SavedLayout::default();
        layout.collapsed.insert(old(1));

        assert_eq!(
            rows(&store(), &layout, "drag"),
            [header(1, 1, false), ws(2)]
        );
        assert_eq!(
            rows(&store(), &layout, "CONCIERGE")[0..2],
            [
                Row::PinnedHeader,
                Row::Workspace {
                    id: workspace_id(4),
                    pinned: true
                }
            ]
        );
        let none = rows(&store(), &layout, "nothing like it");
        assert!(none.is_empty(), "{none:?}");
    }

    #[test]
    fn one_changed_workspace_splices_its_row_alone() {
        let layout = SavedLayout::default();
        let mut store = store();
        let before = rows(&store, &layout, "");
        let mut changed = workspace(2, 1, "Board drag");
        changed.activity.last_line = Some("Moving the card".to_owned());
        let result = store.apply(WorkspacesEvent::WorkspaceChanged(changed));
        let after = rows(&store, &layout, "");

        let crate::model::workspaces::Changed::Workspace(id) = result else {
            panic!("{result:?}");
        };
        assert_eq!(splice(&before, &after, Some(id)), Some((5..6, 1)));
    }

    #[test]
    fn a_new_workspace_splices_only_where_it_goes() {
        let layout = SavedLayout::default();
        let mut store = store();
        let before = rows(&store, &layout, "");
        store.apply(WorkspacesEvent::WorkspaceChanged(workspace(
            6, 1, "New one",
        )));
        let after = rows(&store, &layout, "");

        assert_eq!(splice(&before, &after, None), Some((3..6, 4)));
        assert_eq!(splice(&after, &after, None), None);
    }

    #[test]
    fn rows_added_or_removed_at_the_end_relay_the_old_last_row() {
        let a = Row::Workspace {
            id: workspace_id(1),
            pinned: false,
        };
        let b = Row::Workspace {
            id: workspace_id(2),
            pinned: false,
        };
        assert_eq!(splice(&[a], &[a, b], None), Some((0..1, 2)), "appended");
        assert_eq!(splice(&[a, b], &[a], None), Some((0..2, 1)), "removed");
        assert_eq!(splice(&[], &[a], None), Some((0..0, 1)), "the first");
    }

    #[test]
    fn next_and_previous_wrap_through_the_sidebar_order() {
        let order = order(&store(), &SavedLayout::default());
        assert_eq!(
            order,
            [
                workspace_id(4),
                workspace_id(1),
                workspace_id(2),
                workspace_id(3)
            ]
        );
        assert_eq!(step(&order, None, true), Some(workspace_id(4)));
        assert_eq!(
            step(&order, Some(workspace_id(3)), true),
            Some(workspace_id(4))
        );
        assert_eq!(
            step(&order, Some(workspace_id(4)), false),
            Some(workspace_id(3))
        );
        assert_eq!(step::<WorkspaceId>(&[], None, true), None);
    }

    #[test]
    fn moving_a_workspace_swaps_it_within_its_project() {
        let layout = SavedLayout::default();
        assert_eq!(
            moved(&store(), &layout, workspace_id(1), true),
            Some((
                Group::Project(project_id(1)),
                vec![workspace_id(2), workspace_id(1)]
            ))
        );
        assert_eq!(moved(&store(), &layout, workspace_id(1), false), None);
        assert_eq!(moved(&store(), &layout, workspace_id(3), true), None);
    }

    /// [`store`] with Workspace 6 pinned beside 4.
    fn two_pinned() -> Store {
        let mut store = store();
        let mut also = workspace(6, 1, "Pinned two");
        also.pinned = true;
        store.apply(WorkspacesEvent::WorkspaceChanged(also));
        store
    }

    fn pinned_row(n: u128) -> Row {
        Row::Workspace {
            id: workspace_id(n),
            pinned: true,
        }
    }

    #[test]
    fn a_dropped_item_takes_the_place_of_the_one_it_lands_on() {
        let order = [1, 2, 3];
        assert_eq!(placed(&order, 1, 2), Some(vec![2, 1, 3]), "one down");
        assert_eq!(placed(&order, 1, 3), Some(vec![2, 3, 1]), "to the end");
        assert_eq!(placed(&order, 3, 1), Some(vec![3, 1, 2]), "to the top");
        assert_eq!(placed(&order, 3, 2), Some(vec![1, 3, 2]), "one up");
        assert_eq!(placed(&order, 2, 2), None, "onto itself");
        assert_eq!(placed(&order, 4, 2), None, "not listed");
    }

    #[test]
    fn a_project_dropped_one_place_down_moves() {
        let layout = SavedLayout::default();
        assert_eq!(
            projects_placed(&store(), &layout, project_id(1), project_id(2)),
            Some(vec![
                ProjectKey::Only(crate::model::environment::At::new(
                    crate::model::environment::UNKNOWN,
                    project_id(2)
                )),
                ProjectKey::Only(crate::model::environment::At::new(
                    crate::model::environment::UNKNOWN,
                    project_id(1)
                ))
            ])
        );
    }

    #[test]
    fn pinned_workspaces_keep_the_users_order() {
        let layout = SavedLayout {
            pinned_order: vec![workspace_id(6)],
            ..SavedLayout::default()
        };
        assert_eq!(
            rows(&two_pinned(), &layout, "")[..3],
            [Row::PinnedHeader, pinned_row(6), pinned_row(4)]
        );
        assert_eq!(
            order(&two_pinned(), &layout)[..2],
            [workspace_id(6), workspace_id(4)]
        );
    }

    #[test]
    fn a_workspace_drops_only_within_its_group() {
        let (store, mut layout) = (two_pinned(), SavedLayout::default());
        let pinned = workspace_placed(&store, &layout, workspace_id(4), workspace_id(6));
        assert_eq!(
            pinned,
            Some((Group::Pinned, vec![workspace_id(6), workspace_id(4)]))
        );
        let in_project = workspace_placed(&store, &layout, workspace_id(1), workspace_id(2));
        assert_eq!(
            in_project,
            Some((
                Group::Project(project_id(1)),
                vec![workspace_id(2), workspace_id(1)]
            ))
        );
        assert_eq!(
            workspace_placed(&store, &layout, workspace_id(1), workspace_id(4)),
            None,
            "a drag doesn't pin"
        );
        assert_eq!(
            workspace_placed(&store, &layout, workspace_id(1), workspace_id(3)),
            None,
            "nor move to another Project"
        );

        keep(&store, &mut layout, pinned.unwrap());
        keep(&store, &mut layout, in_project.unwrap());
        assert_eq!(layout.pinned_order, [workspace_id(6), workspace_id(4)]);
        assert_eq!(
            rows(&store, &layout, "")[..7],
            [
                Row::PinnedHeader,
                pinned_row(6),
                pinned_row(4),
                Row::ProjectsHeader,
                header(1, 2, false),
                ws(2),
                ws(1)
            ]
        );
    }

    #[test]
    fn a_pinned_workspace_moves_by_keyboard_within_the_pinned_group() {
        assert_eq!(
            moved(
                &two_pinned(),
                &SavedLayout::default(),
                workspace_id(4),
                true
            ),
            Some((Group::Pinned, vec![workspace_id(6), workspace_id(4)]))
        );
    }

    #[test]
    fn up_and_down_skip_the_group_headers_and_stop_at_the_ends() {
        let rows = [
            Row::PinnedHeader,
            ws(4),
            Row::ProjectsHeader,
            Row::ProjectHeader {
                id: project_id(1),
                count: 1,
                collapsed: false,
            },
            ws(1),
        ];
        assert_eq!(next_stop(&rows, 1, true), Some(3), "past Projects");
        assert_eq!(next_stop(&rows, 3, true), Some(4));
        assert_eq!(next_stop(&rows, 4, true), None);
        assert_eq!(
            next_stop(&rows, 1, false),
            None,
            "the pinned header takes no stop"
        );
        assert_eq!(next_stop(&rows, 3, false), Some(1), "past Projects");
        assert_eq!(next_stop(&rows, 4, false), Some(3));
    }
}
