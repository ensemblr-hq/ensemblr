use ensemblr_core::terminal::{
    Frame, GridSize, Key, LinkSpan, Modes, Mods, Row, Run, ScrollView, SelectionView, Side, Style,
};
use gpui::Keystroke;

use super::{Screen, cell_at, grid_size, is_app_chord, is_printable, key_from_gpui};

fn row(line: u16, text: &str) -> Row {
    Row {
        line,
        runs: vec![Run {
            col: 0,
            text: text.to_owned(),
            ..Run::default()
        }],
        links: Vec::new(),
    }
}

fn frame(cols: u16, rows: u16, full: bool, lines: Vec<Row>) -> Frame {
    Frame {
        size: GridSize { cols, rows },
        full,
        rows: lines,
        cursor: None,
        selection: None,
        scroll: ScrollView::default(),
        modes: Modes::default(),
    }
}

fn texts(screen: &Screen) -> Vec<String> {
    screen.lines().iter().map(super::Line::text).collect()
}

#[test]
fn a_partial_frame_changes_only_the_rows_it_lists() {
    let mut screen = Screen::new(frame(
        20,
        3,
        true,
        vec![row(0, "one"), row(1, "two"), row(2, "three")],
    ));
    screen.apply(frame(20, 3, false, vec![row(1, "deux")]));
    assert_eq!(texts(&screen), ["one", "deux", "three"]);

    // A full frame blanks every row it doesn't list.
    screen.apply(frame(20, 3, true, vec![row(2, "drei")]));
    assert_eq!(texts(&screen), ["", "", "drei"]);
}

#[test]
fn a_smaller_grid_drops_the_rows_below_it_and_a_larger_one_adds_blanks() {
    let mut screen = Screen::new(frame(
        20,
        3,
        true,
        vec![row(0, "one"), row(1, "two"), row(2, "three")],
    ));
    screen.apply(frame(20, 2, false, Vec::new()));
    assert_eq!(texts(&screen), ["one", "two"]);
    screen.apply(frame(20, 4, false, vec![row(3, "four")]));
    assert_eq!(texts(&screen), ["one", "two", "", "four"]);
    assert_eq!(screen.size(), GridSize { cols: 20, rows: 4 });
}

#[test]
fn a_row_listed_past_the_grid_is_ignored() {
    let screen = Screen::new(frame(20, 2, true, vec![row(5, "lost")]));
    assert_eq!(texts(&screen), ["", ""]);
}

#[test]
fn a_wide_glyph_covers_two_cells_and_a_combining_mark_none() {
    let screen = Screen::new(frame(
        20,
        1,
        true,
        vec![Row {
            line: 0,
            runs: vec![
                Run {
                    col: 0,
                    text: "e\u{301}x".into(),
                    ..Run::default()
                },
                Run {
                    col: 2,
                    text: "\u{65e5}".into(),
                    wide: true,
                    ..Run::default()
                },
            ],
            links: Vec::new(),
        }],
    ));
    let widths: Vec<u16> = screen.lines()[0].runs.iter().map(|run| run.width).collect();
    assert_eq!(widths, [2, 2]);
}

fn selected(start: (i32, u16), end: (i32, u16), block: bool) -> Vec<(u16, u16, u16)> {
    let mut screen = Screen::new(frame(10, 4, true, Vec::new()));
    screen.apply(Frame {
        selection: Some(SelectionView { start, end, block }),
        ..frame(10, 4, false, Vec::new())
    });
    screen.selection_spans()
}

#[test]
fn a_selection_is_clipped_to_the_screen() {
    // From above the screen to below it: every line, whole.
    assert_eq!(
        selected((-5, 3), (9, 2), false),
        [(0, 0, 10), (1, 0, 10), (2, 0, 10), (3, 0, 10)]
    );
    // Within a line, its last cell included; backwards is the same.
    assert_eq!(selected((1, 6), (1, 2), false), [(1, 2, 7)]);
    // Across lines: from the start column, to the end column.
    assert_eq!(selected((1, 8), (2, 1), false), [(1, 8, 10), (2, 0, 2)]);
    // A block keeps its columns on every line.
    assert_eq!(
        selected((0, 7), (2, 3), true),
        [(0, 3, 8), (1, 3, 8), (2, 3, 8)]
    );
    // Wholly off screen: nothing.
    assert_eq!(selected((-9, 0), (-2, 4), false), Vec::new());
}

#[test]
fn a_link_is_found_by_its_cells() {
    let screen = Screen::new(frame(
        40,
        1,
        true,
        vec![Row {
            line: 0,
            runs: vec![Run {
                col: 0,
                text: "see http://localhost:3000".into(),
                style: Style::default(),
                wide: false,
            }],
            links: vec![LinkSpan {
                start: 4,
                end: 25,
                url: "http://localhost:3000".into(),
            }],
        }],
    ));
    assert_eq!(
        screen.link_at(0, 4).map(|link| link.url.as_str()),
        Some("http://localhost:3000")
    );
    assert!(screen.link_at(0, 3).is_none());
    assert!(screen.link_at(0, 25).is_none());
    assert!(screen.link_at(7, 4).is_none());
}

