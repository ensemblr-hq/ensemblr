//! Phase 11's commands (the lead's): Plan Mode and AFK, the plan's review,
//! restoring a checkpoint, attaching a folder, linking a directory, and
//! the compute queue. Phase 7's table gets them through one
//! [`CommandId::Agent`], so this file is their table, availability and
//! actions, and [`super::all`] lays them out with the rest.
//!
//! Every handler sits on the Main window's root (`handlers::attach`), so a
//! command is live exactly when [`availability`] says. The two toggles
//! keep Ensemblr 0.2's chords (⌥⇧P, ⌥⇧A, guide 13) in the composer's key
//! context, so a menu shows no chord for them (Q23).

pub(crate) mod handlers;

use gpui::{Action, actions};

use super::chat::COMPOSER_CONTEXT;
use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::View;

actions!(
    ensemblr,
    [
        /// Turns the open tab's Plan Mode on or off.
        TogglePlanMode,
        /// Turns the open tab's AFK on or off.
        ToggleAfkMode,
        /// Approves the plan that waits: a turn implements it.
        ApprovePlan,
        /// Asks for changes to the plan that waits.
        RefinePlan,
        /// Hands the plan that waits to a new chat.
        HandOffPlan,
        /// Opens the plan that waits in the code surface.
        OpenPlan,
        /// Picks a checkpoint of the selected Workspace to restore.
        RestoreCheckpoint,
        /// Picks folders to attach.
        AttachFolder,
        /// Picks a directory outside the Workspace for the chat to read.
        LinkDirectory,
        /// Brings the compute queue's panel into view.
        ShowComputeQueue,
    ]
);

/// Every phase 11 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum AgentCommand {
    TogglePlanMode,
    ToggleAfkMode,
    ApprovePlan,
    RefinePlan,
    HandOffPlan,
    OpenPlan,
    RestoreCheckpoint,
    AttachFolder,
    LinkDirectory,
    ShowComputeQueue,
}

impl AgentCommand {
    /// Every one, in the table's order: what the tests hold the table to.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 10] = [
        Self::TogglePlanMode,
        Self::ToggleAfkMode,
        Self::ApprovePlan,
        Self::RefinePlan,
        Self::HandOffPlan,
        Self::OpenPlan,
        Self::RestoreCheckpoint,
        Self::AttachFolder,
        Self::LinkDirectory,
        Self::ShowComputeQueue,
    ];
}

/// A phase 11 command's entry.
const fn command(id: AgentCommand, places: &'static [(MenuPlace, u8)], keys: Keys) -> Command {
    Command {
        id: CommandId::Agent(id),
        places,
        keys,
        scope: Scope::Window,
    }
}

/// Phase 11's table, in menu order within each place: the toggles and the
/// plan's decisions in Edit after phase 8's Send and Stop, Restore
/// Checkpoint after them, the two pickers in File beside Attach File, the
/// queue in View after the chat tabs' group.
pub(crate) const COMMANDS: &[Command] = &[
    command(
        AgentCommand::AttachFolder,
        &[(MenuPlace::File, 0)],
        Keys::None,
    ),
    command(
        AgentCommand::LinkDirectory,
        &[(MenuPlace::File, 0)],
        Keys::None,
    ),
    command(
        AgentCommand::TogglePlanMode,
        &[(MenuPlace::Edit, 1)],
        Keys::Context(COMPOSER_CONTEXT, "alt-shift-p"),
    ),
    command(
        AgentCommand::ToggleAfkMode,
        &[(MenuPlace::Edit, 1)],
        Keys::Context(COMPOSER_CONTEXT, "alt-shift-a"),
    ),
    command(
        AgentCommand::ApprovePlan,
        &[(MenuPlace::Edit, 2)],
        Keys::None,
    ),
    command(
        AgentCommand::RefinePlan,
        &[(MenuPlace::Edit, 2)],
        Keys::None,
    ),
    command(
        AgentCommand::HandOffPlan,
        &[(MenuPlace::Edit, 2)],
        Keys::None,
    ),
    command(AgentCommand::OpenPlan, &[(MenuPlace::Edit, 2)], Keys::None),
    command(
        AgentCommand::RestoreCheckpoint,
        &[(MenuPlace::Edit, 3)],
        Keys::None,
    ),
    command(
        AgentCommand::ShowComputeQueue,
        &[(MenuPlace::View, 11)],
        Keys::None,
    ),
];

