use std::collections::HashSet;

use super::{
    Clash, Command, KeyStyle, Keys, SendKey, Shortcuts, TEXT_FIELD_KEYS_LINUX, TEXT_FIELD_KEYS_MAC,
    text_fields_use, text_fields_use_in,
};

const STYLES: [KeyStyle; 2] = [KeyStyle::Linux, KeyStyle::Mac];

/// A keystroke as this platform reads it, with `secondary-` for Ctrl or ⌘.
fn keys(text: &str) -> Keys {
    Keys::parse(text).unwrap()
}

fn keys_in(text: &str, style: KeyStyle) -> Keys {
    Keys::parse_in(text, style).unwrap()
}

#[test]
fn every_command_has_its_own_id() {
    let ids: HashSet<_> = Command::ALL.iter().map(|command| command.id()).collect();
    assert_eq!(ids.len(), Command::ALL.len());
    for command in Command::ALL {
        assert_eq!(Command::from_id(command.id()), Some(command));
    }
}

#[test]
fn every_command_has_its_own_default_in_both_styles() {
    for style in STYLES {
        let defaults: HashSet<_> = Command::ALL
            .iter()
            .map(|command| command.default_keys_in(style))
            .collect();
        assert_eq!(defaults.len(), Command::ALL.len(), "{style:?}");
    }
}

#[test]
fn the_prompt_jumps_leave_text_fields_their_keys() {
    for style in STYLES {
        for command in [Command::PreviousPrompt, Command::NextPrompt] {
            let keys = command.default_keys_in(style);
            assert!(!text_fields_use_in(&keys, style), "{keys:?} in {style:?}");
        }
    }
}

#[test]
fn the_defaults_use_ctrl_on_linux_and_command_on_a_mac() {
    let shown = |style: KeyStyle| -> Vec<String> {
        Command::ALL
            .iter()
            .map(|command| command.default_keys_in(style).display_in(style))
            .collect()
    };
    assert_eq!(
        shown(KeyStyle::Linux),
        [
            "Ctrl+N",
            "Ctrl+,",
            "Ctrl+K",
            "Alt+Up",
            "Alt+Down",
            "Ctrl+Shift+Up",
            "Ctrl+Shift+Down",
            "Ctrl+B",
            "Ctrl+Alt+B",
            "Ctrl+Q",
        ]
    );
    assert_eq!(
        shown(KeyStyle::Mac),
        [
            "⌘N",
            "⌘,",
            "⌘K",
            "⌥↑",
            "⌥↓",
            "⌃⌘↑",
            "⌃⌘↓",
            "⌘B",
            "⌥⌘B",
            "⌘Q"
        ]
    );
    assert_eq!(
        Command::Quit.default_keys_in(KeyStyle::Linux).to_gpui(),
        "ctrl-q"
    );
    assert_eq!(
        Command::Quit.default_keys_in(KeyStyle::Mac).to_gpui(),
        "super-q"
    );
}

#[test]
fn the_defaults_are_this_platforms() {
    for command in Command::ALL {
        assert_eq!(
            command.default_keys(),
            command.default_keys_in(KeyStyle::HERE)
        );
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
fn no_default_is_a_key_text_fields_use_in_either_style() {
    for style in STYLES {
        for command in Command::ALL {
            let keys = command.default_keys_in(style);
            assert!(keys.recordable(), "{command:?} in {style:?}");
            assert!(
                !text_fields_use_in(&keys, style),
                "{command:?} in {style:?}"
            );
        }
    }
}

#[test]
fn every_text_field_key_parses_in_its_style() {
    for (style, list) in [
        (KeyStyle::Linux, TEXT_FIELD_KEYS_LINUX),
        (KeyStyle::Mac, TEXT_FIELD_KEYS_MAC),
    ] {
        for text in list {
            assert!(Keys::parse_in(text, style).is_ok(), "{text}");
        }
    }
}

#[test]
fn no_text_field_key_is_listed_twice() {
    for (style, list) in [
        (KeyStyle::Linux, TEXT_FIELD_KEYS_LINUX),
        (KeyStyle::Mac, TEXT_FIELD_KEYS_MAC),
    ] {
        let parsed: HashSet<_> = list.iter().map(|text| keys_in(text, style)).collect();
        assert_eq!(parsed.len(), list.len(), "{style:?}");
    }
}

#[test]
fn a_rebound_command_has_its_new_keys_and_the_rest_keep_theirs() {
    let shortcuts = Shortcuts::default().rebind(Command::NewChat, keys("secondary-j"));
    assert_eq!(shortcuts.keys(Command::NewChat), keys("secondary-j"));
    assert!(!shortcuts.is_default(Command::NewChat));
    assert_eq!(shortcuts.keys(Command::Quit), keys("secondary-q"));
    assert!(shortcuts.any_changed());
}

#[test]
fn rebinding_to_the_default_forgets_the_change() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("secondary-j"))
        .rebind(Command::NewChat, keys("secondary-n"));
    assert_eq!(shortcuts, Shortcuts::default());
}

