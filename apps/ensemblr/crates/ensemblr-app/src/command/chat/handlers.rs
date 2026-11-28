//! The chat tab commands' handlers (phase 8, Builder C), on the Main
//! window's root through [`crate::command::handlers::on`], so each is
//! attached exactly when it is live. Each hands its command to the chat
//! tabs' view ([`ChatTabsView::run`]), which acts on the shown
//! Workspace's open tab.

use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt};
use gpui::{Div, Entity};

use super::{
    AttachFile, ChatTabCommand, CloseTab, CollapseToolCalls, CycleThinking, FocusComposer,
    GoToLastTab, GoToTab, JumpToLatest, NewChatTab, NextTab, PreviousTab, QueueMessage,
    ReopenClosedTab, SendMessage, SendNow, StopTurn, ToggleModelPicker,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::ui::chat::view::ChatTabsView;

/// `root` with every chat tab command's handler that is live in `ctx`.
pub(crate) fn attach(root: Div, ctx: &Ctx, view: &Entity<ChatTabsView>) -> Div {
    let root = crate::command::activity::attach(root, ctx, view);
    let root = crate::command::failures::attach(root, ctx, view);
    let run = |id: ChatTabCommand| {
        let view = view.clone();
        move |window: &mut gpui::Window, cx: &mut gpui::App| {
            view.update(cx, |view, cx| view.run(id, window, cx));
        }
    };
    let id = CommandId::ChatTab;
    let root = on(root, id(ChatTabCommand::NewTab), ctx, {
        let run = run(ChatTabCommand::NewTab);
        move |_: &NewChatTab, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::CloseTab), ctx, {
        let run = run(ChatTabCommand::CloseTab);
        move |_: &CloseTab, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::ReopenClosedTab), ctx, {
        let run = run(ChatTabCommand::ReopenClosedTab);
        move |_: &ReopenClosedTab, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::NextTab), ctx, {
        let run = run(ChatTabCommand::NextTab);
        move |_: &NextTab, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::PreviousTab), ctx, {
        let run = run(ChatTabCommand::PreviousTab);
        move |_: &PreviousTab, window, cx| run(window, cx)
    });
    // ⌘1–⌘8 share one action and one availability.
    let root = on(root, id(ChatTabCommand::GoToTab(1)), ctx, {
        let view = view.clone();
        move |go: &GoToTab, window, cx| {
            view.update(cx, |view, cx| {
                view.run(ChatTabCommand::GoToTab(go.index), window, cx);
            });
        }
    });
    let root = on(root, id(ChatTabCommand::GoToLastTab), ctx, {
        let run = run(ChatTabCommand::GoToLastTab);
        move |_: &GoToLastTab, window, cx| run(window, cx)
    });
    let root = sending(root, ctx, &run);
    let root = on(root, id(ChatTabCommand::CollapseToolCalls), ctx, {
        let run = run(ChatTabCommand::CollapseToolCalls);
        move |_: &CollapseToolCalls, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::FocusComposer), ctx, {
        let run = run(ChatTabCommand::FocusComposer);
        move |_: &FocusComposer, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::JumpToLatest), ctx, {
        let run = run(ChatTabCommand::JumpToLatest);
        move |_: &JumpToLatest, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::PreviousPrompt), ctx, {
        let run = run(ChatTabCommand::PreviousPrompt);
        move |_: &PreviousPrompt, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::NextPrompt), ctx, {
        let run = run(ChatTabCommand::NextPrompt);
        move |_: &NextPrompt, window, cx| run(window, cx)
    });
    on(root, id(ChatTabCommand::AttachFile), ctx, {
        let run = run(ChatTabCommand::AttachFile);
        move |_: &AttachFile, window, cx| run(window, cx)
    })
}

/// Send, Send now, Queue, Stop and the model picker's two.
fn sending<R, F>(root: Div, ctx: &Ctx, run: &R) -> Div
where
    R: Fn(ChatTabCommand) -> F,
    F: Fn(&mut gpui::Window, &mut gpui::App) + 'static,
{
    let id = CommandId::ChatTab;
    let root = on(root, id(ChatTabCommand::Send), ctx, {
        let run = run(ChatTabCommand::Send);
        move |_: &SendMessage, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::SendNow), ctx, {
        let run = run(ChatTabCommand::SendNow);
        move |_: &SendNow, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::Queue), ctx, {
        let run = run(ChatTabCommand::Queue);
        move |_: &QueueMessage, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::Stop), ctx, {
        let run = run(ChatTabCommand::Stop);
        move |_: &StopTurn, window, cx| run(window, cx)
    });
    let root = on(root, id(ChatTabCommand::ToggleModelPicker), ctx, {
        let run = run(ChatTabCommand::ToggleModelPicker);
        move |_: &ToggleModelPicker, window, cx| run(window, cx)
    });
    on(root, id(ChatTabCommand::CycleThinking), ctx, {
        let run = run(ChatTabCommand::CycleThinking);
        move |_: &CycleThinking, window, cx| run(window, cx)
    })
}
