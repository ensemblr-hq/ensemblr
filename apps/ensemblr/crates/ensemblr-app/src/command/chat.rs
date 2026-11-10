//! The chat tabs' commands (phase 8): phase 7's table gets them through
//! one [`CommandId::ChatTab`], so this file is their table, availability
//! and actions, and [`super::all`] lays them out with the rest.
//!
//! Every handler sits on the Main window's root (`handlers::attach`,
//! Builder C), so a command is live exactly when [`availability`] says,
//! wherever the keyboard is; a context chord (`Composer`, `Timeline`) only
//! narrows where its key works. The send key itself isn't a binding: the
//! composer takes ↵ or ⌘↵ as config.json says (Concierge's capture), and
//! the popups and the question card read their own keys.

pub(crate) mod handlers;

use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt};
use gpui::{Action, actions};

use super::{
    Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, WINDOW_CONTEXT,
};
use crate::model::View;
use crate::model::chat::failure::Recovery;

/// The composer's key context.
pub(crate) const COMPOSER_CONTEXT: &str = "Composer";

/// The timeline's key context.
pub(crate) const TIMELINE_CONTEXT: &str = "Timeline";

/// The chat tab strip's key context: no keys of its own yet, it names
/// where the keyboard is.
pub(crate) const CHAT_TABS_CONTEXT: &str = "ChatTabs";

actions!(
    ensemblr,
    [
        /// Opens a new chat tab: a draft until its first message.
        NewChatTab,
        /// Closes the open chat tab; its Session closes and its queue goes.
        CloseTab,
        /// Reopens the chat tab closed last, from the Closed tabs list.
        ReopenClosedTab,
        /// Opens the next chat tab, round to the first.
        NextTab,
        /// Opens the previous chat tab, round to the last.
        PreviousTab,
        /// Opens the last chat tab (⌘9).
        GoToLastTab,
        /// Sends the draft: config.json's follow-up behaviour while a turn
        /// runs.
        SendMessage,
        /// Sends the draft into the turn that runs, whatever the behaviour.
        SendNow,
        /// Puts the draft in the queue, whatever the behaviour.
        QueueMessage,
        /// Stops the open tab's turn. Escape never does (DL §4.3).
        StopTurn,
        /// Expands every tool call of the open tab, or collapses them.
        CollapseToolCalls,
        /// Puts the keyboard in the composer.
        FocusComposer,
        /// Scrolls the timeline to its newest entry and follows it again.
        JumpToLatest,
        /// Picks files to attach.
        AttachFile,
        /// Opens or closes the model picker.
        ToggleModelPicker,
        /// Moves the thinking level to the next one.
        CycleThinking,
    ]
);

/// Opens the chat tab at a place in the strip, from 1 (⌘1–⌘8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct GoToTab {
    /// Its place, from 1.
    pub(crate) index: u8,
}

/// What a failure row asks the composer to do (Builder B's rows dispatch
/// it; Builder C handles it on the chat tabs' view): not in the table, as
/// it has no label of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct Recover {
    /// What to do: [`Recovery::Continue`], [`Recovery::Retry`] or
    /// [`Recovery::EditPrompt`].
    pub(crate) recovery: Recovery,
    /// The turn that failed, whose prompt Retry and Edit prompt take.
    pub(crate) turn: u32,
    /// A prompt that wasn't sent, by its echo's id
    /// (`model::chat::echo`): Retry sends it again, Edit prompt takes it
    /// back; `turn` means nothing then.
    pub(crate) echo: Option<u64>,
}

/// Every chat tab command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ChatTabCommand {
    NewTab,
    CloseTab,
    ReopenClosedTab,
    NextTab,
    PreviousTab,
    /// ⌘1–⌘8.
    GoToTab(u8),
    GoToLastTab,
    Send,
    SendNow,
    Queue,
    Stop,
    CollapseToolCalls,
    FocusComposer,
    JumpToLatest,
    /// The shared rail's: the prompt before the one at the timeline's top.
    PreviousPrompt,
    /// The shared rail's: the prompt after it.
    NextPrompt,
    AttachFile,
    ToggleModelPicker,
    CycleThinking,
}