/// Whether `id` can run in `ctx`: on a selected Workspace's chat tabs,
/// connected; the plan's four only while its plan waits; Restore
/// Checkpoint on a selected Workspace none of whose turns runs; the
/// queue's panel whenever the window is open.
pub(crate) fn availability(id: AgentCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let window = if ctx.window_open {
        Live
    } else {
        Disabled(DisabledReason::NoWindow)
    };
    let connected = |live: Availability| match live {
        Live if !ctx.connected => Disabled(DisabledReason::Disconnected),
        live => live,
    };
    let shown = match window {
        Live if ctx.view != View::Workspace || ctx.selected.is_none() => {
            Disabled(DisabledReason::NoChatTabs)
        }
        live => connected(live),
    };
    match id {
        // The composer's own controls: a sub-agent's tab has none.
        AgentCommand::TogglePlanMode
        | AgentCommand::ToggleAfkMode
        | AgentCommand::AttachFolder
        | AgentCommand::LinkDirectory => match shown {
            Live if ctx.chat.sub_agent => Disabled(DisabledReason::SubAgent),
            shown => shown,
        },
        AgentCommand::ApprovePlan
        | AgentCommand::RefinePlan
        | AgentCommand::HandOffPlan
        | AgentCommand::OpenPlan => match shown {
            Live if !ctx.agent.plan_pending => Disabled(DisabledReason::NoPlan),
            shown => shown,
        },
        AgentCommand::RestoreCheckpoint => match window {
            Live if ctx.selected.is_none() => Disabled(DisabledReason::NothingSelected),
            Live if ctx.agent.turns_running => Disabled(DisabledReason::TurnsRunning),
            live => connected(live),
        },
        AgentCommand::ShowComputeQueue => window,
    }
}

/// The action `id` dispatches.
pub(crate) fn action(id: AgentCommand) -> Box<dyn Action> {
    match id {
        AgentCommand::TogglePlanMode => Box::new(TogglePlanMode),
        AgentCommand::ToggleAfkMode => Box::new(ToggleAfkMode),
        AgentCommand::ApprovePlan => Box::new(ApprovePlan),
        AgentCommand::RefinePlan => Box::new(RefinePlan),
        AgentCommand::HandOffPlan => Box::new(HandOffPlan),
        AgentCommand::OpenPlan => Box::new(OpenPlan),
        AgentCommand::RestoreCheckpoint => Box::new(RestoreCheckpoint),
        AgentCommand::AttachFolder => Box::new(AttachFolder),
        AgentCommand::LinkDirectory => Box::new(LinkDirectory),
        AgentCommand::ShowComputeQueue => Box::new(ShowComputeQueue),
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentCommand, COMMANDS, action, availability};
    use crate::command::tests::contexts;
    use crate::command::{Availability, CommandId, Ctx, DisabledReason};
    use crate::model::agent::AgentCtx;
    use crate::strings::commands::{label, reason};

    #[test]
    fn every_phase_11_command_is_in_the_table_once_with_its_words_and_action() {
        let listed: Vec<AgentCommand> = COMMANDS
            .iter()
            .map(|command| match command.id {
                CommandId::Agent(id) => id,
                other => panic!("{other:?} isn't a phase 11 command"),
            })
            .collect();
        let mut sorted = listed.clone();
        sorted.sort_unstable();
        let mut all = AgentCommand::ALL.to_vec();
        all.sort_unstable();
        assert_eq!(sorted, all);
        for id in AgentCommand::ALL {
            assert!(!label(CommandId::Agent(id)).trim().is_empty(), "{id:?}");
            assert!(!gpui::is_no_action(action(id).as_ref()), "{id:?}");
        }
    }

    #[test]
    fn the_plans_commands_wait_for_a_plan_and_restore_for_the_turns_to_end() {
        let contexts = contexts();
        let selected = &contexts[3].1;
        let pending = Ctx {
            agent: AgentCtx {
                plan_pending: true,
                turns_running: false,
            },
            ..selected.clone()
        };
        let running = Ctx {
            agent: AgentCtx {
                plan_pending: false,
                turns_running: true,
            },
            ..selected.clone()
        };
        for id in AgentCommand::ALL {
            for (name, ctx) in &contexts {
                if let Availability::Disabled(why) = availability(id, ctx) {
                    assert!(!reason(why).trim().is_empty(), "{id:?} in {name}");
                }
            }
            assert!(availability(id, &pending).is_live(), "{id:?}");
        }
        assert_eq!(
            availability(AgentCommand::ApprovePlan, selected),
            Availability::Disabled(DisabledReason::NoPlan)
        );
        assert_eq!(
            availability(AgentCommand::RestoreCheckpoint, &running),
            Availability::Disabled(DisabledReason::TurnsRunning)
        );
        assert!(availability(AgentCommand::TogglePlanMode, &running).is_live());
    }

    #[test]
    fn a_sub_agents_tab_offers_no_composer_control_and_still_answers_its_plan() {
        let contexts = contexts();
        let selected = &contexts[3].1;
        let sub_agent = Ctx {
            chat: crate::model::chat::ChatCtx {
                sub_agent: true,
                ..selected.chat
            },
            agent: AgentCtx {
                plan_pending: true,
                turns_running: false,
            },
            ..selected.clone()
        };
        for id in [
            AgentCommand::TogglePlanMode,
            AgentCommand::ToggleAfkMode,
            AgentCommand::AttachFolder,
            AgentCommand::LinkDirectory,
        ] {
            assert_eq!(
                availability(id, &sub_agent),
                Availability::Disabled(DisabledReason::SubAgent),
                "{id:?}"
            );
        }
        assert!(availability(AgentCommand::ApprovePlan, &sub_agent).is_live());
    }
}
