//! How the background popover shares the height the window leaves it: no
//! GPUI here, so each rule is tested on its own. The popover opens above
//! its trigger and may reach no higher than the chat tabs' bottom edge, so
//! the parts give way in a fixed order: the output box down to its floor
//! of whole lines, then the command line (it folds into the title line's
//! tooltip), then the task list down to the rows it keeps, then the detail's
//! gaps close up, then the list down to its floor and the output to one
//! line. The title of the selected task never gives way: it shares the
//! detail's meta line.

use ensemblr_ui::type_ramp::SMALL;

/// A task's row, as tall as the app's two-line rows.
pub(super) const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// One line of the output box: the small step's line height.
pub(super) const LINE: f32 = SMALL.line;

/// The output box's vertical padding.
pub(super) const OUTPUT_PAD: f32 = 8.;

/// Rows the list shows before it scrolls.
pub(super) const LIST_ROWS: usize = 5;

/// Rows the list keeps while the popover is short of height, before the
/// detail's gaps close up.
const LIST_KEEP: usize = 3;

/// Rows the list keeps when nothing else can give.
const LIST_FLOOR: usize = 2;

/// Lines the output box shows at its tallest.
const LINES_MAX: usize = 10;

/// Lines the output box keeps while the popover is short of height: two,
/// so the tail still reads as a tail while the command and the title stay.
pub(super) const LINES_FLOOR: usize = 2;

/// Lines of output a stale popover shows before it gives its banner's room
/// up for them: the trigger and each row already say contact was lost.
pub(super) const STALE_LINES: usize = 5;

/// The lines of output `lines` grows to when `freed` px of notes give way
/// to it.
pub(super) fn lines_in(freed: f32, lines: usize) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive count of whole lines"
    )]
    let more = (freed / LINE) as usize;
    lines + more
}

/// What the popover takes besides its list and its output box: the
/// popover's padding and edge, the title line, the detail's rule and
/// meta line, the footer, the gaps between them, and a margin for the
/// rounding of the lines.
const CHROME: f32 = 130.;

/// What closing up the detail's gaps takes off [`CHROME`]: the detail's
/// top padding and the gap above its output box, 4 px each, and the gap
/// above its footer.
const TIGHT_SAVING: f32 = 12.;

/// The command line and its gap.
const COMMAND: f32 = 34.;