/// A chat tab command's entry.
const fn command(id: ChatTabCommand, places: &'static [(MenuPlace, u8)], keys: Keys) -> Command {
    Command {
        id: CommandId::ChatTab(id),
        places,
        keys,
        scope: Scope::Window,
    }
}

/// The ⌘1–⌘8 entries: bindings on the Main window's root, as phase 15's
/// table asks of a command with no menu place.
const fn go_to(index: u8, chord: &'static str) -> Command {
    command(
        ChatTabCommand::GoToTab(index),
        &[],
        Keys::Context(WINDOW_CONTEXT, chord),
    )
}

/// The chat tabs' table, in menu order within each place (phase 8 Q4–Q6:
/// Queue is ⌥↵, Close Tab takes ⌘W from Close Window, Stop is ⌘.).
pub(crate) const COMMANDS: &[Command] = &[
    // File.
    command(
        ChatTabCommand::NewTab,
        &[(MenuPlace::File, 0)],
        Keys::Global("secondary-t"),
    ),
    command(
        ChatTabCommand::AttachFile,
        &[(MenuPlace::File, 0)],
        Keys::None,
    ),
    command(
        ChatTabCommand::CloseTab,
        &[(MenuPlace::File, 8)],
        Keys::Global("secondary-w"),
    ),
    command(
        ChatTabCommand::ReopenClosedTab,
        &[(MenuPlace::File, 8)],
        Keys::Global("secondary-shift-t"),
    ),
    // Edit.
    command(ChatTabCommand::Send, &[(MenuPlace::Edit, 0)], Keys::None),
    command(
        ChatTabCommand::Stop,
        &[(MenuPlace::Edit, 0)],
        Keys::Global("secondary-."),
    ),
    // View.
    command(
        ChatTabCommand::FocusComposer,
        &[(MenuPlace::View, 10)],
        Keys::Global("secondary-l"),
    ),
    command(
        ChatTabCommand::CollapseToolCalls,
        &[(MenuPlace::View, 10)],
        // Ctrl+O is ⌘O's on Linux (Open in), so there it is Alt+O.
        Keys::Platform {
            mac: "ctrl-o",
            linux: "alt-o",
        },
    ),
    // Concierge's chords for the same jump; on Linux a focused terminal
    // keeps Ctrl+Shift+arrows for itself.
    command(
        ChatTabCommand::PreviousPrompt,
        &[(MenuPlace::View, 10)],
        Keys::Platform {
            mac: "ctrl-cmd-up",
            linux: "ctrl-shift-up",
        },
    ),
    command(
        ChatTabCommand::NextPrompt,
        &[(MenuPlace::View, 10)],
        Keys::Platform {
            mac: "ctrl-cmd-down",
            linux: "ctrl-shift-down",
        },
    ),
    // Window.
    command(
        ChatTabCommand::NextTab,
        &[(MenuPlace::Window, 1)],
        Keys::Global("secondary-}"),
    ),
    command(
        ChatTabCommand::PreviousTab,
        &[(MenuPlace::Window, 1)],
        Keys::Global("secondary-{"),
    ),
    // Keys only.
    command(
        ChatTabCommand::SendNow,
        &[],
        Keys::Context(COMPOSER_CONTEXT, "secondary-shift-enter"),
    ),
    command(
        ChatTabCommand::Queue,
        &[],
        Keys::Context(COMPOSER_CONTEXT, "alt-enter"),
    ),
    command(
        ChatTabCommand::ToggleModelPicker,
        &[],
        Keys::Context(COMPOSER_CONTEXT, "alt-p"),
    ),
    command(
        ChatTabCommand::CycleThinking,
        &[],
        Keys::Context(COMPOSER_CONTEXT, "alt-t"),
    ),
    command(
        ChatTabCommand::JumpToLatest,
        &[],
        Keys::Context(TIMELINE_CONTEXT, "end"),
    ),
    go_to(1, "secondary-1"),
    go_to(2, "secondary-2"),
    go_to(3, "secondary-3"),
    go_to(4, "secondary-4"),
    go_to(5, "secondary-5"),
    go_to(6, "secondary-6"),
    go_to(7, "secondary-7"),
    go_to(8, "secondary-8"),
    command(
        ChatTabCommand::GoToLastTab,
        &[],
        Keys::Context(WINDOW_CONTEXT, "secondary-9"),
    ),
];

