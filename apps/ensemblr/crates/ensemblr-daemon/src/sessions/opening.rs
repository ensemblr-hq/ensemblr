//! The first turn of a Session an issue pickup started (ADR 0275), where a
//! prompt that is a slash command goes ahead of everything else.

#[cfg(test)]
mod tests;

use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, block};
use ensemblr_policy::brief::compose_turn;

use crate::shared::Shared;

/// The first message of a Session.
pub(super) struct Opening {
    /// What it was sent.
    message: Message,
}

/// What `message` opens `session` with, when turn `turn` is the first of a
/// Session an issue pickup started; `None` for every other turn and Session.
pub(super) fn of(
    shared: &Shared,
    session: SessionId,
    turn: u32,
    message: &Message,
) -> Option<Opening> {
    let picked_up = turn == 1
        && shared
            .state
            .records()
            .session(session)
            .is_some_and(|(_, record)| record.lineage.automation.is_some_and(|by| by.pickup));
    picked_up.then(|| Opening {
        message: message.clone(),
    })
}

/// What the Harness is sent for a turn: `prompt` after `preamble` as every
/// turn is, unless the turn is an `opening`.
pub(super) fn turn_text(opening: Option<&Opening>, preamble: Option<&str>, prompt: &str) -> String {
    match opening {
        Some(opening) => first_turn(&opening.message, preamble),
        None => compose_turn(preamble, prompt),
    }
}

/// The text of a first turn: `preamble`, then `message`. A message that is a
/// slash command goes first instead, followed by the preamble and the tray's
/// attachments.
///
/// A Harness reads a command only at the start of its text, and takes what
/// follows as the command's arguments, so the rest still reaches the agent
/// on Claude Code and Codex, and through Pi's skills. A Pi prompt template
/// passes on only the arguments it names, and a Pi extension command keeps
/// the whole message to itself.
fn first_turn(message: &Message, preamble: Option<&str>) -> String {
    let typed = Message {
        tray: Vec::new(),
        ..message.clone()
    }
    .compose();
    let command = typed.trim_start();
    if !command.starts_with('/') {
        return compose_turn(preamble, &message.compose());
    }
    let attached: Vec<String> = message.tray.iter().map(block).collect();
    paragraphs([command, &compose_turn(preamble, &attached.join("\n"))])
}

/// The `parts` that say something, a blank line apart.
fn paragraphs(parts: [&str; 2]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}