#[test]
fn reset_puts_back_one_default_and_reset_all_every_one() {
    let shortcuts = Shortcuts::default()
        .rebind(Command::NewChat, keys("secondary-j"))
        .rebind(Command::Quit, keys("secondary-shift-q"))
        .with_send_key(SendKey::CtrlEnter);

    let one = shortcuts.reset(Command::NewChat);
    assert!(one.is_default(Command::NewChat));
    assert_eq!(one.keys(Command::Quit), keys("secondary-shift-q"));

    let all = shortcuts.reset_all();
    assert!(!all.any_changed());
    // The send key is a choice of its own.
    assert_eq!(all.send_key(), SendKey::CtrlEnter);
}

#[test]
fn changing_leaves_the_shortcuts_it_started_from_alone() {
    let before = Shortcuts::default();
    let _after = before
        .rebind(Command::NewChat, keys("secondary-j"))
        .with_send_key(SendKey::CtrlEnter);
    assert_eq!(before, Shortcuts::default());
}

#[test]
fn two_commands_on_one_keystroke_each_name_the_other() {
    let shortcuts = Shortcuts::default().rebind(Command::NewChat, keys("secondary-q"));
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
        Clash::Command(Command::NewChat).message(),
        "Also the shortcut for New Chat"
    );
}

#[test]
fn quit_closes_the_windows_on_macos_and_says_so() {
    if cfg!(target_os = "macos") {
        // The menu-bar icon's Quit ends the app there (ADR 0063).
        assert_eq!(Command::Quit.label(), "Close all windows");
        assert!(
            Command::Quit
                .description()
                .is_some_and(|said| said.contains("menu-bar icon"))
        );
    } else {
        assert_eq!(Command::Quit.label(), "Quit");
    }
}

#[test]
fn a_key_text_fields_need_clashes_with_typing() {
    for text in [
        "secondary-c",
        "secondary-shift-z",
        "secondary-enter",
        "alt-left",
        "home",
        "secondary-f",
    ] {
        assert!(text_fields_use(&keys(text)), "{text}");
    }
    assert!(!text_fields_use(&keys("secondary-j")));
    let shortcuts = Shortcuts::default().rebind(Command::SearchTasks, keys("secondary-v"));
    assert_eq!(
        shortcuts.clash(Command::SearchTasks),
        Some(Clash::TextFields)
    );
    assert_eq!(Clash::TextFields.message(), "Text fields use this key");
}

#[test]
fn linux_text_fields_use_ctrl_keys_and_leave_command_ones_alone() {
    let used = |text: &str| text_fields_use_in(&keys_in(text, KeyStyle::Linux), KeyStyle::Linux);
    for text in [
        "ctrl-c",
        "ctrl-shift-z",
        "ctrl-enter",
        "ctrl-f",
        "ctrl-h",
        "ctrl-y",
        "ctrl-home",
        "alt-left",
        "home",
    ] {
        assert!(used(text), "{text}");
    }
    for text in ["ctrl-j", "super-c", "super-enter", "ctrl-e", "ctrl-k"] {
        assert!(!used(text), "{text}");
    }
}

#[test]
fn mac_text_fields_use_command_keys_and_the_emacs_ones() {
    let used = |text: &str| text_fields_use_in(&keys_in(text, KeyStyle::Mac), KeyStyle::Mac);
    for text in [
        "cmd-c",
        "secondary-v",
        "secondary-shift-z",
        "secondary-enter",
        "secondary-f",
        "secondary-shift-f",
        "secondary-left",
        "secondary-backspace",
        "secondary-alt-up",
        "secondary-[",
        "secondary-.",
        "ctrl-a",
        "ctrl-e",
        "ctrl-cmd-space",
        "alt-left",
        "shift-alt-up",
        "home",
    ] {
        assert!(used(text), "{text}");
    }
    // Ctrl+C and Ctrl+V do nothing in a text field on a Mac, and ⌘Y is free.
    for text in [
        "ctrl-c",
        "ctrl-v",
        "ctrl-h",
        "secondary-y",
        "secondary-j",
        "ctrl-enter",
    ] {
        assert!(!used(text), "{text}");
    }
}

