//! The tray's state from the summaries: its menu, attention when a
//! Workspace needs the user, and its tooltip (phase 7, Builder C); and
//! which Workspaces need the user, for the notifications that say so.
//!
//! The menu is the command table's: its `MenuPlace::Tray` commands in
//! their groups, a line between groups, and the first group (Open
//! Ensemblr) followed, under a line, by every live Workspace an agent runs
//! or waits in, the ones that wait first, each opening that Workspace.

use std::collections::BTreeMap;

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::{Lifecycle, WorkspaceId};

use crate::command::{Command, CommandId, MenuPlace};
use crate::model::workspaces::Store;

/// One line of the tray's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A command. `OpenWorkspaceById` shows its Workspace's name.
    Command(CommandId),
    /// A line between groups.
    Separator,
}

/// What the tray shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tray {
    /// Its menu, top to bottom.
    pub(crate) entries: Vec<Entry>,
    /// How many Workspaces wait for the user; the icon asks for attention
    /// while it isn't 0.
    pub(crate) waiting: u32,
}

/// The menus the tray may still be showing. A pick names an entry by its
/// menu's generation and its place in it, so a click on a menu drawn before
/// the last change runs the entry it showed, or nothing, never its
/// neighbour in the new menu.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    generation: u16,
    current: Vec<Entry>,
    previous: Vec<Entry>,
}

impl Shown {
    /// Shows `entries`: answers the generation their ids carry.
    pub(crate) fn show(&mut self, entries: &[Entry]) -> u16 {
        if entries != self.current.as_slice() {
            self.generation = self.generation.wrapping_add(1);
            self.previous = std::mem::replace(&mut self.current, entries.to_vec());
        }
        self.generation
    }

    /// The id of the entry at `index` of the menu of `generation`.
    pub(crate) fn id(generation: u16, index: u16) -> u32 {
        u32::from(generation) << 16 | u32::from(index)
    }

    /// The entry the tray's `id` names, while its menu is one of the last
    /// two shown.
    pub(crate) fn picked(&self, id: u32) -> Option<Entry> {
        let generation = u16::try_from(id >> 16).ok()?;
        let index = usize::try_from(id & 0xffff).ok()?;
        let entries = if generation == self.generation {
            &self.current
        } else if generation == self.generation.wrapping_sub(1) {
            &self.previous
        } else {
            return None;
        };
        entries.get(index).copied()
    }
}

/// The most busy Workspaces the menu lists: waiting ones come first, so
/// those dropped only run, and the Main window shows them all; fifty would
/// run the native menu off the screen.
const MOST_WORKSPACES: usize = 12;

/// The tray `commands` and `store` make.
pub(crate) fn tray(commands: &[Command], store: &Store) -> Tray {
    let mut placed: Vec<(u8, CommandId)> = commands
        .iter()
        .filter(|command| !is_data(command.id))
        .filter_map(|command| {
            let (_, group) = command
                .places
                .iter()
                .find(|(place, _)| *place == MenuPlace::Tray)?;
            Some((*group, command.id))
        })
        .collect();
    placed.sort_by_key(|(group, _)| *group);
    let mut groups = placed.chunk_by(|one, other| one.0 == other.0);
    let mut entries: Vec<Entry> = groups
        .next()
        .into_iter()
        .flatten()
        .map(|(_, id)| Entry::Command(*id))
        .collect();
    let busy = busy(store);
    let waiting =
        u32::try_from(busy.iter().filter(|workspace| waits(workspace)).count()).unwrap_or(u32::MAX);
    if !busy.is_empty() && !entries.is_empty() {
        entries.push(Entry::Separator);
    }
    entries.extend(
        busy.iter()
            .take(MOST_WORKSPACES)
            .map(|workspace| Entry::Command(CommandId::OpenWorkspaceById(workspace.id))),
    );
    for group in groups {
        if !entries.is_empty() {
            entries.push(Entry::Separator);
        }
        entries.extend(group.iter().map(|(_, id)| Entry::Command(*id)));
    }
    Tray { entries, waiting }
}

/// Whether `id` carries data, so the table can't list it as one item.
const fn is_data(id: CommandId) -> bool {
    matches!(
        id,
        CommandId::OpenWorkspaceById(_) | CommandId::MoveToColumn(_)
    )
}

