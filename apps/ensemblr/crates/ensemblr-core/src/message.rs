//! What the user sends a Session: their text with attachments in place,
//! and stored text pinned before it (phase 8; Ensemblr 0.2 ADR 0047,
//! 0067), and the prompt the Harness reads from it.
//!
//! The composer's draft is text plus tokens: each token covers the bytes
//! of the text its chip shows, as `gpui-component`'s inline tokens do. The
//! prompt puts the tray's attachments first, then the text with each
//! token's bytes replaced by its attachment, in place. An attachment goes
//! in as a reference the agent reads, never as its bytes.

use std::fmt::Write as _;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::attachment::{Attachment, AttachmentKind};

ensemblr_base::id! {
    /// The id a client picks for a prompt it sends (r12), so the prompt it
    /// shows while the message is on its way and the one the daemon records
    /// are one row: the recorded `UserPrompt` carries it back. A UUID v7.
    PromptId
}

crate::id::as_string!(PromptId);

ensemblr_base::id! {
    /// The id a client picks for one click on Edit of a queued message, so
    /// asking again after a lost answer is the same take. A UUID v7.
    TakeId
}

crate::id::as_string!(TakeId);

/// A message from the user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// What they wrote, each token's own text in its place.
    pub text: String,
    /// The attachments in the text, in order.
    #[serde(default)]
    pub tokens: Vec<Token>,
    /// The stored text above the draft, in the order it was added.
    #[serde(default)]
    pub tray: Vec<Attachment>,
}

/// One attachment in a message's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    /// The bytes of [`Message::text`] its chip covers: never empty, on
    /// character boundaries.
    pub range: Range<u32>,
    /// What it is.
    pub attachment: Attachment,
}

/// Why a message's tokens don't fit its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageProblem {
    /// A token's range is empty, past the text's end, or cuts a character.
    TokenRange,
    /// Two tokens overlap, or aren't in the text's order.
    TokenOverlap,
}

impl Message {
    /// A message of `text` alone.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Whether it says nothing: no text but blanks, and no attachment.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty() && self.tokens.is_empty() && self.tray.is_empty()
    }

    /// Checks its tokens against its text: each range non-empty, inside the
    /// text and on character boundaries, in order, none overlapping.
    ///
    /// # Errors
    ///
    /// The first [`MessageProblem`] found.
    pub fn check(&self) -> Result<(), MessageProblem> {
        let mut end = 0;
        for token in &self.tokens {
            let range = byte_range(&token.range);
            if range.is_empty() || self.text.get(range.clone()).is_none() {
                return Err(MessageProblem::TokenRange);
            }
            if range.start < end {
                return Err(MessageProblem::TokenOverlap);
            }
            end = range.end;
        }
        Ok(())
    }

    /// The prompt the Harness reads: the tray's attachments, one a line,
    /// then a blank line and the text with each token replaced by its
    /// attachment. A token that doesn't [`check`](Self::check) is left as
    /// its text.
    #[must_use]
    pub fn compose(&self) -> String {
        let mut prompt = String::with_capacity(self.text.len());
        for attachment in &self.tray {
            prompt.push_str(&block(attachment));
            prompt.push('\n');
        }
        if !self.tray.is_empty() && !self.text.is_empty() {
            prompt.push('\n');
        }
        prompt.push_str(&self.text_with(block));
        prompt
    }

    /// The text with each token's bytes replaced by what `written` makes of
    /// its attachment, without the tray. A token that doesn't
    /// [`check`](Self::check) is left as its text.
    #[must_use]
    pub fn text_with(&self, written: impl Fn(&Attachment) -> String) -> String {
        let mut text = String::with_capacity(self.text.len());
        self.walk(|before, token| {
            text.push_str(before);
            if let Some(token) = token {
                text.push_str(&written(&token.attachment));
            }
        });
        text
    }

    /// What the user wrote, for naming: the text with every picture's chip
    /// taken out. A picture's name is the one its screenshot tool gave it,
    /// a date and a time, never what the message is about; a file's or a
    /// folder's chip keeps its name, since the user mentioned it. What names a Session and its Workspace reads this. A token that
    /// doesn't [`check`](Self::check) stays as its text.
    #[must_use]
    pub fn own_words(&self) -> String {
        let mut words = String::with_capacity(self.text.len());
        self.walk(|before, token| {
            words.push_str(before);
            let named = token.filter(|token| token.attachment.kind != AttachmentKind::Image);
            if let Some(token) = named {
                words.push_str(self.text.get(byte_range(&token.range)).unwrap_or_default());
            }
        });
        words
    }

    /// Calls `each` with the text before every token that fits, then that
    /// token, and last with the text after the last one and no token. A
    /// token that doesn't fit is left in the text around it.
    fn walk<'a>(&'a self, mut each: impl FnMut(&'a str, Option<&'a Token>)) {
        let mut copied = 0;
        for token in &self.tokens {
            let range = byte_range(&token.range);
            let fits = range.start >= copied && !range.is_empty();
            let (Some(before), Some(_)) = (
                self.text.get(copied..range.start).filter(|_| fits),
                self.text.get(range.clone()),
            ) else {
                continue;
            };
            each(before, Some(token));
            copied = range.end;
        }
        each(self.text.get(copied..).unwrap_or_default(), None);
    }
}

