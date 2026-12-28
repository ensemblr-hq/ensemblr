//! The emulator fed bytes, no PTY: frames, damage, colours, the saved
//! scrollback, synchronized updates and the answers to the program.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, LinkSpan, Mods, Redactor, ScrollOp, Secret, SelectKind,
    SelectOp, Side, TermColor, Underline,
};

use crate::emulator::{Emulator, FALLBACK};
use crate::{Program, SpawnSpec};

fn emulator(cols: u16, rows: u16) -> Emulator {
    Emulator::new(
        GridSize { cols, rows },
        10_000_000,
        Redactor::none(),
        false,
        false,
    )
}

#[test]
fn a_spawn_specs_debug_form_omits_environment_values_and_history() {
    let secret = "spawn-debug-secret-sentinel";
    let spec = SpawnSpec {
        id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
        program: Program::Script {
            shell: PathBuf::from("/bin/sh"),
            command: "true".to_owned(),
        },
        cwd: PathBuf::from("/tmp"),
        env: vec![("API_KEY".into(), Some(secret.into()))],
        size: GridSize::DEFAULT,
        scrollback_bytes: 1_000_000,
        read_only: false,
        detect_port: false,
        history: Some(secret.as_bytes().to_vec()),
        redactor: Redactor::none(),
    };

    let debug = format!("{spec:?}");
    assert!(debug.contains("env_entries: 1"));
    assert!(!debug.contains(secret));
}

/// A watcher on `emu` that counts how often it is told to ask, its first
/// frame taken.
fn watcher(emu: &mut Emulator) -> (u64, Arc<AtomicUsize>) {
    let told = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&told);
    let slot = emu.watch(Arc::new(move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }));
    assert!(emu.take_frame(slot).is_some_and(|frame| frame.full));
    told.store(0, Ordering::Relaxed);
    (slot, told)
}

/// Each row's line and its runs' text, joined.
fn rows(frame: &Frame) -> Vec<(u16, String)> {
    frame
        .rows
        .iter()
        .map(|row| {
            (
                row.line,
                row.runs.iter().map(|run| run.text.as_str()).collect(),
            )
        })
        .collect()
}

#[test]
fn each_cell_keeps_the_colour_the_program_gave_it() {
    let mut emu = emulator(40, 5);
    let (slot, _) = watcher(&mut emu);

    emu.parse(b"\x1b[31mA\x1b[38;5;196mB\x1b[38;2;1;2;3mC\x1b[0mD\x1b[1;4;44mE");

    let frame = emu.take_frame(slot).unwrap();
    let runs = &frame.rows[0].runs;
    let fg: Vec<_> = runs
        .iter()
        .map(|run| (run.text.as_str(), run.style.fg))
        .collect();
    assert_eq!(
        fg,
        [
            ("A", TermColor::Ansi(1)),
            ("B", TermColor::Ansi(196)),
            ("C", TermColor::Rgb(1, 2, 3)),
            ("D", TermColor::Default),
            ("E", TermColor::Default),
        ]
    );
    let last = &runs[4].style;
    assert!(last.bold);
    assert_eq!(
        (last.underline, last.bg),
        (Underline::Single, TermColor::Ansi(4))
    );
}

#[test]
fn a_wide_glyph_is_a_run_of_its_own_and_its_spacer_is_skipped() {
    let mut emu = emulator(20, 3);
    let (slot, _) = watcher(&mut emu);

    emu.parse("a界b".as_bytes());

    let frame = emu.take_frame(slot).unwrap();
    let runs: Vec<_> = frame.rows[0]
        .runs
        .iter()
        .map(|run| (run.col, run.text.as_str(), run.wide))
        .collect();
    assert_eq!(runs, [(0, "a", false), (1, "界", true), (3, "b", false)]);
}

#[test]
fn inverse_swaps_the_colours_and_trailing_blanks_are_left_out() {
    let mut emu = emulator(20, 3);
    let (slot, _) = watcher(&mut emu);

    emu.parse(b"\x1b[7mX\x1b[0m    ");

    let frame = emu.take_frame(slot).unwrap();
    let [run] = frame.rows[0].runs.as_slice() else {
        panic!("{frame:?}");
    };
    let [r, g, b] = FALLBACK.bg;
    assert_eq!(run.style.fg, TermColor::Rgb(r, g, b));
    assert_eq!(run.text, "X");
}

