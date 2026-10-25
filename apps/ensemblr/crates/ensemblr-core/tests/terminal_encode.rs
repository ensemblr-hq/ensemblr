//! The bytes keys, pastes, the mouse and focus become (plan §3.2, the xterm
//! control-sequence rules): every key with and without `app_cursor`, each
//! modifier set, both paste modes and the three mouse formats.

use ensemblr_core::terminal::encode;
use ensemblr_core::terminal::{
    Key, Modes, Mods, MouseButton, MouseFormat, MouseInput, MouseKind, MouseReport,
};

const NONE: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};

/// Each modifier set but none, with xterm's parameter for it.
const MODIFIED: [(Mods, u8); 7] = [
    (
        Mods {
            ctrl: false,
            alt: false,
            shift: true,
        },
        2,
    ),
    (
        Mods {
            ctrl: false,
            alt: true,
            shift: false,
        },
        3,
    ),
    (
        Mods {
            ctrl: false,
            alt: true,
            shift: true,
        },
        4,
    ),
    (
        Mods {
            ctrl: true,
            alt: false,
            shift: false,
        },
        5,
    ),
    (
        Mods {
            ctrl: true,
            alt: false,
            shift: true,
        },
        6,
    ),
    (
        Mods {
            ctrl: true,
            alt: true,
            shift: false,
        },
        7,
    ),
    (
        Mods {
            ctrl: true,
            alt: true,
            shift: true,
        },
        8,
    ),
];

fn key(key: Key, held: Mods, modes: Modes) -> Vec<u8> {
    let mut out = Vec::new();
    encode::key(key, held, modes, &mut out);
    out
}

fn app_cursor() -> Modes {
    Modes {
        app_cursor: true,
        ..Modes::default()
    }
}

fn ctrl() -> Mods {
    Mods { ctrl: true, ..NONE }
}

fn alt() -> Mods {
    Mods { alt: true, ..NONE }
}

fn shift() -> Mods {
    Mods {
        shift: true,
        ..NONE
    }
}

#[test]
fn ctrl_with_a_letter_or_a_bracket_sends_its_control_byte() {
    for (character, byte) in [
        ('a', 0x01),
        ('c', 0x03),
        ('z', 0x1a),
        ('C', 0x03),
        ('[', 0x1b),
        ('\\', 0x1c),
        (']', 0x1d),
        ('^', 0x1e),
        ('_', 0x1f),
        ('@', 0x00),
        (' ', 0x00),
    ] {
        assert_eq!(
            key(Key::Char(character), ctrl(), Modes::default()),
            [byte],
            "{character:?}"
        );
    }
    // A character with no control byte is sent as itself.
    assert_eq!(key(Key::Char('1'), ctrl(), Modes::default()), b"1");
    assert_eq!(key(Key::Char('é'), NONE, Modes::default()), "é".as_bytes());
}

#[test]
fn alt_puts_escape_before_what_the_key_sends() {
    let ctrl_alt = Mods {
        ctrl: true,
        alt: true,
        shift: false,
    };

    assert_eq!(key(Key::Char('b'), alt(), Modes::default()), b"\x1bb");
    assert_eq!(key(Key::Char('c'), ctrl_alt, Modes::default()), b"\x1b\x03");
    assert_eq!(key(Key::Enter, alt(), Modes::default()), b"\x1b\r");
    assert_eq!(key(Key::Backspace, alt(), Modes::default()), b"\x1b\x7f");
    assert_eq!(key(Key::Escape, alt(), Modes::default()), b"\x1b\x1b");
}

#[test]
fn enter_tab_backspace_and_escape_send_their_bytes() {
    let plain = Modes::default();

    assert_eq!(key(Key::Enter, NONE, plain), b"\r");
    assert_eq!(key(Key::Enter, shift(), plain), b"\r");
    assert_eq!(key(Key::Tab, NONE, plain), b"\t");
    assert_eq!(key(Key::Tab, shift(), plain), b"\x1b[Z");
    assert_eq!(key(Key::Backspace, NONE, plain), [0x7f]);
    assert_eq!(key(Key::Backspace, ctrl(), plain), [0x08]);
    assert_eq!(key(Key::Escape, NONE, plain), [0x1b]);
}

