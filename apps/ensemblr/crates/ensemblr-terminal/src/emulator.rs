//! The grid one terminal draws into: `alacritty_terminal`'s `Term`, fed by
//! its parser after the redactor, the detectors that read it, and what the
//! user's input becomes against its modes. No I/O: the PTY's threads feed
//! it and take what it answers, so the tests feed it bytes.

use std::mem;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side as GridSide};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::COUNT;
use alacritty_terminal::term::{Config, Osc52, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};
use ensemblr_core::terminal::{
    CellPx, GridSize, Input, Key, MAX_PASTE, Modes, Mods, MouseButton, MouseFormat, MouseInput,
    MouseKind, MouseReport, Palette, Redactor, ScrollOp, Secret, SelectKind, SelectOp, Side,
    encode, prompt,
};

use crate::frames::Slot;
use crate::handler::CappedTerm;
use crate::listen::Listen;
use crate::lock;
use crate::strings::StringCap;

/// The most text a copy returns; a bigger selection copies nothing.
const MAX_COPY: usize = 8 * 1024 * 1024;
/// The longest title kept, in characters.
const MAX_TITLE: usize = 80;
/// The fewest and the most lines of scrollback, whatever the setting.
const HISTORY_LINES: (usize, usize) = (100, 1_000_000);

/// The colours a terminal answers in before any client said its own: a
/// plain dark scheme.
pub(crate) const FALLBACK: Palette = Palette {
    dark: true,
    fg: [0xd8, 0xd6, 0xd2],
    bg: [0x24, 0x23, 0x21],
    cursor: [0xd8, 0xd6, 0xd2],
    ansi: [
        [0x00, 0x00, 0x00],
        [0xcd, 0x31, 0x31],
        [0x0d, 0xbc, 0x79],
        [0xe5, 0xe5, 0x10],
        [0x24, 0x72, 0xc8],
        [0xbc, 0x3f, 0xbc],
        [0x11, 0xa8, 0xcd],
        [0xe5, 0xe5, 0xe5],
        [0x66, 0x66, 0x66],
        [0xf1, 0x4c, 0x4c],
        [0x23, 0xd1, 0x8b],
        [0xf5, 0xf5, 0x43],
        [0x3b, 0x8e, 0xea],
        [0xd6, 0x70, 0xd6],
        [0x29, 0xb8, 0xdb],
        [0xff, 0xff, 0xff],
    ],
};

/// Where the grid's events wait until the parser returns.
#[derive(Clone, Default)]
pub(crate) struct Listener(Arc<Mutex<Vec<Event>>>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        lock(&self.0).push(event);
    }
}

/// The grid's size, as alacritty measures it.
struct Dims(GridSize);

impl Dimensions for Dims {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.0.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.0.cols)
    }
}

/// What a step changed of the terminal's status, and when its parser's
/// synchronized update times out, if that moved.
#[derive(Debug, Default)]
#[expect(
    clippy::option_option,
    reason = "the outer option says whether it changed, the inner what to, nothing included"
)]
pub(crate) struct Changed {
    /// The program set a title, or reset it.
    pub(crate) title: Option<Option<String>>,
    /// A password prompt appeared or went.
    pub(crate) prompt: Option<Option<String>>,
    /// The run script printed the address it listens on.
    pub(crate) port: Option<u16>,
    /// A synchronized update now ends at the latest then.
    pub(crate) sync: Option<Instant>,
}