/// Whether `id` can run in `ctx`: in the Main window, on a selected
/// Workspace's chat tabs, connected; Stop only while the open tab's turn
/// runs; the composer's commands never on a sub-agent's tab, which has
/// none.
pub(crate) fn availability(id: ChatTabCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let shown = if !ctx.window_open {
        Disabled(DisabledReason::NoWindow)
    } else if ctx.view != View::Workspace || ctx.selected.is_none() {
        Disabled(DisabledReason::NoChatTabs)
    } else if !ctx.connected {
        Disabled(DisabledReason::Disconnected)
    } else {
        Live
    };
    match id {
        _ if shown.is_live() && ctx.chat.sub_agent && on_composer(id) => {
            Disabled(DisabledReason::SubAgent)
        }
        ChatTabCommand::Stop if shown.is_live() && !ctx.chat.running => {
            Disabled(DisabledReason::NoTurn)
        }
        ChatTabCommand::ReopenClosedTab if shown.is_live() && !ctx.chat.closed => {
            Disabled(DisabledReason::NoClosedTab)
        }
        _ => shown,
    }
}

/// Whether `id` acts through the open tab's composer: sending, stopping,
/// focusing it, its model and its attachments.
const fn on_composer(id: ChatTabCommand) -> bool {
    matches!(
        id,
        ChatTabCommand::Send
            | ChatTabCommand::SendNow
            | ChatTabCommand::Queue
            | ChatTabCommand::Stop
            | ChatTabCommand::FocusComposer
            | ChatTabCommand::ToggleModelPicker
            | ChatTabCommand::CycleThinking
            | ChatTabCommand::AttachFile
    )
}

/// The action `id` dispatches.
pub(crate) fn action(id: ChatTabCommand) -> Box<dyn Action> {
    match id {
        ChatTabCommand::NewTab => Box::new(NewChatTab),
        ChatTabCommand::CloseTab => Box::new(CloseTab),
        ChatTabCommand::ReopenClosedTab => Box::new(ReopenClosedTab),
        ChatTabCommand::NextTab => Box::new(NextTab),
        ChatTabCommand::PreviousTab => Box::new(PreviousTab),
        ChatTabCommand::GoToTab(index) => Box::new(GoToTab { index }),
        ChatTabCommand::GoToLastTab => Box::new(GoToLastTab),
        ChatTabCommand::Send => Box::new(SendMessage),
        ChatTabCommand::SendNow => Box::new(SendNow),
        ChatTabCommand::Queue => Box::new(QueueMessage),
        ChatTabCommand::Stop => Box::new(StopTurn),
        _ => view_action(id),
    }
}

