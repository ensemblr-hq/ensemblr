//! Phase 26's command-table entry: writing Linear's Work on issue custom
//! script from the palette, as the Settings row's button does.
use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};

pub(crate) mod handlers;

actions!(
    ensemblr,
    [
        /// Writes Ensemblr's entry in Linear's custom script file.
        SetUpLinearScript
    ]
);

/// Every phase 26 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum LinearScriptCommand {
    /// Makes Linear's Work on issue → Custom script open issues here.
    SetUp,
}

impl LinearScriptCommand {
    /// Every command in table order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 1] = [Self::SetUp];
}

/// Phase 26's table: the app menu's group 2, beside connecting Linear.
pub(crate) const COMMANDS: &[Command] = &[Command {
    id: CommandId::LinearScript(LinearScriptCommand::SetUp),
    places: &[(MenuPlace::App, 2)],
    keys: Keys::None,
    scope: Scope::Window,
}];

/// Whether `id` can run in `ctx`: with the window open and the daemon
/// connected.
pub(crate) fn availability(_: LinearScriptCommand, ctx: &Ctx) -> Availability {
    if !ctx.window_open {
        Availability::Disabled(DisabledReason::NoWindow)
    } else if !ctx.connected {
        Availability::Disabled(DisabledReason::Disconnected)
    } else {
        Availability::Live
    }
}

/// The action `id` dispatches.
pub(crate) fn action(_: LinearScriptCommand) -> Box<dyn Action> {
    Box::new(SetUpLinearScript)
}

/// Its menu and palette label.
pub(crate) fn label(_: LinearScriptCommand) -> &'static str {
    crate::strings::tr("commands-label-set-up-linear-script")
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, LinearScriptCommand, action, availability, label};
    use crate::command::tests::contexts;
    use crate::command::{Availability, CommandId, DisabledReason};

    #[test]
    fn the_command_is_in_the_table_once_with_its_words_and_action() {
        let ids: Vec<_> = COMMANDS.iter().map(|command| command.id).collect();
        assert_eq!(ids, [CommandId::LinearScript(LinearScriptCommand::SetUp)]);
        assert_ne!(label(LinearScriptCommand::SetUp).trim(), "");
        assert!(!gpui::is_no_action(
            action(LinearScriptCommand::SetUp).as_ref()
        ));
    }

    #[test]
    fn it_needs_the_window_and_the_daemon() {
        let contexts = contexts();
        let live = contexts
            .iter()
            .filter(|(_, ctx)| availability(LinearScriptCommand::SetUp, ctx).is_live())
            .count();
        assert!(live > 0, "it runs somewhere");
        for (name, ctx) in &contexts {
            let expected = if !ctx.window_open {
                Availability::Disabled(DisabledReason::NoWindow)
            } else if !ctx.connected {
                Availability::Disabled(DisabledReason::Disconnected)
            } else {
                Availability::Live
            };
            assert_eq!(
                availability(LinearScriptCommand::SetUp, ctx),
                expected,
                "{name}"
            );
        }
    }
}