/// One terminal's grid and everything that reads or changes it.
pub(crate) struct Emulator {
    parser: Processor<StdSyncHandler>,
    pub(crate) term: Term<Listener>,
    events: Listener,
    pub(crate) size: GridSize,
    cell: CellPx,
    pub(crate) palette: Option<Palette>,
    scrollback_bytes: usize,
    redactor: Redactor,
    /// The redactor's output, reused.
    clean: Vec<u8>,
    /// Whether the password prompt detector runs: a script's terminal.
    prompts: bool,
    /// The run script's address detector, until its first hit.
    port: Option<Listen>,
    /// The prompt shown now.
    pub(crate) prompt: Option<String>,
    /// The cursor line a prompt was answered on: not a prompt again.
    answered: Option<String>,
    /// Where input and answers go; gone once the process has ended.
    pub(crate) writer: Option<SyncSender<Vec<u8>>>,
    /// Bytes sent to the writer and not yet written: input and answers.
    pub(crate) queued: Arc<AtomicUsize>,
    /// Caps the strings the parser buffers.
    strings: StringCap,
    /// Scratch for what the cap copies.
    capped: Vec<u8>,
    /// The parser ran a line feed since the last step.
    line_fed: bool,
    pub(crate) slots: Vec<Slot>,
    pub(crate) next_slot: u64,
    /// The synchronized update's end the timer was last told of.
    armed: Option<Instant>,
    /// Something changed since the damage was last folded; alacritty
    /// always counts the cursor's row as damaged, so it is folded only
    /// then.
    pub(crate) touched: bool,
    /// How many times the grid's damage was read, for the hidden-path test.
    #[cfg(test)]
    pub(crate) damage_reads: usize,
}

impl Emulator {
    /// An empty grid of `size` keeping `scrollback_bytes` of history;
    /// `prompts` and `port` turn the script detectors on.
    pub(crate) fn new(
        size: GridSize,
        scrollback_bytes: usize,
        redactor: Redactor,
        prompts: bool,
        port: bool,
    ) -> Self {
        let events = Listener::default();
        let config = config(history_lines(scrollback_bytes, size.cols));
        Self {
            parser: Processor::new(),
            term: Term::new(config, &Dims(size), events.clone()),
            events,
            size,
            cell: CellPx::default(),
            palette: None,
            scrollback_bytes,
            redactor,
            clean: Vec::new(),
            prompts,
            port: port.then(Listen::default),
            prompt: None,
            answered: None,
            writer: None,
            queued: Arc::default(),
            strings: StringCap::new(),
            capped: Vec::new(),
            line_fed: false,
            slots: Vec::new(),
            next_slot: 0,
            armed: None,
            touched: false,
            #[cfg(test)]
            damage_reads: 0,
        }
    }

    /// Feeds saved scrollback before the program's first output: parsed,
    /// with nothing answered and nothing detected.
    pub(crate) fn preload(&mut self, history: &[u8]) {
        let port = self.port.take();
        self.advance(history);
        self.stop_sync();
        self.port = port;
        lock(&self.events.0).clear();
        self.line_fed = false;
    }

    /// Feeds what the program wrote: redacted, then [`Self::parse`]d. With
    /// nothing to redact the bytes go through as they are.
    pub(crate) fn feed(&mut self, bytes: &[u8]) -> Changed {
        if self.redactor.is_empty() {
            return self.parse(bytes);
        }
        let mut clean = mem::take(&mut self.clean);
        clean.clear();
        self.redactor.apply(bytes, &mut clean);
        let changed = self.parse(&clean);
        self.clean = clean;
        changed
    }

    /// Parses output the redactor has seen: detected, answered, and told
    /// to the watchers unless a synchronized update holds it all back, since
    /// one shows nothing until it ends.
    pub(crate) fn parse(&mut self, input: &[u8]) -> Changed {
        let mut changed = Changed::default();
        self.advance(input);
        let parsed = self.parser.sync_timeout().sync_timeout().is_none();
        self.after_parse(parsed, &mut changed);
        changed
    }

    /// Every byte the parser sees passes the string cap first, and it
    /// writes through [`CappedTerm`].
    fn advance(&mut self, input: &[u8]) {
        let mut capped = mem::take(&mut self.capped);
        let mut term = CappedTerm {
            term: &mut self.term,
            line_fed: &mut self.line_fed,
            listen: self.port.as_mut(),
        };
        self.parser
            .advance(&mut term, self.strings.apply(input, &mut capped));
        self.capped = capped;
    }