#[test]
fn only_the_rows_that_changed_go_after_the_first_frame() {
    let mut emu = emulator(20, 10);
    let (slot, told) = watcher(&mut emu);

    emu.parse(b"\x1b[6;1Hx");

    assert!(told.load(Ordering::Relaxed) > 0);
    let frame = emu.take_frame(slot).unwrap();
    assert!(!frame.full);
    let lines: Vec<_> = frame.rows.iter().map(|row| row.line).collect();
    assert!(lines.contains(&5), "{lines:?}");
    assert!(lines.iter().all(|line| [0, 5].contains(line)), "{lines:?}");
    assert_eq!(emu.take_frame(slot), None);
}

#[test]
fn scrolling_output_redraws_the_whole_screen() {
    let mut emu = emulator(20, 5);
    let (slot, _) = watcher(&mut emu);

    for line in 0..12 {
        emu.parse(format!("line {line}\r\n").as_bytes());
    }

    let frame = emu.take_frame(slot).unwrap();
    assert!(frame.full);
    assert_eq!(rows(&frame)[0], (0, "line 8".to_owned()));
    assert_eq!(frame.scroll.history, 8);
}

#[test]
fn two_watchers_both_get_the_same_change() {
    let mut emu = emulator(20, 10);
    let (first, _) = watcher(&mut emu);
    let (second, _) = watcher(&mut emu);

    emu.parse(b"\x1b[5;1Hy");

    for slot in [first, second] {
        let frame = emu.take_frame(slot).unwrap();
        assert!(rows(&frame).contains(&(4, "y".to_owned())), "{frame:?}");
    }
}

#[test]
fn a_terminal_nobody_watches_never_reads_its_damage() {
    let mut emu = emulator(80, 24);

    for line in 0..200 {
        emu.parse(format!("\x1b[3{}mline {line}\r\n", line % 8).as_bytes());
    }

    assert_eq!(emu.damage_reads, 0);
    let (slot, _) = watcher(&mut emu);
    drop(emu.take_frame(slot));
    assert!(emu.damage_reads > 0);
}

#[test]
fn a_frame_over_its_budget_owes_the_rest_to_the_next() {
    let mut emu = emulator(1000, 60);
    let mut screen = Vec::new();
    for line in 0..60 {
        for column in 0..1000 {
            screen.extend_from_slice(
                format!("\x1b[3{}m{}", (line + column) % 8, column % 10).as_bytes(),
            );
        }
    }
    emu.parse(&screen);

    let slot = emu.watch(Arc::new(|| {}));
    let first = emu.take_frame(slot).unwrap();
    let second = emu.take_frame(slot).unwrap();

    assert!(first.full && !second.full);
    assert!(!first.rows.is_empty() && !second.rows.is_empty());
    let mut lines: Vec<_> = first
        .rows
        .iter()
        .chain(&second.rows)
        .map(|row| row.line)
        .collect();
    lines.sort_unstable();
    lines.dedup();
    assert_eq!(lines.len(), 60);
}

#[test]
fn an_osc_8_link_covers_its_cells() {
    let mut emu = emulator(40, 3);
    let (slot, _) = watcher(&mut emu);

    emu.parse(b"\x1b]8;;https://example.com/a\x1b\\link\x1b]8;;\x1b\\ rest");

    let frame = emu.take_frame(slot).unwrap();
    assert_eq!(
        frame.rows[0].links,
        [LinkSpan {
            start: 0,
            end: 4,
            url: "https://example.com/a".to_owned(),
        }]
    );
}

