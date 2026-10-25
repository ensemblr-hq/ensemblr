//! What a client does to a terminal: input, resize, scroll, the wheel,
//! the selection, copy and the password prompt's answer.

use std::sync::Arc;

use ensemblr_core::terminal::{Input, Key, MAX_PASTE, TerminalId};
use ensemblr_protocol::{Failure, Response, TerminalFailure, TerminalOp, TerminalResponse};
use ensemblr_terminal::InputError;

use super::registry;
use crate::review;
use crate::shared::Shared;

/// `TerminalOp` → `Done`, `Copied` or `Answered`.
pub(super) fn run(
    shared: &Arc<Shared>,
    terminal: TerminalId,
    op: TerminalOp,
) -> Result<Response, Failure> {
    let (workspace, handle) = registry::get(shared, terminal)?;
    let answer = match op {
        TerminalOp::Input { input } => {
            // The command line the user runs, as the grid shows it.
            let line = runs_a_line(&input).then(|| handle.cursor_line());
            handle.input(input).map_err(refused)?;
            if let Some(line) = line {
                review::terminal_line(shared, workspace, &line);
            }
            return Ok(Response::Done);
        }
        TerminalOp::Resize { size, cell } => {
            handle.resize(size, cell);
            return Ok(Response::Done);
        }
        TerminalOp::Scroll { scroll } => {
            handle.scroll(scroll);
            return Ok(Response::Done);
        }
        TerminalOp::Wheel {
            lines,
            line,
            col,
            mods,
        } => {
            handle.wheel(lines, line, col, mods);
            return Ok(Response::Done);
        }
        TerminalOp::Select { select } => {
            handle.select(select);
            return Ok(Response::Done);
        }
        TerminalOp::Copy => TerminalResponse::Copied {
            text: handle.copy(),
        },
        TerminalOp::AnswerPrompt { value } => TerminalResponse::Answered {
            answered: handle.answer_prompt(value),
        },
    };
    Ok(Response::Terminal(answer))
}

/// Whether `input` ends a command line: a return, typed or in text.
fn runs_a_line(input: &Input) -> bool {
    match input {
        Input::Key { key, .. } => *key == Key::Enter,
        Input::Text(text) => text.contains('\r'),
        Input::Paste(_) | Input::Mouse(_) | Input::Focus(_) => false,
    }
}

fn refused(error: InputError) -> Failure {
    Failure::Terminal(match error {
        InputError::ReadOnly => TerminalFailure::ReadOnly,
        InputError::Exited => TerminalFailure::Exited,
        InputError::Busy => TerminalFailure::Busy,
        InputError::TooLarge => TerminalFailure::PasteTooLarge {
            limit: u32::try_from(MAX_PASTE).unwrap_or(u32::MAX),
        },
    })
}