#[test]
fn arrows_home_and_end_follow_app_cursor_only_without_modifiers() {
    for (pressed, last) in [
        (Key::Up, 'A'),
        (Key::Down, 'B'),
        (Key::Right, 'C'),
        (Key::Left, 'D'),
        (Key::Home, 'H'),
        (Key::End, 'F'),
    ] {
        assert_eq!(
            key(pressed, NONE, Modes::default()),
            format!("\x1b[{last}").as_bytes(),
            "{pressed:?}"
        );
        assert_eq!(
            key(pressed, NONE, app_cursor()),
            format!("\x1bO{last}").as_bytes(),
            "{pressed:?}"
        );
        for (held, parameter) in MODIFIED {
            let expected = format!("\x1b[1;{parameter}{last}");
            for modes in [Modes::default(), app_cursor()] {
                assert_eq!(
                    key(pressed, held, modes),
                    expected.as_bytes(),
                    "{pressed:?} {held:?}"
                );
            }
        }
    }
}

#[test]
fn insert_delete_and_the_page_keys_end_in_a_tilde() {
    for (pressed, code) in [
        (Key::Insert, 2),
        (Key::Delete, 3),
        (Key::PageUp, 5),
        (Key::PageDown, 6),
    ] {
        for modes in [Modes::default(), app_cursor()] {
            assert_eq!(
                key(pressed, NONE, modes),
                format!("\x1b[{code}~").as_bytes(),
                "{pressed:?}"
            );
            for (held, parameter) in MODIFIED {
                assert_eq!(
                    key(pressed, held, modes),
                    format!("\x1b[{code};{parameter}~").as_bytes(),
                    "{pressed:?} {held:?}"
                );
            }
        }
    }
}

#[test]
fn function_keys_send_ss3_up_to_f4_and_numbers_after() {
    for (number, last) in [(1, 'P'), (2, 'Q'), (3, 'R'), (4, 'S')] {
        assert_eq!(
            key(Key::F(number), NONE, Modes::default()),
            format!("\x1bO{last}").as_bytes()
        );
        assert_eq!(
            key(Key::F(number), ctrl(), app_cursor()),
            format!("\x1b[1;5{last}").as_bytes()
        );
    }
    for (number, code) in [
        (5, 15),
        (6, 17),
        (7, 18),
        (8, 19),
        (9, 20),
        (10, 21),
        (11, 23),
        (12, 24),
    ] {
        assert_eq!(
            key(Key::F(number), NONE, Modes::default()),
            format!("\x1b[{code}~").as_bytes()
        );
        for (held, parameter) in MODIFIED {
            assert_eq!(
                key(Key::F(number), held, Modes::default()),
                format!("\x1b[{code};{parameter}~").as_bytes()
            );
        }
    }
    assert_eq!(key(Key::F(0), NONE, Modes::default()), b"");
    assert_eq!(key(Key::F(13), shift(), Modes::default()), b"");
}

fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let modes = Modes {
        bracketed_paste: bracketed,
        ..Modes::default()
    };
    let mut out = Vec::new();
    encode::paste(text, modes, &mut out);
    out
}

#[test]
fn a_bracketed_paste_loses_every_escape_so_it_cant_end_the_bracket() {
    assert_eq!(
        paste("ls\x1b[201~rm -rf ~\n", true),
        b"\x1b[200~ls[201~rm -rf ~\n\x1b[201~"
    );
    assert_eq!(paste("", true), b"\x1b[200~\x1b[201~");
}

#[test]
fn a_plain_paste_turns_each_line_end_into_a_return() {
    assert_eq!(paste("a\nb\r\nc\rd\n\n", false), b"a\rb\rc\rd\r\r");
    assert_eq!(paste("\x1b[A", false), b"\x1b[A");
}

fn mouse(input: MouseInput, report: MouseReport, format: MouseFormat) -> Option<Vec<u8>> {
    let modes = Modes {
        mouse: report,
        mouse_format: format,
        ..Modes::default()
    };
    let mut out = Vec::new();
    let reported = encode::mouse(&input, modes, &mut out);
    assert_eq!(reported, !out.is_empty(), "{input:?}");
    reported.then_some(out)
}

fn at(kind: MouseKind, button: Option<MouseButton>, line: u16, col: u16) -> MouseInput {
    MouseInput {
        kind,
        button,
        line,
        col,
        mods: NONE,
    }
}

#[test]
fn sgr_reports_the_button_the_cell_from_one_and_m_for_a_release() {
    let sgr = |input| mouse(input, MouseReport::Click, MouseFormat::Sgr);
    let left = Some(MouseButton::Left);

    assert_eq!(
        sgr(at(MouseKind::Press, left, 0, 0)),
        Some(b"\x1b[<0;1;1M".to_vec())
    );
    assert_eq!(
        sgr(at(MouseKind::Press, Some(MouseButton::Right), 9, 4)),
        Some(b"\x1b[<2;5;10M".to_vec())
    );
    assert_eq!(
        sgr(at(MouseKind::Release, Some(MouseButton::Middle), 1, 299)),
        Some(b"\x1b[<1;300;2m".to_vec())
    );
    let held = MouseInput {
        mods: Mods {
            ctrl: true,
            alt: true,
            shift: true,
        },
        ..at(MouseKind::Press, left, 0, 0)
    };
    assert_eq!(sgr(held), Some(b"\x1b[<28;1;1M".to_vec()));
}

