//! Phase 14's commands (Builder C's after step 0): the Linear view,
//! connecting Linear, adding a Machine Identity, a repository's Secrets,
//! refreshing the Backlog, the linked issue, and the commands on the
//! Board's selected Tracker issue. Phase 7's table gets them through one
//! [`CommandId::Integrations`]; each is in a menu, so the macOS menu bar
//! and the palette stay complete. Each runs `ui::integrations::run`,
//! which hands it to the part that owns its view.

pub(crate) mod handlers;

use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};

actions!(
    ensemblr,
    [
        /// Shows the Linear view.
        ShowLinear,
        /// Puts the keyboard in the Linear view's search box.
        FindIssues,
        /// Connects a Linear account.
        ConnectLinear,
        /// Adds an Infisical Machine Identity.
        AddInfisicalAccount,
        /// Shows the selected Workspace's repository's Secrets.
        ShowRepoSecrets,
        /// Refreshes the Backlog's Tracker issues from every source.
        RefreshIssues,
        /// Opens the selected Workspace's linked issue.
        OpenLinkedIssue,
        /// Opens the new Workspace dialog on its Issues tab.
        NewWorkspaceFromIssue,
        /// Opens the selected Tracker issue in Linear or GitHub.
        OpenIssue,
        /// Creates a Workspace from the selected Tracker issue.
        CreateWorkspaceFromIssue,
        /// Dismisses the selected Tracker issue from this Machine's
        /// Backlog.
        DismissIssue,
    ]
);

/// The Linear view's key context, where Find is bound.
pub(crate) const LINEAR_CONTEXT: &str = "Linear";

/// Every phase 14 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum IntegrationsCommand {
    ShowLinear,
    FindIssues,
    ConnectLinear,
    AddInfisicalAccount,
    ShowRepoSecrets,
    RefreshIssues,
    OpenLinkedIssue,
    NewWorkspaceFromIssue,
    OpenIssue,
    CreateWorkspaceFromIssue,
    DismissIssue,
}

impl IntegrationsCommand {
    /// Every one, in the table's order: what the tests hold the table to.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 11] = [
        Self::ShowLinear,
        Self::FindIssues,
        Self::RefreshIssues,
        Self::ConnectLinear,
        Self::AddInfisicalAccount,
        Self::NewWorkspaceFromIssue,
        Self::OpenIssue,
        Self::CreateWorkspaceFromIssue,
        Self::DismissIssue,
        Self::ShowRepoSecrets,
        Self::OpenLinkedIssue,
    ];
}

/// Why a phase 14 command can't run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum IntegrationsReason {
    /// No Linear OAuth client id is set.
    ClientIdMissing,
    /// The selected Workspace wasn't created from an issue.
    NoLinkedIssue,
    /// No Tracker issue is selected on the Board.
    NoIssueSelected,
}

/// A phase 14 command's entry.
const fn command(id: IntegrationsCommand, places: &'static [(MenuPlace, u8)]) -> Command {
    Command {
        id: CommandId::Integrations(id),
        places,
        keys: Keys::None,
        scope: Scope::Window,
    }
}

/// Phase 14's table: the views in View's group 12, the accounts in the
/// app menu's group 2 beside the Account's, the issues' in File's group 1,
/// and the Workspace's own in its menu's group 2.
pub(crate) const COMMANDS: &[Command] = &[
    // ⌘⇧L (Ctrl+Shift+L): L for Linear; no other table uses it.
    Command {
        id: CommandId::Integrations(IntegrationsCommand::ShowLinear),
        places: &[(MenuPlace::View, 12)],
        keys: Keys::Global("secondary-shift-l"),
        scope: Scope::Window,
    },
    // ⌘F (Ctrl+F) in the Linear view: a binding, in no menu; its box handles it.
    Command {
        id: CommandId::Integrations(IntegrationsCommand::FindIssues),
        places: &[],
        keys: Keys::Context(LINEAR_CONTEXT, "secondary-f"),
        scope: Scope::Window,
    },
    command(IntegrationsCommand::RefreshIssues, &[(MenuPlace::View, 12)]),
    command(IntegrationsCommand::ConnectLinear, &[(MenuPlace::App, 2)]),
    command(
        IntegrationsCommand::AddInfisicalAccount,
        &[(MenuPlace::App, 2)],
    ),
    Command {
        id: CommandId::Integrations(IntegrationsCommand::NewWorkspaceFromIssue),
        places: &[(MenuPlace::File, 1)],
        keys: Keys::Global("alt-secondary-n"),
        scope: Scope::Window,
    },
    command(IntegrationsCommand::OpenIssue, &[(MenuPlace::File, 1)]),
    command(
        IntegrationsCommand::CreateWorkspaceFromIssue,
        &[(MenuPlace::File, 1)],
    ),
    command(IntegrationsCommand::DismissIssue, &[(MenuPlace::File, 1)]),
    command(
        IntegrationsCommand::ShowRepoSecrets,
        &[(MenuPlace::Workspace, 2)],
    ),
    command(
        IntegrationsCommand::OpenLinkedIssue,
        &[(MenuPlace::Workspace, 2)],
    ),
];

