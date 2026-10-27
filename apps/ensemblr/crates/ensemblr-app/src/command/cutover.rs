//! Phase 17's command-table entry and Release-only availability.

use ensemblr_core::product::{Channel, Product};
use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};

pub(crate) mod handlers;

actions!(
    ensemblr,
    [
        /// Opens the legacy Release cutover review.
        ReviewCutover
    ]
);

/// Every phase 17 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum CutoverCommand {
    /// Scan and review the one-time Release cutover.
    Review,
}

impl CutoverCommand {
    /// Every command in table order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 1] = [Self::Review];
}

/// Phase 17's table. The command is present once from Step 0 onward.
pub(crate) const COMMANDS: &[Command] = &[Command {
    id: CommandId::Cutover(CutoverCommand::Review),
    places: &[(MenuPlace::App, 2)],
    keys: Keys::None,
    scope: Scope::Window,
}];

/// Only a connected Release build offers cutover.
pub(crate) fn availability(_: CutoverCommand, ctx: &Ctx) -> Availability {
    availability_for(command_product(), ctx)
}

/// Tests exercise every command's live path in an ordinary Dev build.
fn command_product() -> Product {
    #[cfg(test)]
    {
        Product {
            channel: Channel::Release,
            update_policy: ensemblr_core::product::UpdatePolicy::Developer,
        }
    }
    #[cfg(not(test))]
    {
        Product::built()
    }
}

fn availability_for(product: Product, ctx: &Ctx) -> Availability {
    if product.channel != Channel::Release {
        Availability::Disabled(DisabledReason::WrongChannel)
    } else if !ctx.window_open {
        Availability::Disabled(DisabledReason::NoWindow)
    } else if !ctx.connected {
        Availability::Disabled(DisabledReason::Disconnected)
    } else {
        Availability::Live
    }
}

/// The action later Steps attach only when cutover is live.
pub(crate) fn action(_: CutoverCommand) -> Box<dyn Action> {
    Box::new(ReviewCutover)
}

/// Its menu and palette label.
pub(crate) const fn label(_: CutoverCommand) -> &'static str {
    "Move from Ensemblr 0.2…"
}

#[cfg(test)]
mod tests {
    use ensemblr_core::product::{Channel, PackageManager, Product, UpdatePolicy};

    use super::{COMMANDS, CutoverCommand, action, availability_for};
    use crate::command::tests::contexts;
    use crate::command::{Availability, CommandId, DisabledReason};

    #[test]
    fn the_command_is_registered_once_and_only_live_for_connected_release() {
        assert_eq!(COMMANDS.len(), 1);
        assert_eq!(COMMANDS[0].id, CommandId::Cutover(CutoverCommand::Review));
        assert!(!gpui::is_no_action(action(CutoverCommand::Review).as_ref()));
        let release = Product {
            channel: Channel::Release,
            update_policy: UpdatePolicy::ManagedExternally(PackageManager::Nix),
        };
        let contexts = contexts();
        let connected = &contexts
            .iter()
            .find(|(name, _)| *name == "workspace selected")
            .unwrap()
            .1;
        assert_eq!(availability_for(release, connected), Availability::Live);
        let disconnected = &contexts
            .iter()
            .find(|(name, _)| *name == "disconnected")
            .unwrap()
            .1;
        assert_eq!(
            availability_for(release, disconnected),
            Availability::Disabled(DisabledReason::Disconnected)
        );
        let no_window = &contexts
            .iter()
            .find(|(name, _)| *name == "no window")
            .unwrap()
            .1;
        assert_eq!(
            availability_for(release, no_window),
            Availability::Disabled(DisabledReason::NoWindow)
        );
        assert_eq!(
            availability_for(Product::development(), connected),
            Availability::Disabled(DisabledReason::WrongChannel)
        );
        assert_eq!(
            availability_for(
                Product {
                    channel: Channel::Canary,
                    update_policy: UpdatePolicy::Developer,
                },
                connected,
            ),
            Availability::Disabled(DisabledReason::WrongChannel)
        );
    }
}
