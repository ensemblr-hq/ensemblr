//! Phase 14's handlers, on the Main window's root through
//! [`crate::command::handlers::on`], so each is attached exactly when it is
//! live. Each goes to `ui::integrations::run` with the app.

use gpui::{App, Div, Entity, Window};

use super::{
    AddInfisicalAccount, ConnectLinear, CreateWorkspaceFromIssue, DismissIssue, FindIssues,
    IntegrationsCommand, NewWorkspaceFromIssue, OpenIssue, OpenLinkedIssue, RefreshIssues,
    ShowLinear, ShowRepoSecrets,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::ui::integrations;

/// `root` with every phase 14 handler that is live in `ctx`.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let run = |id: IntegrationsCommand| {
        let app = app.clone();
        move |window: &mut Window, cx: &mut App| integrations::run(id, &app, window, cx)
    };
    let id = CommandId::Integrations;
    let root = on(root, id(IntegrationsCommand::ShowLinear), ctx, {
        let run = run(IntegrationsCommand::ShowLinear);
        move |_: &ShowLinear, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::FindIssues), ctx, {
        let run = run(IntegrationsCommand::FindIssues);
        move |_: &FindIssues, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::ConnectLinear), ctx, {
        let run = run(IntegrationsCommand::ConnectLinear);
        move |_: &ConnectLinear, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::AddInfisicalAccount), ctx, {
        let run = run(IntegrationsCommand::AddInfisicalAccount);
        move |_: &AddInfisicalAccount, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::ShowRepoSecrets), ctx, {
        let run = run(IntegrationsCommand::ShowRepoSecrets);
        move |_: &ShowRepoSecrets, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::RefreshIssues), ctx, {
        let run = run(IntegrationsCommand::RefreshIssues);
        move |_: &RefreshIssues, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::OpenLinkedIssue), ctx, {
        let run = run(IntegrationsCommand::OpenLinkedIssue);
        move |_: &OpenLinkedIssue, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::NewWorkspaceFromIssue), ctx, {
        let run = run(IntegrationsCommand::NewWorkspaceFromIssue);
        move |_: &NewWorkspaceFromIssue, window, cx| run(window, cx)
    });
    let root = on(root, id(IntegrationsCommand::OpenIssue), ctx, {
        let run = run(IntegrationsCommand::OpenIssue);
        move |_: &OpenIssue, window, cx| run(window, cx)
    });
    let root = on(
        root,
        id(IntegrationsCommand::CreateWorkspaceFromIssue),
        ctx,
        {
            let run = run(IntegrationsCommand::CreateWorkspaceFromIssue);
            move |_: &CreateWorkspaceFromIssue, window, cx| run(window, cx)
        },
    );
    on(root, id(IntegrationsCommand::DismissIssue), ctx, {
        let run = run(IntegrationsCommand::DismissIssue);
        move |_: &DismissIssue, window, cx| run(window, cx)
    })
}