/// Whether `id` can run in `ctx`: with the window open and the daemon
/// connected; Connect with a client id; the Workspace's on a selected
/// Workspace, its linked issue's when it has one; the issue's on a
/// selected Tracker issue.
pub(crate) fn availability(id: IntegrationsCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    use IntegrationsCommand as C;
    let open = if !ctx.window_open {
        Disabled(DisabledReason::NoWindow)
    } else if !ctx.connected {
        Disabled(DisabledReason::Disconnected)
    } else {
        Live
    };
    let why = |reason| Disabled(DisabledReason::Integrations(reason));
    let facts = &ctx.integrations;
    match (id, open) {
        (_, Disabled(why)) => Disabled(why),
        (C::ConnectLinear, _) if !facts.linear_client_id => {
            why(IntegrationsReason::ClientIdMissing)
        }
        (C::ShowRepoSecrets | C::OpenLinkedIssue, _) if ctx.selected.is_none() => {
            Disabled(DisabledReason::NothingSelected)
        }
        (C::OpenLinkedIssue, _) if !facts.linked_issue => why(IntegrationsReason::NoLinkedIssue),
        (C::OpenIssue | C::CreateWorkspaceFromIssue | C::DismissIssue, _)
            if !facts.issue_selected =>
        {
            why(IntegrationsReason::NoIssueSelected)
        }
        _ => Live,
    }
}

/// The action `id` dispatches.
pub(crate) fn action(id: IntegrationsCommand) -> Box<dyn Action> {
    match id {
        IntegrationsCommand::ShowLinear => Box::new(ShowLinear),
        IntegrationsCommand::FindIssues => Box::new(FindIssues),
        IntegrationsCommand::ConnectLinear => Box::new(ConnectLinear),
        IntegrationsCommand::AddInfisicalAccount => Box::new(AddInfisicalAccount),
        IntegrationsCommand::ShowRepoSecrets => Box::new(ShowRepoSecrets),
        IntegrationsCommand::RefreshIssues => Box::new(RefreshIssues),
        IntegrationsCommand::OpenLinkedIssue => Box::new(OpenLinkedIssue),
        IntegrationsCommand::NewWorkspaceFromIssue => Box::new(NewWorkspaceFromIssue),
        IntegrationsCommand::OpenIssue => Box::new(OpenIssue),
        IntegrationsCommand::CreateWorkspaceFromIssue => Box::new(CreateWorkspaceFromIssue),
        IntegrationsCommand::DismissIssue => Box::new(DismissIssue),
    }
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, IntegrationsCommand, action, availability};
    use crate::command::tests::contexts;
    use crate::command::{CommandId, Ctx};
    use crate::model::integrations::IntegrationsCtx;
    use crate::strings::commands::{label, reason};

    #[test]
    fn every_phase_14_command_is_in_the_table_once_with_its_words_and_action() {
        let mut listed: Vec<IntegrationsCommand> = COMMANDS
            .iter()
            .map(|command| match command.id {
                CommandId::Integrations(id) => id,
                other => panic!("{other:?} isn't a phase 14 command"),
            })
            .collect();
        listed.sort_unstable();
        let mut all = IntegrationsCommand::ALL.to_vec();
        all.sort_unstable();
        assert_eq!(listed, all);
        for id in IntegrationsCommand::ALL {
            assert!(
                !label(CommandId::Integrations(id)).trim().is_empty(),
                "{id:?}"
            );
            assert!(!gpui::is_no_action(action(id).as_ref()), "{id:?}");
        }
    }

    #[test]
    fn every_issue_card_command_is_live_for_an_issue_selection() {
        let contexts = contexts();
        let selected = &contexts[3].1;
        let all_facts = Ctx {
            integrations: IntegrationsCtx {
                linear_client_id: true,
                linked_issue: true,
                issue_selected: true,
            },
            ..selected.clone()
        };
        for id in IntegrationsCommand::ALL {
            assert!(availability(id, &all_facts).is_live(), "{id:?}");
            if let crate::command::Availability::Disabled(why) = availability(id, selected) {
                assert!(!reason(why).trim().is_empty(), "{id:?}");
            }
        }
        assert!(!availability(IntegrationsCommand::ConnectLinear, selected).is_live());
        assert!(!availability(IntegrationsCommand::DismissIssue, selected).is_live());
        assert!(availability(IntegrationsCommand::ShowLinear, selected).is_live());
    }
}