    /// Runs what a synchronized update holds back.
    fn stop_sync(&mut self) {
        self.parser.stop_sync(&mut CappedTerm {
            term: &mut self.term,
            line_fed: &mut self.line_fed,
            listen: self.port.as_mut(),
        });
    }

    /// The output has ended: what the redactor held back goes in.
    pub(crate) fn finish(&mut self) -> Changed {
        let mut changed = Changed::default();
        if !self.redactor.is_empty() {
            let mut held = Vec::new();
            self.redactor.flush(&mut held);
            self.advance(&held);
        }
        self.stop_sync();
        self.after_parse(true, &mut changed);
        changed
    }

    /// Ends a synchronized update whose time is up by `now`.
    pub(crate) fn sync_due(&mut self, now: Instant) -> Changed {
        let mut changed = Changed::default();
        if self
            .parser
            .sync_timeout()
            .sync_timeout()
            .is_some_and(|deadline| deadline <= now)
        {
            self.stop_sync();
            self.after_parse(true, &mut changed);
        }
        changed
    }

    /// Folds what the parser just ran into `changed`: the program's
    /// answers and title, the first listening port, the password prompt,
    /// the synchronized update's end, and the damage when `parsed`.
    ///
    /// A line feed the parser ran moved past the answered prompt's line:
    /// the same prompt on the cursor line now is a new one, as a retry
    /// printed in the same read is. One a synchronized update still holds,
    /// or one inside a title, moves nothing yet.
    fn after_parse(&mut self, parsed: bool, changed: &mut Changed) {
        if mem::take(&mut self.line_fed) {
            self.answered = None;
        }
        self.drain_events(changed);
        if let Some(port) = self.port.as_mut().and_then(Listen::port) {
            changed.port = Some(port);
            self.port = None;
        }
        if self.prompts {
            changed.prompt = self.detect_prompt();
        }
        let deadline = self.parser.sync_timeout().sync_timeout();
        if deadline != self.armed {
            self.armed = deadline;
            changed.sync = deadline;
        }
        if parsed {
            self.dirty();
        }
    }

    /// Answers what the program asked and keeps its title.
    fn drain_events(&mut self, changed: &mut Changed) {
        let events = mem::take(&mut *lock(&self.events.0));
        for event in events {
            match event {
                Event::PtyWrite(text) => self.reply(text.into_bytes()),
                Event::Title(title) => changed.title = Some(clean_title(&title)),
                Event::ResetTitle => changed.title = Some(None),
                Event::ColorRequest(index, format) => {
                    let color = self.color_answer(index);
                    self.reply(format(color).into_bytes());
                }
                Event::TextAreaSizeRequest(format) => {
                    let size = WindowSize {
                        num_lines: self.size.rows,
                        num_cols: self.size.cols,
                        cell_width: self.cell.width,
                        cell_height: self.cell.height,
                    };
                    self.reply(format(size).into_bytes());
                }
                // OSC 52 is off; the rest is a GUI's business.
                _ => {}
            }
        }
    }

    fn reply(&self, bytes: Vec<u8>) {
        if self.writer.is_some() && crate::send(self, bytes, usize::MAX).is_err() {
            tracing::debug!("a terminal's answer to its program was dropped");
        }
    }

    /// The colour `index` (0–255, then the named ones) the program asked
    /// for: its own if it set one, else the client's palette.
    fn color_answer(&self, index: usize) -> Rgb {
        if let Some(own) = (index < COUNT).then(|| self.term.colors()[index]).flatten() {
            return own;
        }
        let palette = self.palette.unwrap_or(FALLBACK);
        let [r, g, b] = palette_color(&palette, index);
        Rgb { r, g, b }
    }

