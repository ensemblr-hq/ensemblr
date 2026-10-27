//! Phase 11's handlers, on the Main window's root through
//! [`crate::command::handlers::on`], so each is attached exactly when it is
//! live. Builder A's commands go to `ui::agent::modes::run`, Builder C's to
//! `ui::agent::files::run`, each with the app and the chat tabs' view.

use gpui::{App, Div, Entity, Window};

use super::{
    AgentCommand, ApprovePlan, AttachFolder, HandOffPlan, LinkDirectory, OpenPlan, RefinePlan,
    RestoreCheckpoint, ShowComputeQueue, ToggleAfkMode, TogglePlanMode,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::ui::agent::{files, modes};
use crate::ui::chat::view::ChatTabsView;

/// `root` with every phase 11 handler that is live in `ctx`.
pub(crate) fn attach(
    root: Div,
    ctx: &Ctx,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
) -> Div {
    let run = |id: AgentCommand| {
        let (app, chat) = (app.clone(), chat.clone());
        move |window: &mut Window, cx: &mut App| match id {
            AgentCommand::RestoreCheckpoint
            | AgentCommand::AttachFolder
            | AgentCommand::LinkDirectory => files::run(id, &app, &chat, window, cx),
            AgentCommand::TogglePlanMode
            | AgentCommand::ToggleAfkMode
            | AgentCommand::ApprovePlan
            | AgentCommand::RefinePlan
            | AgentCommand::HandOffPlan
            | AgentCommand::OpenPlan
            | AgentCommand::ShowComputeQueue => modes::run(id, &app, &chat, window, cx),
        }
    };
    let id = CommandId::Agent;
    let root = on(root, id(AgentCommand::TogglePlanMode), ctx, {
        let run = run(AgentCommand::TogglePlanMode);
        move |_: &TogglePlanMode, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::ToggleAfkMode), ctx, {
        let run = run(AgentCommand::ToggleAfkMode);
        move |_: &ToggleAfkMode, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::ApprovePlan), ctx, {
        let run = run(AgentCommand::ApprovePlan);
        move |_: &ApprovePlan, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::RefinePlan), ctx, {
        let run = run(AgentCommand::RefinePlan);
        move |_: &RefinePlan, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::HandOffPlan), ctx, {
        let run = run(AgentCommand::HandOffPlan);
        move |_: &HandOffPlan, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::OpenPlan), ctx, {
        let run = run(AgentCommand::OpenPlan);
        move |_: &OpenPlan, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::RestoreCheckpoint), ctx, {
        let run = run(AgentCommand::RestoreCheckpoint);
        move |_: &RestoreCheckpoint, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::AttachFolder), ctx, {
        let run = run(AgentCommand::AttachFolder);
        move |_: &AttachFolder, window, cx| run(window, cx)
    });
    let root = on(root, id(AgentCommand::LinkDirectory), ctx, {
        let run = run(AgentCommand::LinkDirectory);
        move |_: &LinkDirectory, window, cx| run(window, cx)
    });
    on(root, id(AgentCommand::ShowComputeQueue), ctx, {
        let run = run(AgentCommand::ShowComputeQueue);
        move |_: &ShowComputeQueue, window, cx| run(window, cx)
    })
}