/// `attachment` as the prompt names it:
/// `<attached_file path="…" kind="…" name="…"/>`; an issue or a pull
/// request as `<attached_link url="…" kind="linear_issue" name="TSC-1"/>`,
/// which the agent reads with Linear's tools or `gh`, so it tells an
/// attachment from a link the user pasted; a Session as
/// `<attached_session agentSessionId="…" name="…"/>`, the id the control
/// layer's conversation tools take, so the agent reads the very Session
/// the user meant; a terminal as
/// `<attached_terminal terminalId="…" command="…"/>`, the Dock Shell the
/// user's `!` typed `command` into, which the agent follows with the
/// control layer's terminal tools (ADR 0188).
#[must_use]
pub fn block(attachment: &Attachment) -> String {
    let kind = attachment.kind;
    let (tag, id, label, word) = match kind {
        AttachmentKind::Terminal => ("attached_terminal", "terminalId", "command", None),
        AttachmentKind::Session => ("attached_session", "agentSessionId", "name", None),
        _ if kind.is_link() => ("attached_link", "url", "name", Some(kind.word())),
        _ => ("attached_file", "path", "name", Some(kind.word())),
    };
    let mut block = format!("<{tag} {id}=\"");
    escape(&attachment.path.to_string_lossy(), &mut block);
    if let Some(word) = word {
        let _infallible = write!(block, "\" kind=\"{word}");
    }
    let _infallible = write!(block, "\" {label}=\"");
    escape(&attachment.name, &mut block);
    block.push_str("\"/>");
    block
}

/// `range` as byte offsets.
fn byte_range(range: &Range<u32>) -> Range<usize> {
    let at = |offset: u32| usize::try_from(offset).unwrap_or(usize::MAX);
    at(range.start)..at(range.end)
}