    /// The prompt on the cursor line, when it differs from the one shown.
    #[expect(
        clippy::option_option,
        reason = "the outer option says whether it changed, the inner what to"
    )]
    fn detect_prompt(&mut self) -> Option<Option<String>> {
        let line = self.cursor_line();
        let found = if self.answered.as_deref() == Some(line.as_str()) {
            None
        } else {
            self.answered = None;
            prompt::detect(&line)
        };
        (found != self.prompt).then(|| {
            self.prompt.clone_from(&found);
            found
        })
    }

    /// The text of the cursor's row, its trailing blanks trimmed.
    pub(crate) fn cursor_line(&self) -> String {
        let grid = self.term.grid();
        let row = &grid[grid.cursor.point.line];
        let mut text: String = (0..grid.columns())
            .map(|column| &row[Column(column)])
            .filter(|cell| {
                !cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            })
            .map(|cell| cell.c)
            .collect();
        text.truncate(text.trim_end().len());
        text
    }

    /// Answers the prompt shown with `value` and a return, masking its
    /// echo, and clears it. Whether it was sent.
    pub(crate) fn answer(&mut self, value: &Secret) -> bool {
        // A client's text, held to the size and the writer budget of input.
        if self.prompt.is_none() || value.expose().len() > MAX_PASTE {
            return false;
        }
        let mut bytes = Vec::with_capacity(value.expose().len() + 1);
        bytes.extend_from_slice(value.expose().as_bytes());
        bytes.push(b'\r');
        if crate::send(self, bytes, crate::WRITER_BYTES).is_err() {
            return false;
        }
        self.prompt = None;
        self.answered = Some(self.cursor_line());
        self.redactor.mask_echo(value.expose().as_bytes().to_vec());
        true
    }

    /// Tells every watcher something changed.
    pub(crate) fn dirty(&mut self) {
        self.touched = true;
        for slot in &self.slots {
            slot.dirty();
        }
    }

    /// The modes the program set, for encoding and for clients.
    pub(crate) fn modes(&self) -> Modes {
        let mode = *self.term.mode();
        let mouse = if mode.contains(TermMode::MOUSE_MOTION) {
            MouseReport::Motion
        } else if mode.contains(TermMode::MOUSE_DRAG) {
            MouseReport::Drag
        } else if mode.contains(TermMode::MOUSE_REPORT_CLICK) {
            MouseReport::Click
        } else {
            MouseReport::Off
        };
        let mouse_format = if mode.contains(TermMode::SGR_MOUSE) {
            MouseFormat::Sgr
        } else if mode.contains(TermMode::UTF8_MOUSE) {
            MouseFormat::Utf8
        } else {
            MouseFormat::X10
        };
        Modes {
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
            alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
            focus_in_out: mode.contains(TermMode::FOCUS_IN_OUT),
            mouse,
            mouse_format,
        }
    }

    /// Appends what `input` sends against the modes now. A key, text or a
    /// paste brings the screen back to the bottom first.
    pub(crate) fn encode(&mut self, input: Input, out: &mut Vec<u8>) {
        let modes = self.modes();
        match input {
            Input::Text(text) => {
                self.scroll_to_bottom();
                out.extend_from_slice(text.as_bytes());
            }
            Input::Key { key, mods } => {
                self.scroll_to_bottom();
                encode::key(key, mods, modes, out);
            }
            Input::Paste(text) => {
                self.scroll_to_bottom();
                encode::paste(&text, modes, out);
            }
            Input::Mouse(mouse) => {
                let _reported = encode::mouse(&mouse, modes, out);
            }
            Input::Focus(focused) => {
                self.term.is_focused = focused;
                self.dirty();
                encode::focus(focused, modes, out);
            }
        }
    }

    /// The wheel's `lines` notches over a cell: reports for a program that
    /// asked and no Shift, arrows on the alternate screen in alternate
    /// scroll mode, else the screen scrolls. Appends what goes to the PTY.
    pub(crate) fn wheel(&mut self, lines: i32, at: (u16, u16), held: Mods, out: &mut Vec<u8>) {
        if lines == 0 {
            return;
        }
        let modes = self.modes();
        let up = lines > 0;
        let times = lines.unsigned_abs().min(u32::from(GridSize::MAX_ROWS));
        if modes.mouse != MouseReport::Off && !held.shift {
            let notch = MouseInput {
                kind: MouseKind::Press,
                button: Some(if up {
                    MouseButton::WheelUp
                } else {
                    MouseButton::WheelDown
                }),
                line: at.0,
                col: at.1,
                mods: held,
            };
            for _ in 0..times {
                let _reported = encode::mouse(&notch, modes, out);
            }
        } else if modes.alt_screen && modes.alternate_scroll {
            let key = if up { Key::Up } else { Key::Down };
            for _ in 0..times {
                encode::key(key, Mods::default(), modes, out);
            }
        } else {
            self.scroll(ScrollOp::Lines(lines));
        }
    }

    /// Scrolls the screen through the history.
    pub(crate) fn scroll(&mut self, op: ScrollOp) {
        let rows = i32::from(self.size.rows);
        // alacritty adds the delta to the offset before clamping: an
        // extreme one overflows.
        let history = i32::try_from(self.term.grid().history_size()).unwrap_or(i32::MAX);
        let delta = |lines: i32| Scroll::Delta(lines.clamp(-history, history));
        let scroll = match op {
            ScrollOp::Lines(lines) => delta(lines),
            ScrollOp::Pages(pages) => delta(pages.saturating_mul(rows)),
            ScrollOp::Top => Scroll::Top,
            ScrollOp::Bottom => Scroll::Bottom,
        };
        self.term.scroll_display(scroll);
        self.dirty();
    }

    fn scroll_to_bottom(&mut self) {
        if self.term.grid().display_offset() != 0 {
            self.scroll(ScrollOp::Bottom);
        }
    }

    /// Changes the selection, its cells clamped to the screen.
    pub(crate) fn select(&mut self, op: SelectOp) {
        let offset = self.term.grid().display_offset();
        let (rows, cols) = (self.size.rows, self.size.cols);
        let point = |line: u16, col: u16| {
            let line = usize::from(line.min(rows - 1));
            viewport_to_point(
                offset,
                Point::new(line, Column(usize::from(col.min(cols - 1)))),
            )
        };
        match op {
            SelectOp::Start {
                line,
                col,
                side,
                kind,
            } => {
                let ty = match kind {
                    SelectKind::Simple => SelectionType::Simple,
                    SelectKind::Block => SelectionType::Block,
                    SelectKind::Semantic => SelectionType::Semantic,
                    SelectKind::Lines => SelectionType::Lines,
                };
                self.term.selection = Some(Selection::new(ty, point(line, col), grid_side(side)));
            }
            SelectOp::Update { line, col, side } => {
                if let Some(selection) = &mut self.term.selection {
                    selection.update(point(line, col), grid_side(side));
                }
            }
            SelectOp::Clear => self.term.selection = None,
            SelectOp::All => {
                let grid = self.term.grid();
                let start = Point::new(grid.topmost_line(), Column(0));
                let end = Point::new(grid.bottommost_line(), grid.last_column());
                let mut all = Selection::new(SelectionType::Simple, start, GridSide::Left);
                all.update(end, GridSide::Right);
                self.term.selection = Some(all);
            }
        }
        self.dirty();
    }

    /// The selected text; `None` with none, or over [`MAX_COPY`].
    pub(crate) fn copy(&self) -> Option<String> {
        let text = self.term.selection_to_string()?;
        if text.len() > MAX_COPY {
            tracing::warn!(
                bytes = text.len(),
                "a terminal selection is too large to copy"
            );
            return None;
        }
        Some(text)
    }

    /// Takes `size`, which reflows, and `cell`. Whether the grid's size
    /// changed.
    pub(crate) fn resize(&mut self, size: GridSize, cell: CellPx) -> bool {
        let cell_changed = cell != self.cell;
        self.cell = cell;
        if size == self.size {
            return cell_changed;
        }
        let columns_changed = size.cols != self.size.cols;
        self.size = size;
        self.term.resize(Dims(size));
        if columns_changed {
            self.apply_scrollback();
        }
        self.dirty();
        true
    }

    /// A new scrollback size in bytes of cells.
    pub(crate) fn set_scrollback(&mut self, bytes: usize) {
        if bytes != self.scrollback_bytes {
            self.scrollback_bytes = bytes;
            self.apply_scrollback();
            self.dirty();
        }
    }

    fn apply_scrollback(&mut self) {
        let lines = history_lines(self.scrollback_bytes, self.size.cols);
        self.term.set_options(config(lines));
        // It repeats the title; nothing changed.
        lock(&self.events.0).clear();
    }
}

