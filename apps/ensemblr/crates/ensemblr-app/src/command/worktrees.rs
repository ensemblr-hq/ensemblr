//! Phase 21's command table: cutting a Child worktree with a chat in it,
//! merging one back and discarding one (ADR 0205, 0206). They sit in the
//! File menu, the palette and the shortcut reference through
//! `command::all()`, like every command; each acts on the selected
//! Workspace and asks which child where it needs one.

use gpui::{Action, Div, Entity};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::state::app::AppState;
use crate::state::review::ReviewState;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::review::agents::dialogs::{self, Choice};

gpui::actions!(
    ensemblr,
    [
        /// Asks a name, cuts a Child worktree and opens a chat in it.
        NewChatInChildWorktree,
        /// Asks which Child worktree to merge back into the root.
        MergeChildWorktree,
        /// Asks which Child worktree to discard.
        DiscardChildWorktree
    ]
);

/// Every phase 21 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum WorktreeCommand {
    /// "New Chat in Child Worktree…".
    NewChat,
    /// "Merge Worktree…".
    Merge,
    /// "Discard Worktree…".
    Discard,
}

impl WorktreeCommand {
    /// Every command in table order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 3] = [Self::NewChat, Self::Merge, Self::Discard];
}

/// Phase 21's table: File, with no keys; merging and discarding in a group
/// of their own.
pub(crate) const COMMANDS: &[Command] = &[
    Command {
        id: CommandId::Worktree(WorktreeCommand::NewChat),
        places: &[(MenuPlace::File, 0)],
        keys: Keys::None,
        scope: Scope::Window,
    },
    Command {
        id: CommandId::Worktree(WorktreeCommand::Merge),
        places: &[(MenuPlace::File, 3)],
        keys: Keys::None,
        scope: Scope::Window,
    },
    Command {
        id: CommandId::Worktree(WorktreeCommand::Discard),
        places: &[(MenuPlace::File, 3)],
        keys: Keys::None,
        scope: Scope::Window,
    },
];

/// Whether `command` can run now: a connected window with a Workspace
/// selected; merging and discarding also need a live child to pick.
pub(crate) const fn availability(command: WorktreeCommand, ctx: &Ctx) -> Availability {
    if !ctx.window_open {
        return Availability::Disabled(DisabledReason::NoWindow);
    }
    if !ctx.connected {
        return Availability::Disabled(DisabledReason::Disconnected);
    }
    if ctx.selected.is_none() {
        return Availability::Disabled(DisabledReason::NothingSelected);
    }
    match command {
        WorktreeCommand::Merge | WorktreeCommand::Discard if ctx.live_children == 0 => {
            Availability::Disabled(DisabledReason::NoChildWorktree)
        }
        _ => Availability::Live,
    }
}

/// The action `command` dispatches.
pub(crate) fn action(command: WorktreeCommand) -> Box<dyn Action> {
    match command {
        WorktreeCommand::NewChat => Box::new(NewChatInChildWorktree),
        WorktreeCommand::Merge => Box::new(MergeChildWorktree),
        WorktreeCommand::Discard => Box::new(DiscardChildWorktree),
    }
}

/// Its menu and palette label.
pub(crate) const fn label(command: WorktreeCommand) -> &'static str {
    match command {
        WorktreeCommand::NewChat => "New Chat in Child Worktree…",
        WorktreeCommand::Merge => "Merge Worktree…",
        WorktreeCommand::Discard => "Discard Worktree…",
    }
}

/// `root` with the handlers of phase 21's commands, each while it is live.
pub(crate) fn attach(
    root: Div,
    ctx: &Ctx,
    app: &Entity<AppState>,
    review: &Entity<ReviewState>,
    chat: &Entity<ChatTabsView>,
) -> Div {
    use super::handlers::on;
    let (a, c) = (app.clone(), chat.clone());
    let root = on(
        root,
        CommandId::Worktree(WorktreeCommand::NewChat),
        ctx,
        move |_: &NewChatInChildWorktree, window, cx| {
            let _field = dialogs::new_chat(a.clone(), c.clone(), window, cx);
        },
    );
    let (a, r) = (app.clone(), review.clone());
    let root = on(
        root,
        CommandId::Worktree(WorktreeCommand::Merge),
        ctx,
        move |_: &MergeChildWorktree, window, cx| dialogs::pick(Choice::Merge, &a, &r, window, cx),
    );
    let (a, r) = (app.clone(), review.clone());
    on(
        root,
        CommandId::Worktree(WorktreeCommand::Discard),
        ctx,
        move |_: &DiscardChildWorktree, window, cx| {
            dialogs::pick(Choice::Discard, &a, &r, window, cx);
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, WorktreeCommand, action, availability, label};
    use crate::command::tests::contexts;
    use crate::command::{Availability, CommandId, DisabledReason};

    #[test]
    fn the_table_holds_the_three_commands_with_labels_and_actions() {
        let ids: Vec<_> = COMMANDS.iter().map(|command| command.id).collect();
        let all = WorktreeCommand::ALL.map(CommandId::Worktree);
        assert_eq!(ids, all);
        for command in WorktreeCommand::ALL {
            assert_ne!(label(command), "");
            assert!(!gpui::is_no_action(action(command).as_ref()));
        }
        assert!(label(WorktreeCommand::NewChat).ends_with('…'));
    }

    #[test]
    fn merge_and_discard_need_a_live_child_and_a_new_chat_does_not() {
        let contexts = contexts();
        let (_, selected) = contexts
            .iter()
            .find(|(name, _)| *name == "workspace selected")
            .unwrap();
        let mut without = selected.clone();
        without.live_children = 0;
        let mut with = selected.clone();
        with.live_children = 2;
        for command in [WorktreeCommand::Merge, WorktreeCommand::Discard] {
            assert_eq!(
                availability(command, &without),
                Availability::Disabled(DisabledReason::NoChildWorktree)
            );
            assert_eq!(availability(command, &with), Availability::Live);
        }
        assert_eq!(
            availability(WorktreeCommand::NewChat, &without),
            Availability::Live
        );
    }

    #[test]
    fn nothing_runs_without_a_window_a_connection_or_a_selection() {
        let contexts = contexts();
        let (_, selected) = contexts
            .iter()
            .find(|(name, _)| *name == "workspace selected")
            .unwrap();
        let mut ctx = selected.clone();
        ctx.live_children = 1;
        ctx.window_open = false;
        assert_eq!(
            availability(WorktreeCommand::Merge, &ctx),
            Availability::Disabled(DisabledReason::NoWindow)
        );
        ctx.window_open = true;
        ctx.connected = false;
        assert_eq!(
            availability(WorktreeCommand::NewChat, &ctx),
            Availability::Disabled(DisabledReason::Disconnected)
        );
        ctx.connected = true;
        ctx.selected = None;
        assert_eq!(
            availability(WorktreeCommand::Discard, &ctx),
            Availability::Disabled(DisabledReason::NothingSelected)
        );
    }
}
