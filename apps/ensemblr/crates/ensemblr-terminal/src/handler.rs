//! The grid as the parser drives it: alacritty's `Term` behind a handler
//! that caps the zero-width characters one cell keeps and notes the line
//! feeds the parser runs. alacritty appends every zero-width character to
//! the cell left of the cursor with no limit, and the parser's repeat (`CSI
//! b`) or a cursor move can aim any number at one cell, so the cap reads the
//! very cell the character would land on (ADR 0114). Every other call goes
//! to the `Term` unchanged: the list is the one `alacritty_terminal`
//! 0.26.0, pinned exactly, implements, so a bump checks it again. A run
//! script's handler also hands what it prints, and its line breaks and
//! tabs, to [`Listen`].

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{
    Attr, CharsetIndex, ClearMode, CursorShape, CursorStyle, Handler, Hyperlink, KeyboardModes,
    KeyboardModesApplyBehavior, LineClearMode, Mode, PrivateMode, Rgb, StandardCharset,
    TabulationClearMode,
};
use unicode_width::UnicodeWidthChar;

use crate::listen::Listen;

/// How many zero-width characters one cell keeps.
pub(crate) const MAX_ZERO_WIDTH: usize = 32;

/// The `Term` the parser writes into, and whether it ran a line feed.
pub(crate) struct CappedTerm<'a, T> {
    pub(crate) term: &'a mut Term<T>,
    /// Set when the parser runs a line feed (LF, VT, FF or NEL).
    pub(crate) line_fed: &'a mut bool,
    /// The run script's address detector, while it looks.
    pub(crate) listen: Option<&'a mut Listen>,
}

impl<T> CappedTerm<'_, T> {
    /// Hands `text`, printed or a line break, to the address detector.
    fn show(&mut self, text: &[u8]) {
        if let Some(listen) = self.listen.as_deref_mut() {
            listen.push(text);
        }
    }

    /// Notes a line feed the `Term` just ran, and shows the address detector
    /// the line break.
    fn note_line_feed(&mut self) {
        *self.line_fed = true;
        self.show(b"\n");
    }

    /// The zero-width characters on the cell the next one would join,
    /// found as alacritty's `input` finds it.
    fn marks_at_cursor(&self) -> usize {
        let grid = self.term.grid();
        let cursor = &grid.cursor;
        let mut column = cursor.point.column.0;
        if !cursor.input_needs_wrap {
            column = column.saturating_sub(1);
        }
        let row = &grid[cursor.point.line];
        if row[Column(column)].flags.contains(Flags::WIDE_CHAR_SPACER) {
            column = column.saturating_sub(1);
        }
        row[Column(column)].zerowidth().map_or(0, <[char]>::len)
    }
}

/// Hands each call to the `Term` as it is.
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {
        $(fn $name(&mut self, $($arg: $ty),*) {
            Handler::$name(&mut *self.term, $($arg),*);
        })*
    };
}

impl<T: EventListener> Handler for CappedTerm<'_, T> {
    /// Prints `c` unless its cell holds the most zero-width characters, and
    /// shows it to the address detector.
    fn input(&mut self, c: char) {
        self.show(c.encode_utf8(&mut [0; 4]).as_bytes());
        if c.width() == Some(0) && self.marks_at_cursor() >= MAX_ZERO_WIDTH {
            return;
        }
        Handler::input(&mut *self.term, c);
    }

    /// Runs a line feed, and notes it.
    fn linefeed(&mut self) {
        Handler::linefeed(&mut *self.term);
        self.note_line_feed();
    }

    /// Runs a new line, and notes it as a line feed.
    fn newline(&mut self) {
        Handler::newline(&mut *self.term);
        self.note_line_feed();
    }

    /// Runs a carriage return, which ends a line for the address detector.
    fn carriage_return(&mut self) {
        Handler::carriage_return(&mut *self.term);
        self.show(b"\r");
    }

    /// Runs `count` tabs, which the address detector reads as one.
    fn put_tab(&mut self, count: u16) {
        Handler::put_tab(&mut *self.term, count);
        self.show(b"\t");
    }

    forward! {
        decaln();
        goto(line: i32, col: usize);
        goto_line(line: i32);
        goto_col(col: usize);
        insert_blank(count: usize);
        move_up(lines: usize);
        move_down(lines: usize);
        move_forward(cols: usize);
        move_backward(cols: usize);
        identify_terminal(intermediate: Option<char>);
        report_keyboard_mode();
        push_keyboard_mode(mode: KeyboardModes);
        pop_keyboard_modes(to_pop: u16);
        set_keyboard_mode(mode: KeyboardModes, apply: KeyboardModesApplyBehavior);
        device_status(arg: usize);
        move_down_and_cr(lines: usize);
        move_up_and_cr(lines: usize);
        backspace();
        bell();
        substitute();
        set_horizontal_tabstop();
        scroll_up(lines: usize);
        scroll_down(lines: usize);
        insert_blank_lines(lines: usize);
        delete_lines(lines: usize);
        erase_chars(count: usize);
        delete_chars(count: usize);
        move_backward_tabs(count: u16);
        move_forward_tabs(count: u16);
        save_cursor_position();
        restore_cursor_position();
        clear_line(mode: LineClearMode);
        set_color(index: usize, color: Rgb);
        dynamic_color_sequence(prefix: String, index: usize, terminator: &str);
        reset_color(index: usize);
        clipboard_store(clipboard: u8, base64: &[u8]);
        clipboard_load(clipboard: u8, terminator: &str);
        clear_screen(mode: ClearMode);
        clear_tabs(mode: TabulationClearMode);
        reset_state();
        reverse_index();
        set_hyperlink(hyperlink: Option<Hyperlink>);
        terminal_attribute(attr: Attr);
        set_private_mode(mode: PrivateMode);
        unset_private_mode(mode: PrivateMode);
        report_private_mode(mode: PrivateMode);
        set_mode(mode: Mode);
        unset_mode(mode: Mode);
        report_mode(mode: Mode);
        set_scrolling_region(top: usize, bottom: Option<usize>);
        set_keypad_application_mode();
        unset_keypad_application_mode();
        configure_charset(index: CharsetIndex, charset: StandardCharset);
        set_active_charset(index: CharsetIndex);
        set_cursor_style(style: Option<CursorStyle>);
        set_cursor_shape(shape: CursorShape);
        set_title(title: Option<String>);
        push_title();
        pop_title();
        text_area_size_pixels();
        text_area_size_chars();
    }
}