/// The grid's options: `lines` of history, and no clipboard access.
fn config(lines: usize) -> Config {
    Config {
        scrolling_history: lines,
        osc52: Osc52::Disabled,
        ..Config::default()
    }
}

/// The lines of history `bytes` of cells hold at `cols` columns.
pub(crate) fn history_lines(bytes: usize, cols: u16) -> usize {
    let row = usize::from(cols.max(1)) * size_of::<Cell>();
    (bytes / row).clamp(HISTORY_LINES.0, HISTORY_LINES.1)
}

const fn grid_side(side: Side) -> GridSide {
    match side {
        Side::Left => GridSide::Left,
        Side::Right => GridSide::Right,
    }
}

/// A title on one line of at most [`MAX_TITLE`] characters, control
/// characters gone; `None` when nothing is left.
fn clean_title(title: &str) -> Option<String> {
    let line = title.lines().next().unwrap_or_default();
    let clean: String = line
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

/// Colour `index` of `palette`: the 16, the 6×6×6 cube, the greys, then
/// the foreground, background and cursor.
fn palette_color(palette: &Palette, index: usize) -> [u8; 3] {
    const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match index {
        0..=15 => palette.ansi.get(index).copied().unwrap_or(palette.fg),
        16..=231 => {
            let cube = index - 16;
            let level = |at: usize| CUBE.get(at).copied().unwrap_or(u8::MAX);
            [level(cube / 36), level((cube / 6) % 6), level(cube % 6)]
        }
        232..=255 => {
            let grey = u8::try_from(8 + (index - 232) * 10).unwrap_or(u8::MAX);
            [grey, grey, grey]
        }
        257 => palette.bg,
        258 => palette.cursor,
        _ => palette.fg,
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::term::cell::Cell;

    use super::{FALLBACK, clean_title, history_lines, palette_color};

    #[test]
    fn a_title_is_cut_to_one_line_of_eighty_characters() {
        let long = "x".repeat(200);

        assert_eq!(clean_title("vim\nsecond").as_deref(), Some("vim"));
        assert_eq!(clean_title(&long).map(|t| t.chars().count()), Some(80));
        assert_eq!(clean_title(" \u{7} "), None);
    }

    #[test]
    fn scrollback_is_counted_in_cells_at_the_width() {
        assert_eq!(
            history_lines(10_000_000, 120),
            10_000_000 / (120 * size_of::<Cell>())
        );
        assert_eq!(history_lines(0, 80), 100);
    }

    #[test]
    fn the_palette_answers_the_cube_and_the_greys() {
        assert_eq!(palette_color(&FALLBACK, 1), FALLBACK.ansi[1]);
        assert_eq!(palette_color(&FALLBACK, 16), [0, 0, 0]);
        assert_eq!(palette_color(&FALLBACK, 231), [255, 255, 255]);
        assert_eq!(palette_color(&FALLBACK, 232), [8, 8, 8]);
        assert_eq!(palette_color(&FALLBACK, 257), FALLBACK.bg);
    }
}
