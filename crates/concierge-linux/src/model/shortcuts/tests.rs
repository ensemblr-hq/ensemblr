use std::collections::HashSet;

use super::{Clash, Command, Keys, SendKey, Shortcuts, TEXT_FIELD_KEYS, text_fields_use};

fn keys(text: &str) -> Keys {
    Keys::parse(text).unwrap()
}

#[test]
fn every_command_has_its_own_id_and_default() {
    let ids: HashSet<_> = Command::ALL.iter().map(|command| command.id()).collect();
    assert_eq!(ids.len(), Command::ALL.len());
    let defaults: HashSet<_> = Command::ALL
        .iter()
        .map(|command| command.default_keys())
        .collect();
    assert_eq!(defaults.len(), Command::ALL.len());
    for command in Command::ALL {
        assert_eq!(Command::from_id(command.id()), Some(command));
    }
}

#[test]
fn no_default_clashes_with_anything() {
    let shortcuts = Shortcuts::default();
    for command in Command::ALL {
        assert_eq!(shortcuts.clash(command), None, "{command:?}");
        assert!(command.default_keys().recordable(), "{command:?}");
    }
}

#[test]
fn every_text_field_key_parses() {
    for text in TEXT_FIELD_KEYS {
        assert!(Keys::parse(text).is_ok(), "{text}");
    }
}

#[test]
fn a_rebound_command_has_its_new_keys_and_the_rest_keep_theirs() {
    let shortcuts = Shortcuts::default().rebind(Command::NewChat, keys("ctrl-j"));
    assert_eq!(shortcuts.keys(Command::NewChat), keys("ctrl-j"));
    assert!(!shortcuts.is_default(Command::NewChat));
    assert_eq!(shortcuts.keys(Command::Quit), keys("ctrl-q"));
    assert!(shortcuts.any_changed());
}

#[test]
fn rebinding_to_the_default_forgets_the_change() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("ctrl-j"))
        .rebind(Command::NewChat, keys("ctrl-n"));
    assert_eq!(shortcuts, Shortcuts::default());
}

#[test]
fn reset_puts_back_one_default_and_reset_all_every_one() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("ctrl-j"))
        .rebind(Command::Quit, keys("ctrl-shift-q"))
        .with_send_key(SendKey::CtrlEnter);

    let one = shortcuts.reset(Command::NewChat);
    assert!(one.is_default(Command::NewChat));
    assert_eq!(one.keys(Command::Quit), keys("ctrl-shift-q"));

    let all = shortcuts.reset_all();
    assert!(!all.any_changed());
    // The send key is a choice of its own.
    assert_eq!(all.send_key(), SendKey::CtrlEnter);
}

#[test]
fn changing_leaves_the_shortcuts_it_started_from_alone() {
    let before = Shortcuts::default();
    let _after = before
        .rebind(Command::NewChat, keys("ctrl-j"))
        .with_send_key(SendKey::CtrlEnter);
    assert_eq!(before, Shortcuts::default());
}

#[test]
fn two_commands_on_one_keystroke_each_name_the_other() {
    let shortcuts = Shortcuts::default().rebind(Command::NewChat, keys("ctrl-q"));
    assert_eq!(
        shortcuts.clash(Command::NewChat),
        Some(Clash::Command(Command::Quit))
    );
    assert_eq!(
        shortcuts.clash(Command::Quit),
        Some(Clash::Command(Command::NewChat))
    );
    assert_eq!(shortcuts.clash(Command::OpenSettings), None);
    assert_eq!(
        Clash::Command(Command::Quit).message(),
        "Also the shortcut for Quit"
    );
}

#[test]
fn a_key_text_fields_need_clashes_with_typing() {
    for text in [
        "ctrl-c",
        "ctrl-shift-z",
        "ctrl-enter",
        "alt-left",
        "home",
        "ctrl-f",
        "ctrl-h",
    ] {
        assert!(text_fields_use(&keys(text)), "{text}");
    }
    assert!(!text_fields_use(&keys("ctrl-j")));
    let shortcuts = Shortcuts::default().rebind(Command::SearchTasks, keys("ctrl-v"));
    assert_eq!(
        shortcuts.clash(Command::SearchTasks),
        Some(Clash::TextFields)
    );
    assert_eq!(Clash::TextFields.message(), "Text fields use this key");
}

#[test]
fn enter_sends_unless_shift_is_held() {
    let key = SendKey::Enter;
    assert!(key.sends(false, false));
    assert!(key.sends(false, true));
    assert!(!key.sends(true, false));
}

#[test]
fn ctrl_enter_sends_and_enter_adds_a_line() {
    let key = SendKey::CtrlEnter;
    assert!(key.sends(false, true));
    assert!(!key.sends(false, false));
    assert!(!key.sends(true, false));
}

#[test]
fn the_send_key_starts_as_enter_and_each_has_its_hint() {
    assert_eq!(Shortcuts::default().send_key(), SendKey::Enter);
    assert_eq!(SendKey::Enter.hint(), "Enter to send");
    assert_eq!(SendKey::CtrlEnter.hint(), "Ctrl+Enter to send");
    assert_eq!(SendKey::CtrlEnter.detail(), "Enter adds a new line.");
}

#[test]
fn the_defaults_write_an_empty_file() {
    assert_eq!(Shortcuts::default().to_json(), "{}");
}

#[test]
fn only_what_the_user_changed_is_written() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("ctrl-shift-j"))
        .with_send_key(SendKey::CtrlEnter);
    let written: serde_json::Value = serde_json::from_str(&shortcuts.to_json()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "send_key": "ctrl_enter",
            "keys": { "new-chat": "ctrl-shift-j" }
        })
    );
}

#[test]
fn shortcuts_read_back_as_they_were_written() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("ctrl-shift-j"))
        .rebind(Command::NextTask, keys("f6"))
        .with_send_key(SendKey::CtrlEnter);
    let (read, warnings) = Shortcuts::from_json(&shortcuts.to_json()).unwrap();
    assert_eq!(read, shortcuts);
    assert_eq!(warnings, Vec::<String>::new());
}

#[test]
fn what_this_version_cant_use_is_skipped_with_a_warning() {
    let text = r#"{
        "send_key": "alt_enter",
        "keys": {
            "new-chat": "ctrl-j",
            "open-everything": "ctrl-e",
            "quit": "hyper-q",
            "next-task": 7
        },
        "theme": "dark"
    }"#;
    let (read, warnings) = Shortcuts::from_json(text).unwrap();
    assert_eq!(
        read,
        Shortcuts::default().rebind(Command::NewChat, keys("ctrl-j"))
    );
    assert_eq!(warnings.len(), 4, "{warnings:?}");
}

#[test]
fn a_file_that_isnt_a_json_object_is_an_error() {
    assert!(Shortcuts::from_json("send_key = enter").is_err());
    assert!(Shortcuts::from_json("[]").is_err());
}
