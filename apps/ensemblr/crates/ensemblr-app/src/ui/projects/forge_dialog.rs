//! What the clone dialog draws besides its form: the sizes of its list and
//! log, the clone's log, the row stepping, and the empty and loading lines.

use ensemblr_ui::type_ramp::TypeRamp as _;

use ensemblr_client::settings::CloneLine;
use ensemblr_client::{ClientError, ProjectInfo};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, ScrollStrategy, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

/// A repository's row.
pub(super) const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The most rows the list shows, each whole, when the window has room.
pub(super) const VISIBLE: f32 = 4.;

/// The avatar in a row.
pub(super) const AVATAR: f32 = 28.;

/// A log line's height, in the mono font at 12 pixels.
const LOG_LINE: f32 = ensemblr_ui::type_ramp::SMALL.line;

/// The lines the log shows at once.
const LOG_ROWS: f32 = 5.;

/// The log's height: its lines, its padding and its border.
pub(super) const LOG_HEIGHT: f32 = LOG_LINE * LOG_ROWS + 18.;

/// The most log lines kept; git's own are a few dozen.
const LOG_MAX: usize = 500;

/// What a clone hands back while it runs.
pub(super) enum Cloned {
    /// A line of its log.
    Line(CloneLine),
    /// How it ended.
    Done(Result<ProjectInfo, ClientError>),
}

/// A clone's log, shown once a clone started.
pub(super) struct CloneLog {
    pub(super) lines: Vec<CloneLine>,
    /// Keeps the log scrolled to its end.
    pub(super) scroll: ScrollHandle,
}

impl CloneLog {
    /// A dialog's log before any clone started.
    pub(super) fn new() -> Self {
        Self {
            lines: Vec::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// Adds `line` to the log, in place of an open one before it, shows the
    /// end and redraws `cx`'s view.
    pub(super) fn push<T: 'static>(&mut self, line: CloneLine, cx: &mut Context<'_, T>) {
        if self.lines.last().is_some_and(|last| last.open) {
            self.lines.pop();
        }
        self.lines.push(line);
        if self.lines.len() > LOG_MAX {
            self.lines.drain(..self.lines.len() - LOG_MAX);
        }
        self.scroll.scroll_to_bottom();
        cx.notify();
    }
}

/// Moves `selected` by `by` rows through `count` rows, wrapping, and scrolls
/// it into view. Answers whether it moved: not while `cloning` or with no
/// rows.
pub(super) fn step_row(
    selected: &mut usize,
    count: usize,
    cloning: bool,
    by: isize,
    scroll: &UniformListScrollHandle,
) -> bool {
    if count == 0 || cloning {
        return false;
    }
    *selected = ((*selected).cast_signed() + by)
        .rem_euclid(count.cast_signed())
        .cast_unsigned();
    scroll.scroll_to_item(*selected, ScrollStrategy::Nearest);
    true
}

/// The clone's log box: `log`'s lines, kept scrolled by `scroll`.
pub(super) fn log_box(log: &[CloneLine], scroll: &ScrollHandle, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .w_full()
        .h(px(LOG_HEIGHT))
        .p_2()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius_lg)
        .font_family(theme.mono_font_family.clone())
        .text_small()
        .child(
            v_flex()
                .id("clone-log")
                .w_full()
                .h(px(LOG_LINE * LOG_ROWS))
                .overflow_y_scroll()
                .track_scroll(scroll)
                .children(log.iter().map(|line| {
                    div()
                        .w_full()
                        .h(px(LOG_LINE))
                        .flex_none()
                        .truncate()
                        .text_color(if line.problem {
                            theme.danger
                        } else {
                            theme.foreground
                        })
                        .child(line.text.clone())
                })),
        )
        .into_any_element()
}

/// The list's empty state: a branch mark over one centred line of `text`.
pub(super) fn empty_state(text: &str, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .debug_selector(|| "github-empty".to_owned())
        .w_full()
        .py_4()
        .px_4()
        .gap_2()
        .items_center()
        .child(
            Icon::default()
                .path("icons/git-branch.svg")
                .size(px(20.))
                .text_color(muted),
        )
        .child(
            div()
                .text_body()
                .text_center()
                .text_color(muted)
                .child(text.to_owned()),
        )
        .into_any_element()
}

/// One line of `text` where the list goes while it loads.
pub(super) fn status(text: &str, cx: &App) -> AnyElement {
    h_flex()
        .h(px(ROW))
        .px_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
        .into_any_element()
}
