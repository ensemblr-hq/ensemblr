//! `config.json`'s terminal settings, each key read on its own: a value
//! out of range or of the wrong type falls back to its default, and never
//! takes the others with it.

use ensemblr_core::terminal::{
    DEFAULT_FONT, DEFAULT_FONT_SIZE, DEFAULT_SCROLLBACK_MB, TerminalConfig, TerminalFont,
};
use serde_json::{Value, json};

fn appearance(key: &str, value: &Value) -> TerminalConfig {
    TerminalConfig::from_raw(&json!({ "app": { "appearance": { key: value } } }))
}

#[test]
fn every_key_is_read_where_the_settings_guide_puts_it() {
    let raw = json!({ "app": {
        "appearance": {
            "terminalScrollbackMb": 50,
            "terminalFont": "Iosevka Term",
            "terminalFontSize": 14
        },
        "experimental": { "tuiHarnesses": true }
    }});

    assert_eq!(
        TerminalConfig::from_raw(&raw),
        TerminalConfig {
            scrollback_mb: 50,
            font: TerminalFont {
                family: "Iosevka Term".to_owned(),
                size: 14,
            },
            tui_harnesses: true,
        }
    );
}

#[test]
fn nothing_said_is_every_default() {
    for raw in [
        json!({}),
        json!({ "app": [] }),
        json!(null),
        json!({ "app": { "appearance": 3 } }),
    ] {
        assert_eq!(
            TerminalConfig::from_raw(&raw),
            TerminalConfig::default(),
            "{raw}"
        );
    }
    let defaults = TerminalConfig::default();
    assert_eq!(defaults.scrollback_mb, DEFAULT_SCROLLBACK_MB);
    assert_eq!(defaults.font.family, DEFAULT_FONT);
    assert_eq!(defaults.font.size, DEFAULT_FONT_SIZE);
    assert!(!defaults.tui_harnesses);
}

#[test]
fn the_scrollback_takes_whole_megabytes_from_1_to_200() {
    for (value, read) in [
        (json!(1), 1),
        (json!(200), 200),
        (json!(0), DEFAULT_SCROLLBACK_MB),
        (json!(201), DEFAULT_SCROLLBACK_MB),
        (json!(-5), DEFAULT_SCROLLBACK_MB),
        (json!(12.5), DEFAULT_SCROLLBACK_MB),
        (json!("50"), DEFAULT_SCROLLBACK_MB),
        (json!(70_000), DEFAULT_SCROLLBACK_MB),
    ] {
        assert_eq!(
            appearance("terminalScrollbackMb", &value).scrollback_mb,
            read,
            "{value}"
        );
    }
}

#[test]
fn the_font_is_any_family_named_and_a_size_from_8_to_24() {
    assert_eq!(
        appearance("terminalFont", &json!(" Fira Code "))
            .font
            .family,
        "Fira Code"
    );
    for blank in [json!(""), json!("   "), json!(12), json!(null)] {
        assert_eq!(
            appearance("terminalFont", &blank).font.family,
            DEFAULT_FONT,
            "{blank}"
        );
    }
    for (value, read) in [
        (json!(8), 8),
        (json!(24), 24),
        (json!(7), DEFAULT_FONT_SIZE),
        (json!(25), DEFAULT_FONT_SIZE),
        (json!(13.5), DEFAULT_FONT_SIZE),
        (json!("14"), DEFAULT_FONT_SIZE),
    ] {
        assert_eq!(
            appearance("terminalFontSize", &value).font.size,
            read,
            "{value}"
        );
    }
}

#[test]
fn terminal_agents_are_on_only_for_a_true() {
    let experimental = |value: Value| {
        TerminalConfig::from_raw(&json!({ "app": { "experimental": { "tuiHarnesses": value } } }))
    };

    assert!(experimental(json!(true)).tui_harnesses);
    assert!(!experimental(json!(false)).tui_harnesses);
    assert!(!experimental(json!("true")).tui_harnesses);
    assert!(!experimental(json!(1)).tui_harnesses);
}

#[test]
fn one_bad_value_leaves_the_others_read() {
    let raw = json!({ "app": { "appearance": {
        "terminalScrollbackMb": "lots",
        "terminalFont": "Hack",
        "terminalFontSize": 99
    }}});

    let config = TerminalConfig::from_raw(&raw);

    assert_eq!(config.scrollback_mb, DEFAULT_SCROLLBACK_MB);
    assert_eq!(config.font.family, "Hack");
    assert_eq!(config.font.size, DEFAULT_FONT_SIZE);
}
