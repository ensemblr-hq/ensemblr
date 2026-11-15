//! The composer's `!` (ADR 0188): a draft whose text starts with `!` and
//! that carries no attachment is a shell command. Send types it into a
//! new Dock Shell, then sends the Session that terminal as an attachment,
//! for its agent to follow.

use std::path::PathBuf;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::{Message, Token};
use ensemblr_core::terminal::TerminalId;

use super::token_text;

/// What starts a shell command.
pub(crate) const SIGIL: char = '!';

/// Whether `message` is a shell command, typed or still empty: its text
/// starts with `!` and it carries no attachment.
pub(crate) fn is_shell(message: &Message) -> bool {
    message.text.starts_with(SIGIL) && message.tokens.is_empty() && message.tray.is_empty()
}

/// The command a shell command runs: what follows the `!`, trimmed;
/// `None` for any other message, and for one with nothing after the `!`.
pub(crate) fn command(message: &Message) -> Option<&str> {
    if !is_shell(message) {
        return None;
    }
    let line = message.text.get(SIGIL.len_utf8()..)?.trim();
    (!line.is_empty()).then_some(line)
}

/// The message that hands the Session `terminal`, where `line` runs: the
/// command as one terminal token over the whole text: its first line, with
/// an ellipsis when it runs on, the attachment's name keeping all of it.
pub(crate) fn handed(line: &str, terminal: TerminalId) -> Message {
    let mut text = token_text(line.lines().next().unwrap_or_default());
    if line.lines().nth(1).is_some() {
        text.push('…');
    }
    let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
    Message {
        text,
        tokens: vec![Token {
            range: 0..end,
            attachment: Attachment {
                kind: AttachmentKind::Terminal,
                name: line.to_owned(),
                path: PathBuf::from(terminal.to_string()),
                bytes: 0,
                preview: None,
            },
        }],
        tray: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_core::attachment::{Attachment, AttachmentKind};
    use ensemblr_core::message::{Message, Token};
    use ensemblr_core::terminal::TerminalId;

    use super::{command, handed, is_shell};

    #[test]
    fn a_draft_starting_with_a_bang_is_a_shell_command() {
        assert_eq!(command(&Message::text("!cargo test ")), Some("cargo test"));
        assert_eq!(command(&Message::text("! git status")), Some("git status"));
        assert!(is_shell(&Message::text("!")));
        assert_eq!(command(&Message::text("!")), None);
        assert_eq!(command(&Message::text("!  \n")), None);
    }

    #[test]
    fn a_bang_anywhere_else_or_beside_an_attachment_is_a_message() {
        assert!(!is_shell(&Message::text(" !ls")));
        assert!(!is_shell(&Message::text("run !ls")));
        let attachment = Attachment {
            kind: AttachmentKind::File,
            name: "lib.rs".to_owned(),
            path: PathBuf::from("src/lib.rs"),
            bytes: 1,
            preview: None,
        };
        let with_token = Message {
            text: "!cat lib.rs".to_owned(),
            tokens: vec![Token {
                range: 5..11,
                attachment: attachment.clone(),
            }],
            tray: Vec::new(),
        };
        let with_tray = Message {
            tray: vec![attachment],
            ..Message::text("!ls")
        };
        assert_eq!(command(&with_token), None);
        assert_eq!(command(&with_tray), None);
    }

    #[test]
    fn the_handed_message_is_the_terminal_as_one_token_over_the_command() {
        let terminal: TerminalId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();

        let message = handed("npm test\n-- --watch", terminal);

        assert_eq!(message.check(), Ok(()));
        assert_eq!(message.text, "npm test…");
        let [token] = message.tokens.as_slice() else {
            panic!("one token: {message:?}");
        };
        assert_eq!(token.range, 0..u32::try_from(message.text.len()).unwrap());
        assert_eq!(token.attachment.kind, AttachmentKind::Terminal);
        assert_eq!(token.attachment.name, "npm test\n-- --watch");
        assert_eq!(token.attachment.path, PathBuf::from(terminal.to_string()));
        assert_eq!(
            message.compose(),
            format!(
                "<attached_terminal terminalId=\"{terminal}\" command=\"npm test\n-- --watch\"/>"
            )
        );
    }
}
