//! Phase 14's handlers, on the Main window's root through
//! [`crate::command::handlers::on`], so each is attached exactly when it is
//! live. Each goes to `ui::integrations::run` with the app.

use gpui::{Action, Div, Entity};

use super::{
    CreateWorkspaceFromIssue, DismissIssue, FindIssues, IntegrationsCommand, NewWorkspaceFromIssue,
    OpenIssue, OpenLinkedIssue, RefreshIssues, ShowLinear, ShowRepoSecrets,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::ui::integrations;

/// `root` with every phase 14 handler that is live in `ctx`.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    use IntegrationsCommand as C;
    let root = bind::<ShowLinear>(root, ctx, app, C::ShowLinear);
    let root = bind::<FindIssues>(root, ctx, app, C::FindIssues);
    let root = bind::<ShowRepoSecrets>(root, ctx, app, C::ShowRepoSecrets);
    let root = bind::<RefreshIssues>(root, ctx, app, C::RefreshIssues);
    let root = bind::<OpenLinkedIssue>(root, ctx, app, C::OpenLinkedIssue);
    let root = bind::<NewWorkspaceFromIssue>(root, ctx, app, C::NewWorkspaceFromIssue);
    let root = bind::<OpenIssue>(root, ctx, app, C::OpenIssue);
    let root = bind::<CreateWorkspaceFromIssue>(root, ctx, app, C::CreateWorkspaceFromIssue);
    bind::<DismissIssue>(root, ctx, app, C::DismissIssue)
}

/// `root` with `A`'s handler for `command` when it is live in `ctx`: it runs
/// `command` with `app`.
fn bind<A: Action>(
    root: Div,
    ctx: &Ctx,
    app: &Entity<AppState>,
    command: IntegrationsCommand,
) -> Div {
    let app = app.clone();
    on(
        root,
        CommandId::Integrations(command),
        ctx,
        move |_: &A, window, cx| integrations::run(command, &app, window, cx),
    )
}