#[test]
fn saved_scrollback_comes_back_the_same_and_reflows() {
    let mut emu = emulator(20, 4);
    emu.parse(b"\x1b[31mred\x1b[0m plain\r\n");
    emu.parse(b"0123456789abcdefghijKLMNO\r\n");
    for line in 0..6 {
        emu.parse(format!("more {line}\r\n").as_bytes());
    }
    let saved = emu.history_ansi(usize::MAX);
    let before = emu.text(false, 100);

    let mut same = emulator(20, 4);
    same.preload(&saved);
    let mut narrow = emulator(8, 4);
    narrow.preload(&saved);

    assert_eq!(same.text(false, 100), before);
    assert_eq!(same.text(true, 100), emu.text(true, 100));
    assert_eq!(narrow.text(false, 100), before);
    assert!(
        before.starts_with("red plain\n0123456789abcdefghijKLMNO\nmore 0\n"),
        "{before}"
    );
}

#[test]
fn a_synchronized_update_is_held_until_it_ends_or_times_out() {
    let mut emu = emulator(20, 3);
    let (_, told) = watcher(&mut emu);

    let changed = emu.parse(b"\x1b[?2026hhello");
    assert_eq!(told.load(Ordering::Relaxed), 0);
    assert!(changed.sync.is_some());
    assert_eq!(emu.text(false, 3), "");
    emu.parse(b"\x1b[?2026l");
    assert!(told.load(Ordering::Relaxed) > 0);
    assert_eq!(emu.text(false, 3), "hello\n");

    told.store(0, Ordering::Relaxed);
    emu.parse(b"\x1b[?2026h late");
    assert_eq!(told.load(Ordering::Relaxed), 0);
    drop(emu.sync_due(Instant::now()));
    assert_eq!(told.load(Ordering::Relaxed), 0);
    drop(emu.sync_due(Instant::now() + Duration::from_millis(200)));
    assert!(told.load(Ordering::Relaxed) > 0);
    assert_eq!(emu.text(false, 3), "hello late\n");
}

#[test]
fn a_cursor_position_query_is_answered_through_the_writer() {
    let mut emu = emulator(20, 3);
    let (writer, written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);

    emu.parse(b"ab\x1b[6n");

    assert_eq!(written.try_recv().unwrap(), b"\x1b[1;3R");
}

#[test]
fn the_text_area_is_answered_in_pixels() {
    let mut emu = emulator(20, 3);
    let (writer, written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    emu.resize(
        GridSize { cols: 20, rows: 3 },
        CellPx {
            width: 8,
            height: 16,
        },
    );

    emu.parse(b"\x1b[14t");

    assert_eq!(written.try_recv().unwrap(), b"\x1b[4;48;160t");
}

#[test]
fn text_brings_a_scrolled_screen_back_to_the_bottom() {
    let mut emu = emulator(20, 5);
    for line in 0..30 {
        emu.parse(format!("{line}\r\n").as_bytes());
    }
    emu.scroll(ScrollOp::Lines(5));
    assert_eq!(emu.term.grid().display_offset(), 5);
    let mut out = Vec::new();

    emu.encode(Input::Text("a".to_owned()), &mut out);

    assert_eq!(out, b"a");
    assert_eq!(emu.term.grid().display_offset(), 0);
}

#[test]
fn the_wheel_scrolls_the_history_when_no_program_asked_for_it() {
    let mut emu = emulator(20, 5);
    for line in 0..30 {
        emu.parse(format!("{line}\r\n").as_bytes());
    }
    let mut out = Vec::new();

    emu.wheel(3, (0, 0), Mods::default(), &mut out);

    assert_eq!(out, b"");
    assert_eq!(emu.term.grid().display_offset(), 3);
}

#[test]
fn a_selection_is_copied_from_the_grid() {
    let mut emu = emulator(20, 3);
    emu.parse(b"hello world");

    emu.select(SelectOp::Start {
        line: 0,
        col: 0,
        side: Side::Left,
        kind: SelectKind::Simple,
    });
    emu.select(SelectOp::Update {
        line: 0,
        col: 4,
        side: Side::Right,
    });

    assert_eq!(emu.copy().as_deref(), Some("hello"));
    emu.select(SelectOp::Clear);
    assert_eq!(emu.copy(), None);
}

#[test]
fn a_selection_shows_in_the_frame() {
    let mut emu = emulator(20, 3);
    let (slot, _) = watcher(&mut emu);
    emu.parse(b"hello world");
    drop(emu.take_frame(slot));

    emu.select(SelectOp::All);

    let frame = emu.take_frame(slot).unwrap();
    assert!(
        frame
            .selection
            .is_some_and(|selection| selection.start.0 <= 0)
    );
}

#[test]
fn a_scripts_password_prompt_is_answered_once_and_its_echo_masked() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);

    let changed = emu.feed(b"[sudo] password for me: ");

    assert_eq!(
        changed.prompt,
        Some(Some("[sudo] password for me:".to_owned()))
    );
    assert!(emu.answer(&Secret::new("hunter2".to_owned())));
    assert_eq!(written.try_recv().unwrap(), b"hunter2\r");
    assert!(!emu.answer(&Secret::new("again".to_owned())));
    emu.feed(b"hunter2\r\n");
    assert!(!emu.text(false, 5).contains("hunter2"));
    assert_eq!(emu.feed(b"done\r\n").prompt, None);
}

