//! Phase 16's handlers, on the Main window's root through
//! [`crate::command::handlers::on`], so each is attached exactly when it is
//! live. Each goes to `ui::sync::run` with the app. The root also keeps
//! the sync feed's follower, which lives as long as the window.

use gpui::{App, Div, Entity, ParentElement as _, Styled as _, Window, canvas};

use super::{
    InviteCollaborator, KeepWorkspaceThere, MapOrCloneProject, MoveWorkspaceHere,
    ShowOrphanedChanges, SignInToSync, SignOutOfSync, StopAndMoveWorkspaceHere, SyncCommand,
    SyncNow,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::ui::sync;

/// `root` with every phase 16 handler that is live in `ctx`.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let follow = {
        let app = app.clone();
        canvas(
            move |_, window, cx| {
                let _follow = window.use_keyed_state("sync-follow", cx, |_, cx| {
                    crate::state::sync::SyncFollow::new(&app, cx)
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    };
    let root = root.child(follow);
    let run = |id: SyncCommand| {
        let app = app.clone();
        move |window: &mut Window, cx: &mut App| sync::run(id, &app, window, cx)
    };
    let id = CommandId::Sync;
    let root = on(root, id(SyncCommand::MoveHere), ctx, {
        let run = run(SyncCommand::MoveHere);
        move |_: &MoveWorkspaceHere, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::StopAndMoveHere), ctx, {
        let run = run(SyncCommand::StopAndMoveHere);
        move |_: &StopAndMoveWorkspaceHere, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::KeepItThere), ctx, {
        let run = run(SyncCommand::KeepItThere);
        move |_: &KeepWorkspaceThere, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::InviteCollaborator), ctx, {
        let run = run(SyncCommand::InviteCollaborator);
        move |_: &InviteCollaborator, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::ShowOrphaned), ctx, {
        let run = run(SyncCommand::ShowOrphaned);
        move |_: &ShowOrphanedChanges, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::MapOrCloneProject), ctx, {
        let run = run(SyncCommand::MapOrCloneProject);
        move |_: &MapOrCloneProject, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::SignIn), ctx, {
        let run = run(SyncCommand::SignIn);
        move |_: &SignInToSync, window, cx| run(window, cx)
    });
    let root = on(root, id(SyncCommand::SignOut), ctx, {
        let run = run(SyncCommand::SignOut);
        move |_: &SignOutOfSync, window, cx| run(window, cx)
    });
    on(root, id(SyncCommand::SyncNow), ctx, {
        let run = run(SyncCommand::SyncNow);
        move |_: &SyncNow, window, cx| run(window, cx)
    })
}