#[test]
fn the_same_keys_clash_with_typing_only_where_a_text_field_uses_them() {
    // ⌘V pastes on a Mac; Super+V is nothing on Linux.
    let paste = Keys::secondary_in(KeyStyle::Mac, "v");
    assert!(text_fields_use_in(&paste, KeyStyle::Mac));
    assert!(!text_fields_use_in(&paste, KeyStyle::Linux));
    // Ctrl+V pastes on Linux.
    let ctrl_paste = Keys::secondary_in(KeyStyle::Linux, "v");
    assert!(text_fields_use_in(&ctrl_paste, KeyStyle::Linux));
    assert!(!text_fields_use_in(&ctrl_paste, KeyStyle::Mac));
}

#[test]
fn enter_sends_unless_shift_is_held() {
    let key = SendKey::Enter;
    assert!(key.sends(false, false));
    assert!(key.sends(false, true));
    assert!(!key.sends(true, false));
}

#[test]
fn the_secondary_enter_sends_and_enter_adds_a_line() {
    let key = SendKey::CtrlEnter;
    assert!(key.sends(false, true));
    assert!(!key.sends(false, false));
    assert!(!key.sends(true, false));
}

#[test]
fn the_send_key_starts_as_enter_and_each_has_its_hint() {
    assert_eq!(Shortcuts::default().send_key(), SendKey::Enter);
    assert_eq!(SendKey::Enter.hint_in(KeyStyle::Linux), "Enter to send");
    assert_eq!(SendKey::Enter.hint_in(KeyStyle::Mac), "Enter to send");
    assert_eq!(
        SendKey::CtrlEnter.hint_in(KeyStyle::Linux),
        "Ctrl+Enter to send"
    );
    assert_eq!(SendKey::CtrlEnter.hint_in(KeyStyle::Mac), "⌘Enter to send");
}

#[test]
fn the_send_keys_are_written_as_the_platform_writes_them() {
    for (key, style, label, detail, quick) in [
        (
            SendKey::Enter,
            KeyStyle::Linux,
            "Enter",
            "Shift+Enter adds a new line.",
            "Enter asks · Esc closes",
        ),
        (
            SendKey::Enter,
            KeyStyle::Mac,
            "Enter",
            "⇧Enter adds a new line.",
            "Enter asks · Esc closes",
        ),
        (
            SendKey::CtrlEnter,
            KeyStyle::Linux,
            "Ctrl+Enter",
            "Enter adds a new line.",
            "Ctrl+Enter asks · Esc closes",
        ),
        (
            SendKey::CtrlEnter,
            KeyStyle::Mac,
            "⌘Enter",
            "Enter adds a new line.",
            "⌘Enter asks · Esc closes",
        ),
    ] {
        assert_eq!(key.label_in(style), label, "{key:?} in {style:?}");
        assert_eq!(key.detail_in(style), detail, "{key:?} in {style:?}");
        assert_eq!(
            key.quick_panel_hint_in(style),
            quick,
            "{key:?} in {style:?}"
        );
    }
}

#[test]
fn the_send_key_text_is_this_platforms() {
    for key in SendKey::ALL {
        assert_eq!(key.label(), key.label_in(KeyStyle::HERE));
        assert_eq!(key.detail(), key.detail_in(KeyStyle::HERE));
        assert_eq!(key.hint(), key.hint_in(KeyStyle::HERE));
        assert_eq!(
            key.quick_panel_hint(),
            key.quick_panel_hint_in(KeyStyle::HERE)
        );
    }
}

#[test]
fn the_send_keys_ids_never_change() {
    assert_eq!(SendKey::Enter.id(), "enter");
    assert_eq!(SendKey::CtrlEnter.id(), "ctrl_enter");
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
fn a_hand_written_secondary_means_this_platforms_main_modifier() {
    let text = r#"{ "keys": { "quit": "secondary-q", "new-chat": "secondary-j" } }"#;
    let (read, warnings) = Shortcuts::from_json(text).unwrap();
    // `secondary-q` is Quit's default, so it isn't a change.
    assert!(read.is_default(Command::Quit));
    assert_eq!(read.keys(Command::NewChat), Keys::secondary("j"));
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