#[test]
fn an_extreme_scroll_while_scrolled_back_clamps_instead_of_overflowing() {
    use alacritty_terminal::grid::Dimensions;

    let mut emu = emulator(20, 5);
    emu.feed("line\r\n".repeat(50).as_bytes());
    emu.scroll(ScrollOp::Lines(1));
    emu.scroll(ScrollOp::Lines(i32::MAX));
    let top = emu.term.grid().display_offset();
    assert_eq!(top, emu.term.grid().history_size());
    emu.scroll(ScrollOp::Lines(i32::MIN));
    assert_eq!(emu.term.grid().display_offset(), 0);
    emu.scroll(ScrollOp::Lines(1));
    emu.scroll(ScrollOp::Pages(i32::MAX));
    assert_eq!(emu.term.grid().display_offset(), top);
}

#[test]
fn input_over_the_writers_byte_budget_is_refused_as_busy() {
    let mut emu = emulator(20, 5);
    let (writer, _undrained) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    let paste = || vec![b'x'; ensemblr_core::terminal::MAX_PASTE];

    assert_eq!(crate::send(&emu, paste(), crate::WRITER_BYTES), Ok(()));
    assert_eq!(crate::send(&emu, paste(), crate::WRITER_BYTES), Ok(()));
    assert_eq!(
        crate::send(&emu, vec![b'x'], crate::WRITER_BYTES),
        Err(crate::InputError::Busy)
    );
    assert_eq!(emu.queued.load(Ordering::Relaxed), 2 * paste().len());
}

#[test]
fn the_terminals_own_answers_count_in_the_writers_bytes() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, _undrained) = mpsc::sync_channel(4);
    emu.writer = Some(writer);

    emu.parse(b"\x1b[6n");
    let reply = emu.queued.load(Ordering::Relaxed);
    assert_eq!(reply, b"\x1b[1;1R".len());
    emu.feed(b"Password: ");
    assert!(emu.answer(&Secret::new("pw".to_owned())));

    assert_eq!(emu.queued.load(Ordering::Relaxed), reply + b"pw\r".len());
}

#[test]
fn a_retry_prompt_printed_with_the_rejection_is_shown_again() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, _written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    emu.feed(b"Passphrase: ");
    assert!(emu.answer(&Secret::new("wrong".to_owned())));

    let changed = emu.feed(b"\r\nBad passphrase.\r\nPassphrase: ");

    assert_eq!(changed.prompt, Some(Some("Passphrase:".to_owned())));
}

#[test]
fn a_newline_inside_a_title_leaves_the_answered_prompt_answered() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, _written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    emu.feed(b"Passphrase: ");
    assert!(emu.answer(&Secret::new("pw".to_owned())));

    let changed = emu.feed(b"\x1b]0;checking\nkey\x07");

    assert_eq!(changed.prompt, None);
}

#[test]
fn a_newline_a_synchronized_update_holds_leaves_the_answered_prompt_answered() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, _written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    emu.feed(b"Passphrase: ");
    assert!(emu.answer(&Secret::new("pw".to_owned())));
    emu.feed(b"\x1b[?2026h");

    let changed = emu.feed(b"\r\n");

    assert_eq!(changed.prompt, None);
    assert_eq!(
        emu.feed(b"\x1b[?2026lPassphrase: ").prompt,
        Some(Some("Passphrase:".to_owned()))
    );
}