/// `text` into `out` as an XML attribute's value.
fn escape(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Message, MessageProblem, Token};
    use crate::attachment::{Attachment, AttachmentKind};

    fn attachment(kind: AttachmentKind, name: &str, path: &str) -> Attachment {
        Attachment {
            kind,
            name: name.to_owned(),
            path: PathBuf::from(path),
            bytes: 10,
            preview: None,
        }
    }

    fn token(range: std::ops::Range<u32>, name: &str) -> Token {
        Token {
            range,
            attachment: attachment(AttachmentKind::File, name, &format!("src/{name}")),
        }
    }

    #[test]
    fn compose_puts_the_tray_first_and_each_token_in_place() {
        let message = Message {
            text: "compare lib.rs with \"a<b\".rs please".to_owned(),
            tokens: vec![token(8..14, "lib.rs"), token(20..28, "a<b\".rs")],
            tray: vec![attachment(
                AttachmentKind::Text,
                "Pasted text.txt",
                ".context/attachments/ab/Pasted text.txt",
            )],
        };

        assert_eq!(message.check(), Ok(()));
        assert_eq!(
            message.compose(),
            "<attached_file path=\".context/attachments/ab/Pasted text.txt\" kind=\"text\" \
             name=\"Pasted text.txt\"/>\n\ncompare <attached_file path=\"src/lib.rs\" \
             kind=\"file\" name=\"lib.rs\"/> with <attached_file path=\"src/a&lt;b&quot;.rs\" \
             kind=\"file\" name=\"a&lt;b&quot;.rs\"/> please"
        );
    }

    #[test]
    fn an_issue_or_a_pull_request_composes_as_an_attached_link_to_its_page() {
        let link = |range, kind, name: &str, url: &str| Token {
            range,
            attachment: Attachment {
                bytes: 0,
                ..attachment(kind, name, url)
            },
        };
        let message = Message {
            text: "review PR #42 for TSC-326 ".to_owned(),
            tokens: vec![
                link(
                    7..13,
                    AttachmentKind::PullRequest,
                    "PR #42",
                    "https://github.com/o/r/pull/42",
                ),
                link(
                    18..25,
                    AttachmentKind::LinearIssue,
                    "TSC-326",
                    "https://linear.app/acme/issue/TSC-326/fix-it",
                ),
            ],
            tray: Vec::new(),
        };

        assert_eq!(message.check(), Ok(()));
        assert_eq!(
            message.compose(),
            "review <attached_link url=\"https://github.com/o/r/pull/42\" \
             kind=\"pull_request\" name=\"PR #42\"/> for \
             <attached_link url=\"https://linear.app/acme/issue/TSC-326/fix-it\" \
             kind=\"linear_issue\" name=\"TSC-326\"/> "
        );
        assert_eq!(message.own_words(), "review PR #42 for TSC-326 ");
    }

    #[test]
    fn a_session_composes_as_its_id_and_name_for_the_conversation_tools() {
        let id = "019a1b2c-0000-7000-8000-000000000001";
        let message = Message {
            text: "ask Fix \"lexer\" what it found".to_owned(),
            tokens: vec![Token {
                range: 4..15,
                attachment: Attachment {
                    bytes: 0,
                    ..attachment(AttachmentKind::Session, "Fix \"lexer\"", id)
                },
            }],
            tray: Vec::new(),
        };

        assert_eq!(message.check(), Ok(()));
        assert_eq!(
            message.compose(),
            format!(
                "ask <attached_session agentSessionId=\"{id}\" name=\"Fix &quot;lexer&quot;\"/> \
                 what it found"
            )
        );
        assert_eq!(message.own_words(), "ask Fix \"lexer\" what it found");
    }

    #[test]
    fn a_terminal_composes_as_its_id_and_the_command_typed_into_it() {
        let id = "019a1b2c-0000-7000-8000-0000000000aa";
        let command = "cargo test -p \"core\" && echo <done>";
        let message = Message {
            text: command.to_owned(),
            tokens: vec![Token {
                range: 0..u32::try_from(command.len()).unwrap(),
                attachment: Attachment {
                    bytes: 0,
                    ..attachment(AttachmentKind::Terminal, command, id)
                },
            }],
            tray: Vec::new(),
        };

        assert_eq!(message.check(), Ok(()));
        assert_eq!(
            message.compose(),
            format!(
                "<attached_terminal terminalId=\"{id}\" command=\"cargo test -p &quot;core&quot; \
                 &amp;&amp; echo &lt;done&gt;\"/>"
            )
        );
        assert_eq!(message.own_words(), command);
    }

    #[test]
    fn own_words_leave_out_pictures_names_and_keep_files() {
        let picture = |range, name: &str| Token {
            range,
            attachment: attachment(AttachmentKind::Image, name, ".context/attachments/ab/x.png"),
        };
        let text = "shot one.png shot two.png\n\nFix the bug in lib.rs";
        let message = Message {
            text: text.to_owned(),
            tokens: vec![
                picture(0..12, "shot one.png"),
                picture(13..25, "shot two.png"),
                token(42..48, "lib.rs"),
            ],
            tray: Vec::new(),
        };

        assert_eq!(message.check(), Ok(()));
        assert_eq!(message.own_words(), " \n\nFix the bug in lib.rs");
        assert_eq!(Message::text("go on").own_words(), "go on");
    }

    #[test]
    fn a_message_of_text_alone_is_its_text() {
        assert_eq!(Message::text("go on").compose(), "go on");
        assert!(Message::text(" \n").is_blank());
        assert!(!Message::text("go").is_blank());
    }

    #[test]
    fn tokens_that_dont_fit_the_text_are_refused() {
        let text = "héllo world".to_owned();
        let at = |tokens: Vec<Token>| Message {
            text: text.clone(),
            tokens,
            tray: Vec::new(),
        };

        assert_eq!(
            at(vec![token(0..0, "x")]).check(),
            Err(MessageProblem::TokenRange)
        );
        assert_eq!(
            at(vec![token(1..2, "é")]).check(),
            Err(MessageProblem::TokenRange)
        );
        assert_eq!(
            at(vec![token(7..40, "w")]).check(),
            Err(MessageProblem::TokenRange)
        );
        assert_eq!(
            at(vec![token(7..12, "world"), token(0..6, "héllo")]).check(),
            Err(MessageProblem::TokenOverlap)
        );
        assert_eq!(
            at(vec![token(0..6, "héllo"), token(7..12, "world")]).check(),
            Ok(())
        );
        // A bad token composes as its text rather than cutting the prompt.
        assert_eq!(at(vec![token(1..2, "é")]).compose(), text);
    }
}