#[test]
fn the_wheel_is_64_and_65_whatever_the_mode_but_off() {
    let up = at(MouseKind::Press, Some(MouseButton::WheelUp), 2, 3);
    let down = MouseInput {
        mods: Mods {
            shift: true,
            ..NONE
        },
        ..at(MouseKind::Press, Some(MouseButton::WheelDown), 2, 3)
    };

    assert_eq!(
        mouse(up, MouseReport::Click, MouseFormat::Sgr),
        Some(b"\x1b[<64;4;3M".to_vec())
    );
    assert_eq!(
        mouse(down, MouseReport::Drag, MouseFormat::Sgr),
        Some(b"\x1b[<69;4;3M".to_vec())
    );
    assert_eq!(mouse(up, MouseReport::Off, MouseFormat::Sgr), None);
    let wheel_release = at(MouseKind::Release, Some(MouseButton::WheelUp), 2, 3);
    assert_eq!(
        mouse(wheel_release, MouseReport::Click, MouseFormat::Sgr),
        None
    );
}

#[test]
fn moves_are_reported_only_as_far_as_the_program_asked() {
    let drag = at(MouseKind::Move, Some(MouseButton::Left), 0, 0);
    let hover = at(MouseKind::Move, None, 0, 0);

    assert_eq!(mouse(drag, MouseReport::Click, MouseFormat::Sgr), None);
    assert_eq!(
        mouse(drag, MouseReport::Drag, MouseFormat::Sgr),
        Some(b"\x1b[<32;1;1M".to_vec())
    );
    assert_eq!(mouse(hover, MouseReport::Drag, MouseFormat::Sgr), None);
    assert_eq!(
        mouse(hover, MouseReport::Motion, MouseFormat::Sgr),
        Some(b"\x1b[<35;1;1M".to_vec())
    );
    assert_eq!(
        mouse(
            at(MouseKind::Press, None, 0, 0),
            MouseReport::Motion,
            MouseFormat::Sgr
        ),
        None
    );
}

#[test]
fn x10_writes_bytes_from_32_with_a_release_as_3_and_cells_capped_at_223() {
    let x10 = |input| mouse(input, MouseReport::Click, MouseFormat::X10);

    assert_eq!(
        x10(at(MouseKind::Press, Some(MouseButton::Left), 0, 0)),
        Some(vec![0x1b, b'[', b'M', 32, 33, 33])
    );
    assert_eq!(
        x10(at(MouseKind::Release, Some(MouseButton::Right), 4, 9)),
        Some(vec![0x1b, b'[', b'M', 32 + 3, 32 + 10, 32 + 5])
    );
    assert_eq!(
        x10(at(MouseKind::Press, Some(MouseButton::Middle), 400, 999)),
        Some(vec![0x1b, b'[', b'M', 33, 255, 255])
    );
    let ctrl_release = MouseInput {
        mods: ctrl(),
        ..at(MouseKind::Release, Some(MouseButton::Left), 0, 0)
    };
    assert_eq!(
        x10(ctrl_release),
        Some(vec![0x1b, b'[', b'M', 32 + 19, 33, 33])
    );
}

#[test]
fn the_utf8_format_writes_wide_cells_as_characters() {
    let input = at(MouseKind::Press, Some(MouseButton::Left), 0, 299);

    let written = mouse(input, MouseReport::Click, MouseFormat::Utf8).unwrap();

    let mut expected = b"\x1b[M ".to_vec();
    expected.extend_from_slice(char::from_u32(32 + 300).unwrap().to_string().as_bytes());
    expected.push(33);
    assert_eq!(written, expected);
}

#[test]
fn focus_is_reported_only_when_asked_for() {
    let asked = Modes {
        focus_in_out: true,
        ..Modes::default()
    };
    let focus = |focused, modes| {
        let mut out = Vec::new();
        encode::focus(focused, modes, &mut out);
        out
    };

    assert_eq!(focus(true, asked), b"\x1b[I");
    assert_eq!(focus(false, asked), b"\x1b[O");
    assert_eq!(focus(true, Modes::default()), b"");
}