/// The live Workspaces an agent runs or waits in, the ones that wait
/// first, each group by creation.
fn busy(store: &Store) -> Vec<&WorkspaceSummary> {
    let mut busy: Vec<&WorkspaceSummary> = store
        .workspaces()
        .filter(|workspace| workspace.lifecycle == Lifecycle::Live)
        .filter(|workspace| {
            workspace.activity.running > 0 || workspace.activity.waiting > 0 || waits(workspace)
        })
        .collect();
    busy.sort_by_key(|workspace| !waits(workspace));
    busy
}

/// Whether an agent in `workspace` waits for the user.
fn waits(workspace: &WorkspaceSummary) -> bool {
    workspace.activity.waiting > 0 || matches!(workspace.activity.mark, Mark::NeedsYou { .. })
}

/// The live Workspaces whose mark says an agent needs the user, and for
/// what.
pub(crate) fn needing_you(store: &Store) -> BTreeMap<WorkspaceId, NeedsYou> {
    store
        .workspaces()
        .filter(|workspace| workspace.lifecycle == Lifecycle::Live)
        .filter_map(|workspace| match workspace.activity.mark {
            Mark::NeedsYou { why } => Some((workspace.id, why)),
            _ => None,
        })
        .collect()
}

/// What needs the user `now` that didn't `before`, or needs it for
/// something else: what a notification announces.
pub(crate) fn newly_needing(
    before: &BTreeMap<WorkspaceId, NeedsYou>,
    now: &BTreeMap<WorkspaceId, NeedsYou>,
) -> Vec<(WorkspaceId, NeedsYou)> {
    now.iter()
        .filter(|(workspace, why)| before.get(workspace) != Some(why))
        .map(|(workspace, why)| (*workspace, *why))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pick_from_a_menu_drawn_before_a_change_runs_what_it_showed() {
        let old = [
            Entry::Command(CommandId::ShowMainWindow),
            Entry::Command(CommandId::StopAllAndQuit),
        ];
        let new = [
            Entry::Command(CommandId::ShowMainWindow),
            Entry::Separator,
            Entry::Command(CommandId::Quit),
        ];
        let mut shown = Shown::default();
        let first = shown.show(&old);
        assert_eq!(shown.show(&old), first, "the same menu keeps its ids");
        let second = shown.show(&new);
        assert_ne!(second, first);

        assert_eq!(shown.picked(Shown::id(first, 1)), Some(old[1]));
        assert_eq!(shown.picked(Shown::id(second, 2)), Some(new[2]));
        assert_eq!(shown.picked(Shown::id(second, 9)), None);
        shown.show(&old);
        shown.show(&new);
        // The first menu, shown again since and replaced twice: too old to trust.
        assert_eq!(shown.picked(Shown::id(first, 1)), None);
    }

    use ensemblr_client::{SetupState, WorkState};
    use ensemblr_core::activity::Activity;
    use ensemblr_core::{
        BoardColumn, BranchName, NameState, Ownership, PermissionMode, WorkspaceName,
    };

    use super::*;
    use crate::command::{Keys, Scope};

    /// The tray's commands as the table places them.
    const TABLE: &[Command] = &[
        Command {
            id: CommandId::Quit,
            places: &[(MenuPlace::App, 3), (MenuPlace::Tray, 1)],
            keys: Keys::Global("secondary-q"),
            scope: Scope::App,
        },
        Command {
            id: CommandId::ShowBoard,
            places: &[(MenuPlace::View, 0)],
            keys: Keys::None,
            scope: Scope::Window,
        },
        Command {
            id: CommandId::ShowMainWindow,
            places: &[(MenuPlace::Tray, 0)],
            keys: Keys::None,
            scope: Scope::App,
        },
        Command {
            id: CommandId::StopAllAndQuit,
            places: &[(MenuPlace::App, 3), (MenuPlace::Tray, 1)],
            keys: Keys::None,
            scope: Scope::App,
        },
    ];

    /// Returns test Workspace `n` with the given `activity`.
    fn workspace(n: u8, activity: Activity) -> WorkspaceSummary {
        WorkspaceSummary {
            id: format!("0192f2a0-7c1e-7d3a-9b4e-0000000000{n:02x}")
                .parse()
                .unwrap(),
            project: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
            name: WorkspaceName::new(format!("workspace-{n}")).unwrap(),
            naming: NameState::default(),
            branch: BranchName::new(format!("me/workspace-{n}")).unwrap(),
            ownership: Ownership::Cut,
            base: None,
            column: BoardColumn::InProgress,
            rank: String::new(),
            pinned: false,
            locked: false,
            lifecycle: Lifecycle::Live,
            state: WorkState::Ready,
            setup: SetupState::Succeeded,
            changes: None,
            permission_mode: PermissionMode::WorkspaceTrusted,
            activity,
            pr: None,
            pr_number: None,
            moved_to: None,
            children: Vec::new(),
            asked_from_another_machine: false,
            running: Vec::new(),
            linear_issue: None,
        }
    }

    fn running(count: u32) -> Activity {
        Activity {
            mark: Mark::Working,
            running: count,
            ..Activity::default()
        }
    }

    fn needs(why: NeedsYou) -> Activity {
        Activity {
            mark: Mark::NeedsYou { why },
            waiting: 1,
            ..Activity::default()
        }
    }

    fn store(workspaces: Vec<WorkspaceSummary>) -> Store {
        Store {
            revision: 1,
            workspaces: workspaces
                .into_iter()
                .map(|workspace| (workspace.id, workspace))
                .collect(),
            ..Store::default()
        }
    }

    fn opens(workspace: &WorkspaceSummary) -> Entry {
        Entry::Command(CommandId::OpenWorkspaceById(workspace.id))
    }

    #[test]
    fn the_menu_opens_ensemblr_then_the_busy_workspaces_waiting_first_then_quits() {
        let idle = workspace(1, Activity::default());
        let working = workspace(2, running(2));
        let asking = workspace(3, needs(NeedsYou::Question));
        let mut archived = workspace(4, running(1));
        archived.lifecycle = Lifecycle::Archived;

        let tray = tray(
            TABLE,
            &store(vec![idle, working.clone(), asking.clone(), archived]),
        );

        assert_eq!(
            tray.entries,
            [
                Entry::Command(CommandId::ShowMainWindow),
                Entry::Separator,
                opens(&asking),
                opens(&working),
                Entry::Separator,
                Entry::Command(CommandId::Quit),
                Entry::Command(CommandId::StopAllAndQuit),
            ]
        );
        assert_eq!(tray.waiting, 1);
    }

    #[test]
    fn the_menu_lists_at_most_twelve_busy_workspaces_keeping_the_waiting_ones() {
        let mut workspaces: Vec<WorkspaceSummary> =
            (1..=20).map(|n| workspace(n, running(1))).collect();
        let asking = workspace(21, needs(NeedsYou::Question));
        workspaces.push(asking.clone());

        let tray = tray(TABLE, &store(workspaces));

        let listed: Vec<&Entry> = tray
            .entries
            .iter()
            .filter(|entry| matches!(entry, Entry::Command(CommandId::OpenWorkspaceById(_))))
            .collect();
        assert_eq!(listed.len(), MOST_WORKSPACES);
        assert_eq!(listed[0], &opens(&asking));
        assert_eq!(tray.waiting, 1);
    }

    #[test]
    fn with_nothing_running_the_menu_is_the_tables_alone() {
        let tray = tray(TABLE, &store(vec![workspace(1, Activity::default())]));

        assert_eq!(
            tray.entries,
            [
                Entry::Command(CommandId::ShowMainWindow),
                Entry::Separator,
                Entry::Command(CommandId::Quit),
                Entry::Command(CommandId::StopAllAndQuit),
            ]
        );
        assert_eq!(tray.waiting, 0);
    }

    #[test]
    fn the_real_table_opens_ensemblr_first_and_quits_last() {
        let tray = tray(
            crate::command::COMMANDS,
            &store(vec![workspace(1, running(1))]),
        );

        assert_eq!(
            tray.entries.first(),
            Some(&Entry::Command(CommandId::ShowMainWindow))
        );
        assert_eq!(
            tray.entries[tray.entries.len() - 2..],
            [
                Entry::Command(CommandId::Quit),
                Entry::Command(CommandId::StopAllAndQuit),
            ]
        );
    }

    #[test]
    fn a_workspace_announces_what_it_newly_needs_once() {
        let approval = workspace(1, needs(NeedsYou::Approval));
        let question = workspace(2, needs(NeedsYou::Question));
        let before = needing_you(&store(vec![approval.clone()]));
        let now = needing_you(&store(vec![approval.clone(), question.clone()]));

        assert_eq!(
            newly_needing(&before, &now),
            [(question.id, NeedsYou::Question)]
        );
        assert_eq!(newly_needing(&now, &now), []);
        let asked_again = needing_you(&store(vec![workspace(1, needs(NeedsYou::Question))]));
        assert_eq!(
            newly_needing(&before, &asked_again),
            [(approval.id, NeedsYou::Question)]
        );
    }
}