/// What the popover's sections get.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plan {
    /// The list's height, a whole number of rows.
    pub(super) list: f32,
    /// How many lines the output box may show.
    pub(super) lines: usize,
    /// Whether the command line shows. Where it doesn't, the title line's
    /// tooltip carries it.
    pub(super) command: bool,
    /// Whether the detail's gaps are closed up.
    pub(super) tight: bool,
    /// Whether the detail keeps the height of an output box under a task
    /// that has none, so the list doesn't move when the selection passes
    /// from a shell to a sub-agent.
    pub(super) reserved: bool,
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
/// tail's note, a stop's verdict). `wanted` is how many lines the detail's
/// output area asks for at most (its tail's lines; a task with no output
/// box asks for one), so a detail with nothing to show gives its height
/// back to the list.
pub(super) fn plan(room: f32, tasks: usize, extra: f32, has_command: bool, wanted: usize) -> Plan {
    let height = |rows: usize, lines: usize, command: bool, tight: bool| {
        CHROME - if tight { TIGHT_SAVING } else { 0. }
            + extra
            + rows_to_px(rows)
            + lines_to_px(lines)
            + OUTPUT_PAD
            + if command { COMMAND } else { 0. }
    };
    let mut rows = tasks.min(LIST_ROWS);
    let mut lines = wanted.clamp(1, LINES_MAX);
    let floor = LINES_FLOOR.min(lines);
    let (mut command, mut tight) = (has_command, false);
    while lines > floor && height(rows, lines, command, tight) > room {
        lines -= 1;
    }
    if command && height(rows, lines, command, tight) > room {
        command = false;
    }
    while rows > tasks.min(LIST_KEEP) && height(rows, lines, command, tight) > room {
        rows -= 1;
    }
    if height(rows, lines, command, tight) > room {
        tight = true;
    }
    while rows > tasks.min(LIST_FLOOR) && height(rows, lines, command, tight) > room {
        rows -= 1;
    }
    while lines > 1 && height(rows, lines, command, tight) > room {
        lines -= 1;
    }
    Plan {
        list: rows_to_px(rows),
        lines,
        command,
        tight,
        reserved: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_that_gives_way_hands_its_room_to_whole_lines() {
        assert_eq!(lines_in(2. * LINE + 1., 2), 4);
        assert_eq!(lines_in(LINE - 1., 2), 2);
        assert_eq!(lines_in(0., 2), 2);
    }

    #[test]
    fn a_tall_window_gives_every_part_its_full_share() {
        let plan = plan(900., 12, 0., true, 40);
        assert_eq!(plan.list, rows_to_px(LIST_ROWS));
        assert_eq!(plan.lines, LINES_MAX);
        assert!(plan.command);
        assert!(!plan.tight);
    }

    #[test]
    fn the_output_box_gives_way_before_the_list() {
        let full = plan(900., 12, 0., true, 40);
        let short = plan(
            full.list + 140. + 34. + 8. + lines_to_px(6),
            12,
            0.,
            true,
            40,
        );
        assert_eq!(short.list, full.list);
        assert_eq!(short.lines, 6);
        assert!(short.command);
    }

    #[test]
    fn the_command_folds_into_the_title_before_the_list_loses_a_row() {
        let room = CHROME + OUTPUT_PAD + lines_to_px(LINES_FLOOR) + rows_to_px(LIST_ROWS);
        let plan = plan(room, 12, 0., true, 40);
        assert!(!plan.command, "the command is the first thing to fold");
        assert_eq!(plan.lines, LINES_FLOOR);
        assert_eq!(plan.list, rows_to_px(LIST_ROWS));
    }

    #[test]
    fn the_list_shrinks_to_the_rows_it_keeps_once_the_command_is_folded() {
        let room = CHROME + OUTPUT_PAD + lines_to_px(LINES_FLOOR) + rows_to_px(LIST_KEEP);
        let plan = plan(room, 12, 0., true, 40);
        assert!(!plan.command);
        assert!(!plan.tight);
        assert_eq!(plan.lines, LINES_FLOOR);
        assert_eq!(plan.list, rows_to_px(LIST_KEEP));
    }

    #[test]
    fn closed_up_gaps_buy_the_third_row_at_the_minimum_window() {
        let room =
            CHROME - TIGHT_SAVING + OUTPUT_PAD + lines_to_px(LINES_FLOOR) + rows_to_px(LIST_KEEP);
        let plan = plan(room, 12, 0., true, 40);
        assert!(plan.tight);
        assert_eq!(plan.list, rows_to_px(LIST_KEEP));
        assert_eq!(plan.lines, LINES_FLOOR);
    }

    #[test]
    fn the_list_goes_down_to_its_floor_and_then_the_output_to_one_line() {
        let room =
            CHROME - TIGHT_SAVING + OUTPUT_PAD + lines_to_px(LINES_FLOOR) + rows_to_px(LIST_FLOOR);
        let tight = plan(room, 12, 0., true, 40);
        assert!(tight.tight);
        assert_eq!(tight.list, rows_to_px(LIST_FLOOR));
        assert_eq!(tight.lines, LINES_FLOOR);
        let tiny = plan(100., 12, 0., true, 40);
        assert_eq!(tiny.lines, 1);
    }

    #[test]
    fn notes_take_their_height_from_the_output_first() {
        let without = plan(400., 3, 0., false, 40);
        let with = plan(400., 3, 48., false, 40);
        assert!(with.lines < without.lines);
    }

    #[test]
    fn a_detail_with_nothing_to_show_gives_its_height_back_to_the_list() {
        let room = CHROME + OUTPUT_PAD + lines_to_px(1) + rows_to_px(4);
        let bare = plan(room, 12, 0., false, 1);
        assert_eq!(bare.list, rows_to_px(4));
        let tailed = plan(room, 12, 0., false, 40);
        assert!(tailed.list < bare.list);
    }

    #[test]
    fn a_short_tail_never_asks_for_more_than_its_lines() {
        let plan = plan(900., 3, 0., true, 3);
        assert_eq!(plan.lines, 3);
    }

    #[test]
    fn a_task_less_popover_keeps_no_list() {
        assert_eq!(plan(300., 0, 0., false, 1).list, 0.);
    }

    #[test]
    fn an_output_box_is_whole_lines_and_its_padding() {
        let plan = plan(900., 1, 0., false, 40);
        assert_eq!(plan.output_height(2), 2. * LINE + OUTPUT_PAD);
        assert_eq!(plan.output_height(0), LINE + OUTPUT_PAD);
        assert_eq!(plan.output_height(99), 10. * LINE + OUTPUT_PAD);
    }
}
