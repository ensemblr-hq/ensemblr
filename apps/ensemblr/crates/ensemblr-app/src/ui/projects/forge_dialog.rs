//! What the GitHub and GitLab clone dialogs share: the sizes of their list and
//! log, the clone's running state and its log, the row stepping, the empty
//! and loading lines, the foot, and what happens when a clone ends.

use ensemblr_ui::type_ramp::TypeRamp as _;

use ensemblr_client::settings::CloneLine;
use ensemblr_client::{ClientError, ProjectInfo};
use ensemblr_core::EnvironmentId;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, ScrollStrategy, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, Window, div, px,
};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, WindowExt as _, h_flex, v_flex};

use super::{confirm, footer};
use crate::state::app::AppState;
use crate::strings::{failures, setup as words};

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

/// A dialog's clone: whether one runs, its log, and whether the user closed
/// the dialog meanwhile.
pub(super) struct CloneRun {
    /// A clone is running.
    pub(super) cloning: bool,
    /// The clone's log, shown once a clone started.
    pub(super) log: Vec<CloneLine>,
    /// The user closed the dialog; a clone still running finishes without it.
    pub(super) dismissed: bool,
    /// Keeps the log scrolled to its end.
    pub(super) log_scroll: ScrollHandle,
}

impl CloneRun {
    /// A dialog's clone before any clone started.
    pub(super) fn new() -> Self {
        Self {
            cloning: false,
            log: Vec::new(),
            dismissed: false,
            log_scroll: ScrollHandle::new(),
        }
    }

    /// Adds `line` to the log, in place of an open one before it, shows the
    /// end and redraws `cx`'s view.
    pub(super) fn push<T: 'static>(&mut self, line: CloneLine, cx: &mut Context<'_, T>) {
        if self.log.last().is_some_and(|last| last.open) {
            self.log.pop();
        }
        self.log.push(line);
        if self.log.len() > LOG_MAX {
            self.log.drain(..self.log.len() - LOG_MAX);
        }
        self.log_scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Shows a clone running with `log` so far, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(super) fn show<T: 'static>(&mut self, log: Vec<CloneLine>, cx: &mut Context<'_, T>) {
        self.cloning = true;
        self.log.clear();
        for line in log {
            self.push(line, cx);
        }
    }

    /// The clone ended: with the dialog still open it closes on success, or
    /// leaves the failure in the log and the form usable again.
    ///
    /// `done` is how the clone ended, `window` holds the dialog and `cx` is
    /// its view's. Answers whether the dialog was still open.
    pub(super) fn finish<T: 'static>(
        &mut self,
        done: &Result<ProjectInfo, ClientError>,
        window: &mut Window,
        cx: &mut Context<'_, T>,
    ) -> bool {
        self.cloning = false;
        if self.dismissed {
            return false;
        }
        match done {
            Ok(_) => window.close_dialog(cx),
            Err(error) => self.push(
                CloneLine {
                    text: failures::of(error),
                    open: false,
                    problem: true,
                },
                cx,
            ),
        }
        cx.notify();
        true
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

/// What the foot of a clone dialog needs to know of the dialog.
pub(super) trait CloneDialog: Sized + 'static {
    /// The dialog's clone: whether one runs, and its log.
    fn run(&self) -> &CloneRun;

    /// What the selected row clones, when a row is selected that can be.
    fn selected_target(&self) -> Option<super::open_input::Operand>;

    /// Clones the selected row.
    fn start_clone(&mut self, window: &mut Window, cx: &mut Context<'_, Self>);
}

/// The foot of a clone dialog: Clone repo, or Cloning… while it runs.
///
/// `view` is the dialog. Answers the foot's element.
pub(super) fn foot<T: CloneDialog>(view: &Entity<T>, cx: &App) -> AnyElement {
    let this = view.read(cx);
    let (can_clone, cloning) = (this.selected_target().is_some(), this.run().cloning);
    let busy = cloning.then_some(words::CLONING.get());
    let view = view.clone();
    footer(
        confirm("clone", words::CLONE.get(), busy)
            .disabled(!can_clone && !cloning)
            .on_click(move |_, window, cx| {
                view.update(cx, |this, cx| this.start_clone(window, cx));
            }),
        cx,
    )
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

/// A finished clone, whether or not its dialog is still `shown`: the
/// Project's first Workspace opens; a failure the closed dialog can't show
/// becomes a toast.
pub(super) fn opened(
    app: &Entity<AppState>,
    env: EnvironmentId,
    done: Result<ProjectInfo, ClientError>,
    shown: bool,
    window: &mut Window,
    cx: &mut App,
) {
    match done {
        Ok(project) => {
            crate::state::folders::open_first_workspace(
                app,
                env,
                project.id,
                window.window_handle(),
                cx,
            );
        }
        Err(error) if !shown => {
            window.push_notification(Notification::error(failures::of(&error)), cx);
        }
        Err(_) => {}
    }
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
