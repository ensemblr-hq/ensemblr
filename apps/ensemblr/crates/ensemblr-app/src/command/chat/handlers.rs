//! The chat tab commands' handlers (phase 8, Builder C), on the Main
//! window's root through [`crate::command::handlers::on`], so each is
//! attached exactly when it is live. Each hands its command to the chat
//! tabs' view ([`ChatTabsView::run`]), which acts on the shown
//! Workspace's open tab.

use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt};
use gpui::{Action, Div, Entity};

use super::{
    AttachFile, ChatTabCommand, CloseTab, CollapseToolCalls, CycleThinking, FocusComposer,
    GoToLastTab, GoToTab, JumpToLatest, NewChatTab, NextTab, PreviousTab, QueueMessage,
    ReopenClosedTab, SendMessage, SendNow, StopTurn, ToggleModelPicker,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::ui::chat::view::ChatTabsView;

/// `root` with every chat tab command's handler that is live in `ctx`, each
/// acting on `view`. ⌘1–⌘8 share one action and one availability.
pub(crate) fn attach(root: Div, ctx: &Ctx, view: &Entity<ChatTabsView>) -> Div {
    let root = crate::command::activity::attach(root, ctx, view);
    let root = crate::command::failures::attach(root, ctx, view);
    let go_to = CommandId::ChatTab(ChatTabCommand::GoToTab(1));
    let root = on(root, go_to, ctx, {
        let view = view.clone();
        move |go: &GoToTab, window, cx| {
            view.update(cx, |view, cx| {
                view.run(ChatTabCommand::GoToTab(go.index), window, cx);
            });
        }
    });
    let root = forward::<NewChatTab>(root, ctx, view, ChatTabCommand::NewTab);
    let root = forward::<CloseTab>(root, ctx, view, ChatTabCommand::CloseTab);
    let root = forward::<ReopenClosedTab>(root, ctx, view, ChatTabCommand::ReopenClosedTab);
    let root = forward::<NextTab>(root, ctx, view, ChatTabCommand::NextTab);
    let root = forward::<PreviousTab>(root, ctx, view, ChatTabCommand::PreviousTab);
    let root = forward::<GoToLastTab>(root, ctx, view, ChatTabCommand::GoToLastTab);
    let root = forward::<SendMessage>(root, ctx, view, ChatTabCommand::Send);
    let root = forward::<SendNow>(root, ctx, view, ChatTabCommand::SendNow);
    let root = forward::<QueueMessage>(root, ctx, view, ChatTabCommand::Queue);
    let root = forward::<StopTurn>(root, ctx, view, ChatTabCommand::Stop);
    let root = forward::<ToggleModelPicker>(root, ctx, view, ChatTabCommand::ToggleModelPicker);
    let root = forward::<CycleThinking>(root, ctx, view, ChatTabCommand::CycleThinking);
    let root = forward::<CollapseToolCalls>(root, ctx, view, ChatTabCommand::CollapseToolCalls);
    let root = forward::<FocusComposer>(root, ctx, view, ChatTabCommand::FocusComposer);
    let root = forward::<JumpToLatest>(root, ctx, view, ChatTabCommand::JumpToLatest);
    let root = forward::<PreviousPrompt>(root, ctx, view, ChatTabCommand::PreviousPrompt);
    let root = forward::<NextPrompt>(root, ctx, view, ChatTabCommand::NextPrompt);
    forward::<AttachFile>(root, ctx, view, ChatTabCommand::AttachFile)
}

/// `root` with `A`'s handler when `command` is live in `ctx`: it hands the
/// command to `view`.
fn forward<A: Action>(
    root: Div,
    ctx: &Ctx,
    view: &Entity<ChatTabsView>,
    command: ChatTabCommand,
) -> Div {
    let view = view.clone();
    on(
        root,
        CommandId::ChatTab(command),
        ctx,
        move |_: &A, window, cx| {
            view.update(cx, |view, cx| view.run(command, window, cx));
        },
    )
}
