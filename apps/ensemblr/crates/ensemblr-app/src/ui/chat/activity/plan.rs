//! How the background popover shares the height the window leaves it: no
//! GPUI here, so each rule is tested on its own. The popover opens above
//! its trigger and may reach no higher than the chat tabs' bottom edge, so
//! the parts give way in a fixed order: the output box down to its floor
//! of whole lines, then the task list down to its floor of whole rows,
//! then the command line.

use ensemblr_ui::type_ramp::SMALL;

/// A task's row, as tall as the app's two-line rows.
pub(super) const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// One line of the output box: the small step's line height.
pub(super) const LINE: f32 = SMALL.line;

/// The output box's vertical padding.
pub(super) const OUTPUT_PAD: f32 = 8.;

/// Rows the list shows before it scrolls.
pub(super) const LIST_ROWS: usize = 5;

/// Rows the list keeps while the popover is short of height.
const LIST_FLOOR: usize = 2;

/// Lines the output box shows at its tallest.
const LINES_MAX: usize = 10;

/// Lines the output box keeps while the popover is short of height.
const LINES_FLOOR: usize = 3;

/// What the popover takes besides its list and its output box: the
/// popover's padding and edge, the title line, the detail's rule and
/// meta line, the footer, the gaps between them, and a margin for the
/// rounding of the lines.
const CHROME: f32 = 130.;

/// The command line and its gap.
const COMMAND: f32 = 34.;

/// What the popover's sections get.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plan {
    /// The list's height, a whole number of rows.
    pub(super) list: f32,
    /// How many lines the output box may show.
    pub(super) lines: usize,
    /// Whether the command line shows.
    pub(super) command: bool,
}

impl Plan {
    /// The output box's height for `lines` lines of text, at most the
    /// plan's: whole lines and the box's padding.
    pub(super) fn output_height(self, lines: usize) -> f32 {
        lines_to_px(lines.clamp(1, self.lines)) + OUTPUT_PAD
    }
}

/// `lines` lines, in px.
#[expect(
    clippy::cast_precision_loss,
    reason = "a handful of lines, far under f32's integers"
)]
fn lines_to_px(lines: usize) -> f32 {
    lines as f32 * LINE
}

/// `rows` rows, in px.
#[expect(
    clippy::cast_precision_loss,
    reason = "a handful of rows, far under f32's integers"
)]
fn rows_to_px(rows: usize) -> f32 {
    rows as f32 * ROW
}

/// The shares of `room` px for `tasks` rows, a command line when
/// `has_command`, and `extra` px of notes (the lost-contact banner, a cut
/// tail's note, a stop's verdict).
pub(super) fn plan(room: f32, tasks: usize, extra: f32, has_command: bool) -> Plan {
    let height = |rows: usize, lines: usize, command: bool| {
        CHROME
            + extra
            + rows_to_px(rows)
            + lines_to_px(lines)
            + OUTPUT_PAD
            + if command { COMMAND } else { 0. }
    };
    let mut rows = tasks.min(LIST_ROWS);
    let mut lines = LINES_MAX;
    let mut command = has_command;
    while lines > LINES_FLOOR && height(rows, lines, command) > room {
        lines -= 1;
    }
    while rows > tasks.min(LIST_FLOOR) && height(rows, lines, command) > room {
        rows -= 1;
    }
    if command && height(rows, lines, command) > room {
        command = false;
    }
    while lines > 1 && height(rows, lines, command) > room {
        lines -= 1;
    }
    Plan {
        list: rows_to_px(rows),
        lines,
        command,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tall_window_gives_every_part_its_full_share() {
        let plan = plan(900., 12, 0., true);
        assert_eq!(plan.list, rows_to_px(LIST_ROWS));
        assert_eq!(plan.lines, LINES_MAX);
        assert!(plan.command);
    }

    #[test]
    fn the_output_box_gives_way_before_the_list() {
        let full = plan(900., 12, 0., true);
        let short = plan(full.list + 140. + 34. + 8. + lines_to_px(6), 12, 0., true);
        assert_eq!(short.list, full.list);
        assert_eq!(short.lines, 6);
        assert!(short.command);
    }

    #[test]
    fn the_list_shrinks_to_whole_rows_once_the_output_is_at_its_floor() {
        let room = 140. + 34. + 8. + lines_to_px(LINES_FLOOR) + rows_to_px(3);
        let plan = plan(room, 12, 0., true);
        assert_eq!(plan.lines, LINES_FLOOR);
        assert_eq!(plan.list, rows_to_px(3));
    }

    #[test]
    fn the_command_goes_last_and_then_the_floor_gives_way() {
        let tight = plan(140. + 8. + lines_to_px(3) + rows_to_px(2), 12, 0., true);
        assert!(!tight.command);
        assert_eq!(tight.list, rows_to_px(2));
        assert_eq!(tight.lines, 3);
        let tiny = plan(100., 12, 0., true);
        assert_eq!(tiny.lines, 1);
    }

    #[test]
    fn notes_take_their_height_from_the_output_first() {
        let without = plan(400., 3, 0., false);
        let with = plan(400., 3, 48., false);
        assert!(with.lines < without.lines);
    }

    #[test]
    fn a_task_less_popover_keeps_no_list() {
        assert_eq!(plan(300., 0, 0., false).list, 0.);
    }

    #[test]
    fn an_output_box_is_whole_lines_and_its_padding() {
        let plan = plan(900., 1, 0., false);
        assert_eq!(plan.output_height(2), 2. * LINE + OUTPUT_PAD);
        assert_eq!(plan.output_height(0), LINE + OUTPUT_PAD);
        assert_eq!(plan.output_height(99), 10. * LINE + OUTPUT_PAD);
    }
}