/// The action of a command on what the open tab shows: its timeline and
/// its composer. [`action`] answers the rest; a test holds that every
/// command has a real one.
fn view_action(id: ChatTabCommand) -> Box<dyn Action> {
    match id {
        ChatTabCommand::CollapseToolCalls => Box::new(CollapseToolCalls),
        ChatTabCommand::FocusComposer => Box::new(FocusComposer),
        ChatTabCommand::JumpToLatest => Box::new(JumpToLatest),
        ChatTabCommand::PreviousPrompt => Box::new(PreviousPrompt),
        ChatTabCommand::NextPrompt => Box::new(NextPrompt),
        ChatTabCommand::AttachFile => Box::new(AttachFile),
        ChatTabCommand::ToggleModelPicker => Box::new(ToggleModelPicker),
        ChatTabCommand::CycleThinking => Box::new(CycleThinking),
        _ => Box::new(gpui::NoAction),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ensemblr_core::SessionId;

    use super::{COMMANDS, ChatTabCommand, action, availability};
    use crate::command::tests::contexts;
    use crate::command::{CommandId, Keys};
    use crate::model::chat::{ChatCtx, TabKey};
    use crate::strings::commands::{label, reason};

    #[test]
    fn every_chat_tab_command_has_its_words_its_action_and_a_way_in() {
        let mut ids = BTreeSet::new();
        for command in COMMANDS {
            let CommandId::ChatTab(id) = command.id else {
                panic!("{:?} isn't a chat tab command", command.id);
            };
            assert!(ids.insert(id), "{id:?} is in the table twice");
            assert!(!label(command.id).trim().is_empty(), "{id:?} has no label");
            assert!(!gpui::is_no_action(action(id).as_ref()), "{id:?}");
            assert!(
                !command.places.is_empty() || command.keys != Keys::None,
                "{id:?} can't be reached"
            );
        }
        assert_eq!(ids.len(), 26);
    }

    #[test]
    fn chat_tab_commands_are_live_on_a_selected_workspace_stop_while_a_turn_runs_and_reopen_after_a_close()
     {
        let contexts = contexts();
        let selected = &contexts[3].1;
        let running = crate::command::Ctx {
            chat: ChatCtx {
                active: Some(TabKey::Session(SessionId::from_uuid(
                    uuid::Uuid::from_u128(9),
                ))),
                running: true,
                closed: true,
                sub_agent: false,
            },
            ..selected.clone()
        };
        for command in COMMANDS {
            let CommandId::ChatTab(id) = command.id else {
                continue;
            };
            for (name, ctx) in &contexts {
                if let crate::command::Availability::Disabled(why) = availability(id, ctx) {
                    assert!(!reason(why).trim().is_empty(), "{id:?} in {name}");
                }
            }
            assert!(availability(id, &running).is_live(), "{id:?}");
            assert_eq!(
                availability(id, selected).is_live(),
                !matches!(id, ChatTabCommand::Stop | ChatTabCommand::ReopenClosedTab),
                "{id:?}"
            );
        }
    }

    #[test]
    fn a_sub_agents_tab_runs_no_composer_command_and_every_tab_command() {
        use crate::command::{Availability, DisabledReason};

        let contexts = contexts();
        let selected = &contexts[3].1;
        let sub_agent = crate::command::Ctx {
            chat: ChatCtx {
                active: Some(TabKey::Session(SessionId::from_uuid(
                    uuid::Uuid::from_u128(9),
                ))),
                running: true,
                closed: true,
                sub_agent: true,
            },
            ..selected.clone()
        };
        for command in COMMANDS {
            let CommandId::ChatTab(id) = command.id else {
                continue;
            };
            let composer = matches!(
                id,
                ChatTabCommand::Send
                    | ChatTabCommand::SendNow
                    | ChatTabCommand::Queue
                    | ChatTabCommand::Stop
                    | ChatTabCommand::FocusComposer
                    | ChatTabCommand::ToggleModelPicker
                    | ChatTabCommand::CycleThinking
                    | ChatTabCommand::AttachFile
            );
            let expected = if composer {
                Availability::Disabled(DisabledReason::SubAgent)
            } else {
                Availability::Live
            };
            assert_eq!(availability(id, &sub_agent), expected, "{id:?}");
        }
        assert_ne!(reason(DisabledReason::SubAgent).trim(), "");
    }
}