#[test]
fn a_box_holds_whole_cells_within_the_daemons_bounds() {
    assert_eq!(
        grid_size(720., 160., 7.2, 16.),
        GridSize {
            cols: 100,
            rows: 10
        }
    );
    assert_eq!(grid_size(5., 5., 7.2, 16.), GridSize { cols: 2, rows: 2 });
    assert_eq!(
        grid_size(f32::INFINITY, 1e9, 7.2, 16.),
        GridSize {
            cols: 2,
            rows: GridSize::MAX_ROWS
        }
    );
    assert_eq!(grid_size(100., 100., 0., 0.), GridSize { cols: 2, rows: 2 });
}

#[test]
fn a_point_names_its_cell_and_its_half() {
    let size = GridSize { cols: 80, rows: 24 };
    assert_eq!(cell_at(0., 0., 8., 16., size), (0, 0, Side::Left));
    assert_eq!(cell_at(13., 17., 8., 16., size), (1, 1, Side::Right));
    // Past the grid's edges, the nearest cell.
    assert_eq!(cell_at(-4., 9000., 8., 16., size), (23, 0, Side::Left));
    assert_eq!(cell_at(9000., 0., 8., 16., size).1, 79);
}

fn keystroke(chord: &'static str) -> Keystroke {
    Keystroke::parse(chord).unwrap()
}

#[test]
fn keys_become_terminal_keys_with_their_modifiers() {
    let none = Mods::default();
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    let table = [
        ("enter", Some((Key::Enter, none))),
        (
            "shift-tab",
            Some((
                Key::Tab,
                Mods {
                    shift: true,
                    ..none
                },
            )),
        ),
        ("backspace", Some((Key::Backspace, none))),
        ("ctrl-backspace", Some((Key::Backspace, ctrl))),
        ("escape", Some((Key::Escape, none))),
        ("up", Some((Key::Up, none))),
        ("alt-left", Some((Key::Left, Mods { alt: true, ..none }))),
        ("home", Some((Key::Home, none))),
        ("end", Some((Key::End, none))),
        ("pageup", Some((Key::PageUp, none))),
        ("pagedown", Some((Key::PageDown, none))),
        ("insert", Some((Key::Insert, none))),
        ("delete", Some((Key::Delete, none))),
        ("f1", Some((Key::F(1), none))),
        ("f12", Some((Key::F(12), none))),
        ("f13", None),
        ("ctrl-c", Some((Key::Char('c'), ctrl))),
        ("ctrl-r", Some((Key::Char('r'), ctrl))),
        ("ctrl-space", Some((Key::Char(' '), ctrl))),
        ("ctrl-[", Some((Key::Char('['), ctrl))),
        ("cmd-c", None),
    ];
    for (chord, expected) in table {
        assert_eq!(key_from_gpui(&keystroke(chord)), expected, "{chord}");
    }
    // Alt with a letter sends what the layout typed.
    let typed = Keystroke::parse("alt-shift-b->B").unwrap();
    assert_eq!(
        key_from_gpui(&typed),
        Some((
            Key::Char('B'),
            Mods {
                alt: true,
                shift: true,
                ctrl: false
            }
        ))
    );
}

#[test]
fn plain_text_goes_through_the_input_handler() {
    let printable = |chord: &'static str, mac: bool| is_printable(&keystroke(chord), mac);
    assert!(printable("a->a", false));
    assert!(printable("shift-a->A", false));
    assert!(printable("space-> ", false));
    // macOS's Option composes; Linux's Alt is Meta.
    assert!(printable("alt-b->∫", true));
    assert!(!printable("alt-b->b", false));
    assert!(!printable("ctrl-c", false));
    assert!(!printable("cmd-c", true));
    assert!(!printable("enter", false));
    assert!(!printable("escape", false));
}

#[test]
fn the_apps_chords_pass_a_focused_terminal_by() {
    // macOS: anything with the command key.
    assert!(is_app_chord(&keystroke("cmd-r"), true));
    assert!(is_app_chord(&keystroke("cmd-shift-a"), true));
    assert!(!is_app_chord(&keystroke("ctrl-r"), true));
    assert!(!is_app_chord(&keystroke("ctrl-shift-r"), true));
    // Linux: Control and Shift with a letter, and the super key.
    assert!(is_app_chord(&keystroke("ctrl-shift-r"), false));
    assert!(is_app_chord(&keystroke("ctrl-shift-c"), false));
    assert!(is_app_chord(&keystroke("super-l"), false));
    assert!(!is_app_chord(&keystroke("ctrl-r"), false));
    assert!(!is_app_chord(&keystroke("ctrl-b"), false));
    assert!(!is_app_chord(&keystroke("ctrl-shift-up"), false));
    assert!(!is_app_chord(&keystroke("alt-shift-f"), false));
}

#[test]
fn a_mark_takes_no_cell_in_any_script() {
    let thai_hebrew_arabic = "\u{e01}\u{e31}\u{5d1}\u{5b0}\u{628}\u{64e}";
    let screen = Screen::new(frame(20, 1, true, vec![row(0, thai_hebrew_arabic)]));
    assert_eq!(screen.lines()[0].runs[0].width, 3);
}

#[test]
fn the_glyph_in_a_cell_keeps_its_marks_and_counts_none_of_them() {
    let text = "e\u{301}ab";
    assert_eq!(super::glyph_at(text, 0), Some("e\u{301}"));
    assert_eq!(super::glyph_at(text, 1), Some("a"));
    assert_eq!(super::glyph_at(text, 2), Some("b"));
    assert_eq!(super::glyph_at(text, 3), None);
}