#[test]
fn saved_scrollback_over_its_limit_drops_a_wrapped_line_whole() {
    let mut emu = emulator(20, 4);
    emu.parse(format!("{}\r\n{}\r\n", "a".repeat(30), "b".repeat(30)).as_bytes());
    let whole = emu.history_ansi(usize::MAX);

    let cut = emu.history_ansi(whole.len() - 1);

    assert_eq!(cut, format!("{}\r\n", "b".repeat(30)).as_bytes());
}

/// The most zero-width characters any cell of the screen holds.
fn most_marks(emu: &Emulator) -> usize {
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::index::{Column, Line, Point};

    let grid = emu.term.grid();
    (0..grid.screen_lines())
        .flat_map(|line| (0..grid.columns()).map(move |column| (line, column)))
        .map(|(line, column)| {
            let cell = &grid[Point::new(Line(i32::try_from(line).unwrap()), Column(column))];
            cell.zerowidth().map_or(0, <[char]>::len)
        })
        .max()
        .unwrap_or_default()
}

#[test]
fn marks_the_parser_repeats_are_capped_in_the_cell() {
    let mut emu = emulator(20, 5);

    // The longest repeat the string cap lets through; a longer one is dropped.
    emu.feed("e\u{301}\x1b[1000b".repeat(4).as_bytes());

    assert_eq!(most_marks(&emu), crate::handler::MAX_ZERO_WIDTH);
}

#[test]
fn marks_after_wide_glyphs_dropped_at_the_margin_are_capped_in_the_cell() {
    let mut emu = emulator(20, 5);
    emu.feed(b"\x1b[?7l\x1b[1;20H");

    emu.feed(
        format!("\u{5b57}{}", "\u{301}".repeat(32))
            .repeat(100)
            .as_bytes(),
    );

    assert!(most_marks(&emu) <= crate::handler::MAX_ZERO_WIDTH);
}

#[test]
fn a_title_keeps_its_combining_marks() {
    let mut emu = emulator(20, 3);

    let changed = emu.parse("\x1b]0;Cafe\u{301}\x07".as_bytes());

    assert_eq!(changed.title, Some(Some("Cafe\u{301}".to_owned())));
}

#[test]
fn an_answer_over_the_paste_limit_is_refused_unsent() {
    let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);
    let (writer, _written) = mpsc::sync_channel(4);
    emu.writer = Some(writer);
    emu.feed(b"Password: ");

    let huge = "x".repeat(ensemblr_core::terminal::MAX_PASTE + 1);

    assert!(!emu.answer(&Secret::new(huge)));
    assert_eq!(emu.queued.load(Ordering::Relaxed), 0);
}

#[test]
fn a_change_of_cell_pixels_alone_counts_as_a_resize() {
    let mut emu = emulator(20, 5);
    let size = GridSize { cols: 20, rows: 5 };
    let cell = CellPx {
        width: 8,
        height: 16,
    };

    assert!(emu.resize(size, cell));
    assert!(!emu.resize(size, cell));
}

#[test]
fn marks_sent_after_moving_the_cursor_back_never_pile_on_one_cell() {
    let mut emu = emulator(20, 5);
    let pass = format!("\x1b[1;10He\x1b[2;2H{}", "\u{301}".repeat(32));
    emu.feed(pass.repeat(100).as_bytes());
    assert!(most_marks(&emu) <= crate::handler::MAX_ZERO_WIDTH);
}

#[test]
fn zero_width_characters_after_one_base_are_capped_in_the_cell() {
    use alacritty_terminal::index::{Column, Line, Point};

    let mut emu = emulator(20, 5);
    emu.feed(format!("e{}", "\u{301}".repeat(10_000)).as_bytes());
    let cell = &emu.term.grid()[Point::new(Line(0), Column(0))];
    let marks = cell.zerowidth().map_or(0, <[char]>::len);
    assert!(marks > 0 && marks <= 32, "{marks}");
}

