use std::path::PathBuf;

use ensemblr_client::{ContextUsage, SlashCommandInfo};
use ensemblr_core::ThinkingLevel;
use ensemblr_core::attachment::{AUTO_CONVERT_CHARS, Attachment, AttachmentKind};
use ensemblr_core::message::{Message, Token};

use super::{Sigil, Trigger, appended, commands, converts, message, next_level, shows_gauge};

fn file(name: &str) -> Attachment {
    Attachment {
        kind: AttachmentKind::File,
        name: name.to_owned(),
        path: PathBuf::from(name),
        bytes: 10,
        preview: None,
    }
}

fn trigger(sigil: Sigil, at: usize, query: &str) -> Trigger {
    Trigger {
        sigil,
        at,
        query: query.to_owned(),
    }
}

#[test]
fn trigger_at() {
    let at = |text: &str, cursor| super::trigger_at(text, cursor, &[], true);
    assert_eq!(at("@", 1), Some(trigger(Sigil::Files, 0, "")));
    assert_eq!(
        at("look at @src/li", 15),
        Some(trigger(Sigil::Files, 8, "src/li"))
    );
    assert_eq!(at("fix #12", 7), Some(trigger(Sigil::Issues, 4, "12")));
    assert_eq!(at("  /rev", 6), Some(trigger(Sigil::Commands, 2, "rev")));
    // A slash anywhere but at the start is a path, and a mail is no mention.
    assert_eq!(at("read a/b", 8), None);
    assert_eq!(at("x /rev", 6), None);
    assert_eq!(at("me@host", 7), None);
    // The caret after a space has left the word.
    assert_eq!(at("@src ", 5), None);
    // In a shell command, `@`, `#` and `/` are the shell's.
    assert_eq!(at("!git log @{u}", 13), None);
    assert_eq!(at("!gh pr view #12", 15), None);
    assert_eq!(at("! /bin/ls", 9), None);
    // A `!` draft with an attachment is a message: its popups open.
    assert_eq!(
        super::trigger_at("!look @src", 10, &[], false),
        Some(trigger(Sigil::Files, 6, "src"))
    );
    let token = 1..4;
    assert_eq!(
        super::trigger_at("!ab @src", 8, std::slice::from_ref(&token), true),
        Some(trigger(Sigil::Files, 4, "src"))
    );
    // Inside an attachment's token, nothing opens.
    let token = 0..7;
    assert_eq!(
        super::trigger_at("@lib.rs", 7, std::slice::from_ref(&token), true),
        None
    );
    // A caret off a character boundary, or past the end, opens nothing.
    assert_eq!(at("é@", 1), None);
    assert_eq!(at("@a", 9), None);
    assert_eq!(trigger(Sigil::Files, 8, "src/li").range(), 8..15);
}

#[test]
fn slash_commands_match_by_prefix_then_anywhere() {
    let command = |name: &str| SlashCommandInfo {
        name: name.to_owned(),
        description: String::new(),
    };
    let all = [command("compact"), command("review"), command("pr-review")];
    assert_eq!(commands(&all, "rev"), vec![1, 2]);
    assert_eq!(commands(&all, ""), vec![0, 1, 2]);
    assert_eq!(commands(&all, "zzz"), Vec::<usize>::new());
}

#[test]
fn auto_convert_at_5000_characters() {
    let at = "é".repeat(AUTO_CONVERT_CHARS);
    assert!(!converts(&at, true));
    let past = format!("{at}x");
    assert!(converts(&past, true));
    assert!(!converts(&past, false));
}

#[test]
fn a_token_still_being_stored_leaves_the_message() {
    let lib = file("lib.rs");
    let text = "see lib.rs and shot.png now";
    let spans = [(4..10, Some(&lib)), (15..23, None)];
    let sent = message(text, spans, Vec::new());
    assert_eq!(sent.text, "see lib.rs and  now");
    assert_eq!(
        sent.tokens,
        vec![Token {
            range: 4..10,
            attachment: lib
        }]
    );
    assert!(sent.check().is_ok());
}

#[test]
fn a_refused_message_goes_back_after_the_draft() {
    let lib = file("lib.rs");
    let back = Message {
        text: "read lib.rs".to_owned(),
        tokens: vec![Token {
            range: 5..11,
            attachment: lib.clone(),
        }],
        tray: vec![file("paste.txt")],
    };
    let current = Message::text("new words");
    let joined = appended(current, back.clone());
    assert_eq!(joined.text, "new words\n\nread lib.rs");
    assert_eq!(joined.tokens[0].range, 16..22);
    assert_eq!(&joined.text[16..22], "lib.rs");
    assert_eq!(joined.tray, vec![file("paste.txt")]);
    assert!(joined.check().is_ok());
    assert_eq!(appended(Message::default(), back.clone()), back);
    let held = Message::text("new words");
    assert_eq!(appended(held.clone(), Message::default()), held);
}

#[test]
fn thinking_cycles_round_its_models_levels() {
    let levels = [ThinkingLevel::Low, ThinkingLevel::High];
    assert_eq!(next_level(&levels, None), Some(ThinkingLevel::Low));
    assert_eq!(
        next_level(&levels, Some(ThinkingLevel::Low)),
        Some(ThinkingLevel::High)
    );
    assert_eq!(
        next_level(&levels, Some(ThinkingLevel::High)),
        Some(ThinkingLevel::Low)
    );
    assert_eq!(next_level(&[], Some(ThinkingLevel::High)), None);
}

#[test]
fn the_gauge_shows_once_used_always_or_past_seventy_percent() {
    let usage = |used| ContextUsage {
        used,
        window: 100_000,
    };
    assert!(!shows_gauge(None, true));
    assert!(!shows_gauge(Some(usage(0)), true));
    assert!(shows_gauge(Some(usage(1)), true));
    assert!(!shows_gauge(None, false));
    assert!(!shows_gauge(Some(usage(70_000)), false));
    assert!(shows_gauge(Some(usage(70_001)), false));
}
