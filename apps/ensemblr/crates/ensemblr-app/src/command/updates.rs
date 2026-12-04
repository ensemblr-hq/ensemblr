//! Phase 25's local update commands: Restart to Update and Check for Updates.

use gpui::{App, Div, Entity, actions};

use super::{
    Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, handlers::on,
};
use crate::state::app::AppState;

actions!(ensemblr, [RestartToUpdate, CheckForUpdates]);

/// The menu and palette entries for the current Machine's updates: Check
/// for Updates under About, as Mac apps place it, and Restart to Update
/// with the app's other actions.
pub(crate) const COMMANDS: &[Command] = &[
    Command {
        id: CommandId::CheckForUpdates,
        places: &[(MenuPlace::App, 0)],
        keys: Keys::None,
        scope: Scope::Window,
    },
    Command {
        id: CommandId::RestartToUpdate,
        places: &[(MenuPlace::App, 2)],
        keys: Keys::None,
        scope: Scope::Window,
    },
];

/// The command is live when this window can ask its local daemon to install.
pub(crate) fn availability(ctx: &Ctx) -> Availability {
    if ctx.window_open && ctx.update_ready {
        Availability::Live
    } else if ctx.update_busy {
        Availability::Disabled(DisabledReason::UpdateBusy)
    } else {
        Availability::Disabled(DisabledReason::UpdateUnavailable)
    }
}

/// Check for Updates is live when this window can ask its local daemon for
/// a check; with automatic updates off it says to turn them on.
pub(crate) fn check_availability(ctx: &Ctx) -> Availability {
    if ctx.window_open && ctx.update_check {
        Availability::Live
    } else if ctx.updates_off {
        Availability::Disabled(DisabledReason::UpdateCheckOff)
    } else {
        Availability::Disabled(DisabledReason::UpdateCheckUnavailable)
    }
}

/// Attaches the local restart and check handlers Settings and the update
/// toast also use.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let restart = app.clone();
    let root = on(
        root,
        CommandId::RestartToUpdate,
        ctx,
        move |_: &RestartToUpdate, window, cx| {
            if let Some((controls, version)) = ready(&restart, cx) {
                controls.update(cx, |controls, cx| {
                    controls.restart(version, window.window_handle(), cx);
                });
            }
        },
    );
    let check = app.clone();
    on(
        root,
        CommandId::CheckForUpdates,
        ctx,
        move |_: &CheckForUpdates, _, cx| {
            if let Some(controls) = check.read(cx).updates().cloned() {
                controls.update(cx, crate::state::updates::LocalUpdates::check);
            }
        },
    )
}

/// Returns the local update controller and its latest actionable version.
fn ready(
    app: &Entity<AppState>,
    cx: &App,
) -> Option<(Entity<crate::state::updates::LocalUpdates>, String)> {
    let controls = app.read(cx).updates()?;
    Some((
        controls.clone(),
        controls.read(cx).available_restart()?.to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::tests::contexts;
    use super::{Availability, Ctx, DisabledReason, check_availability};

    #[test]
    fn check_for_updates_is_live_only_with_a_window_and_says_when_updates_are_off() {
        let (_, base) = &contexts()[3];
        let ready = Ctx {
            update_check: true,
            ..base.clone()
        };
        assert_eq!(check_availability(&ready), Availability::Live);
        let no_window = Ctx {
            window_open: false,
            ..ready
        };
        assert_eq!(
            check_availability(&no_window),
            Availability::Disabled(DisabledReason::UpdateCheckUnavailable)
        );
        let off = Ctx {
            updates_off: true,
            ..base.clone()
        };
        assert_eq!(
            check_availability(&off),
            Availability::Disabled(DisabledReason::UpdateCheckOff)
        );
    }
}