#[test]
fn saved_scrollback_over_its_limit_keeps_the_newest_whole_lines() {
    let mut emu = emulator(20, 4);
    for line in 0..10 {
        emu.parse(format!("\x1b[31mline {line}\x1b[0m\r\n").as_bytes());
    }
    let whole = emu.history_ansi(usize::MAX);

    let cut = emu.history_ansi(whole.len() / 2);

    assert!(cut.len() <= whole.len() / 2);
    assert!(whole.ends_with(&cut));
    let mut restored = emulator(20, 4);
    restored.preload(&cut);
    let text = restored.text(false, 100);
    assert!(text.starts_with("line "), "{text}");
    assert!(text.trim_end().ends_with("line 9"), "{text}");
    assert!(!text.contains("line 0"), "{text}");
}

/// Opens a shell with a near-zero submission grace and a poller held out of the test.
fn submission_shell() -> (tempfile::TempDir, crate::Terminal) {
    let top = tempfile::tempdir().unwrap();
    let spec = SpawnSpec {
        id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
        program: Program::LoginShell {
            shell: "/bin/sh".into(),
        },
        cwd: top.path().to_owned(),
        env: Vec::new(),
        size: GridSize::DEFAULT,
        scrollback_bytes: 100_000,
        read_only: false,
        detect_port: false,
        history: None,
        redactor: Redactor::none(),
    };
    let terminal = crate::Terminal::spawn_with_timing(
        spec,
        Arc::new(|_, _| {}),
        Duration::from_nanos(1),
        Duration::from_secs(60),
    )
    .unwrap();
    (top, terminal)
}

/// How long a test waits for a shell's event before it counts as hung.
const PATIENCE: Duration = Duration::from_secs(20);

/// Waits for the terminal's `ready` event, failing after [`PATIENCE`].
fn submission_event(ready: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !ready() {
        assert!(Instant::now() < deadline, "terminal event did not arrive");
        std::thread::yield_now();
    }
}

/// A line outlives its original deadline while a job runs, then gets one shell grace.
#[test]
fn a_job_submission_gets_its_grace_at_handoff_even_before_the_poller() {
    let (top, terminal) = submission_shell();
    terminal
        .input(Input::Text(
            "mkfifo gate; sh -c 'echo ready; read line; echo consumed; cat gate >/dev/null'\r"
                .to_owned(),
        ))
        .unwrap();
    submission_event(|| {
        terminal
            .text(false, 10)
            .lines()
            .any(|line| line.trim() == "ready")
            && terminal.has_foreground_job()
    });
    terminal.input(Input::Text("pending\r".to_owned())).unwrap();
    submission_event(|| {
        terminal
            .text(false, 10)
            .lines()
            .any(|line| line.trim() == "consumed")
    });
    assert!(terminal.has_foreground_job());
    terminal
        .inner
        .submitted_line_limit
        .store(5_000_000_000, Ordering::Relaxed);
    std::fs::write(top.path().join("gate"), "release\n").unwrap();
    submission_event(|| !terminal.has_foreground_job());
    assert!(
        terminal.has_restart_work(),
        "the expired submission was lost before the next poll"
    );
    terminal.inner.submitted_until.store(1, Ordering::Relaxed);
    assert!(
        !terminal.has_restart_work(),
        "the grace must not restart on every observation"
    );
    terminal.stop(crate::StopHow::Hangup);
    assert!(terminal.wait(PATIENCE));
}

/// A line submitted to the shell itself still expires on its own deadline.
#[test]
fn a_shell_submission_still_uses_its_original_grace() {
    let (_top, terminal) = submission_shell();
    terminal
        .input(Input::Text("echo shell-ready\r".to_owned()))
        .unwrap();
    submission_event(|| {
        terminal
            .text(false, 10)
            .lines()
            .any(|line| line.trim() == "shell-ready")
    });
    assert!(!terminal.has_foreground_job());
    assert!(!terminal.has_restart_work());
    terminal.stop(crate::StopHow::Hangup);
    assert!(terminal.wait(PATIENCE));
}
