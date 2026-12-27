//! A Session's turn text: the repository's `prompts.general` goes before its
//! message, and a message that is a slash command goes ahead of everything
//! else.

#[cfg(test)]
mod tests;

use ensemblr_core::attachment::Attachment;
use ensemblr_core::layers::prompts::resolved;
use ensemblr_core::message::{Message, block};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_policy::brief::compose_turn;

use crate::settings::workspace_layers;
use crate::shared::Shared;

/// A Session's first message and the repository's `prompts.general`.
pub(super) struct Opening {
    /// What it was sent.
    message: Message,
    /// `prompts.general`, as the layers of the Workspace resolve it.
    general: Option<String>,
}

/// What `message` opens `session` of `workspace` with, when `turn` is its
/// first; `None` for every later turn.
///
/// The turn is the one the timeline counts, so a restart, a resume or a
/// compaction starts no second first turn. A branch copies its parent's rows,
/// so only a branch taken at the parent's first prompt has one.
pub(super) fn of(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    turn: u32,
    message: &Message,
) -> Option<Opening> {
    if turn != 1 {
        return None;
    }
    let general = workspace_layers(shared, workspace)
        .inspect_err(|error| tracing::warn!(%session, ?error, "couldn't read prompts.general"))
        .ok()
        .and_then(|data| resolved(&data.layers()).general);
    Some(Opening {
        message: message.clone(),
        general,
    })
}

/// Composes `message` for the Harness with `preamble` and any first-turn `opening`.
/// A slash command precedes both context and attachments on every turn.
pub(super) fn turn_text(
    opening: Option<&Opening>,
    preamble: Option<&str>,
    message: &Message,
) -> String {
    match opening {
        Some(opening) => first_turn(&opening.message, preamble, opening.general.as_deref()),
        None => first_turn(message, preamble, None),
    }
}

/// The text `message` was typed as, without the tray's attachments.
pub(super) fn typed(message: &Message) -> String {
    message.text_with(block)
}

/// `attachment` as a slash command's argument: an issue or a pull request as
/// its URL, one word a command can read as `$1`, and anything else as its
/// [`block`].
fn argument(attachment: &Attachment) -> String {
    if attachment.kind.is_link() {
        attachment.path.to_string_lossy().into_owned()
    } else {
        block(attachment)
    }
}

/// Whether `message` opens with a slash command, which a Harness may handle
/// without its model reading the rest of the turn.
pub(super) fn is_command(message: &Message) -> bool {
    typed(message).trim_start().starts_with('/')
}

/// The text of a first turn: `preamble`, then `general`, then `message`. A
/// message that is a slash command goes first instead, each issue or pull
/// request in it as its URL, followed by the preamble, `general`, the tray's
/// attachments and those issues and pull requests.
///
/// A Harness reads a command only at the start of its text, and takes what
/// follows as the command's arguments, so the rest still reaches the agent
/// on Claude Code and Codex, and through Pi's skills. A Pi prompt template
/// passes on only the arguments it names, and a Pi extension command keeps
/// the whole message to itself.
fn first_turn(message: &Message, preamble: Option<&str>, general: Option<&str>) -> String {
    let general = general.map(str::trim).unwrap_or_default();
    if !is_command(message) {
        return compose_turn(preamble, &paragraphs([general, &message.compose()]));
    }
    let typed = message.text_with(argument);
    let command = typed.trim_start();
    let in_text = message.tokens.iter().map(|token| &token.attachment);
    let links = in_text.filter(|attachment| attachment.kind.is_link());
    let attached: Vec<String> = message.tray.iter().chain(links).map(block).collect();
    let rest = paragraphs([general, &attached.join("\n")]);
    paragraphs([command, &compose_turn(preamble, &rest)])
}

/// The `parts` that say something, a blank line apart.
fn paragraphs(parts: [&str; 2]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}
