//! What every line shares: the 28 px ledger line, its icon, chevron and
//! marks, and the type a line's words, paths and figures set in.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontFeatures, FontWeight, InteractiveElement as _,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::Column;
use crate::focus::{Reach as _, Reachable};
use crate::parts::no_text_selection;
use crate::state::Fill;
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{CallState, ControlIcon, Id, ToolKind};
use crate::timeline::preset::Durations;
use crate::type_ramp::TypeRamp as _;

/// A one-line entry's height: the dense control's.
pub(super) const LINE: f32 = crate::parts::DENSE_CONTROL;

/// How far a line's padding and hover reach into the gutter, so its icon
/// lines up with the answer's text.
pub(super) const INSET: f32 = crate::space::INLINE;

/// A line's icon.
pub(super) const ICON: f32 = crate::icon_size::INLINE;

/// How far what a line opens sits in: to its words, past the icon.
pub(super) const INDENT: f32 = ICON + crate::space::INLINE;

/// The hover group of a row of the column, so what it shows on hover, such
/// as an earlier answer's actions, follows the whole row.
pub const ROW_GROUP: &str = "timeline-row";

/// The hover group of one line, so its chevron and duration show while
/// the pointer is over it.
pub(super) const LINE_GROUP: &str = "timeline-line";

/// How far a pressed link, picture or answer chip dims: the opacity it
/// keeps while the button is down.
pub(in crate::timeline) const PRESSED_OPACITY: f32 = 0.7;

/// The element id of `id`'s part `kind`: `kind-key`.
pub(super) fn element_id(kind: &str, id: &Id) -> ElementId {
    SharedString::from(format!("{kind}-{}", id.key)).into()
}

/// A one-line entry's frame, keyed `(kind, key)`.
pub(super) fn line(kind: &'static str, id: &Id, cx: &App) -> Stateful<Div> {
    no_text_selection(
        h_flex()
            .id(element_id(kind, id))
            .group(LINE_GROUP)
            .h(px(LINE))
            .flex_none()
            .mx(px(-INSET))
            .px(px(INSET))
            .gap_2()
            .rounded_lg()
            .text_body()
            .text_color(cx.theme().muted_foreground),
    )
}

/// `line`, which opens or folds `id` on a click, and which the keyboard
/// reaches.
pub(super) fn toggles(line: Stateful<Div>, column: &Column, id: &Id, cx: &App) -> Reachable {
    let toggle = column.actions.toggle.clone();
    let id = id.clone();
    let hover = Fill::Quiet.color(cx);
    let ink = cx.theme().foreground;
    line.cursor_pointer()
        .hover(move |style| style.bg(hover).text_color(ink))
        .when_some(toggle, |line, toggle| {
            line.on_click(move |_, window, cx| toggle(&id, window, cx))
        })
        .reachable()
}

/// A line's icon, muted.
pub(super) fn icon(icon: impl Into<Icon>, cx: &App) -> Icon {
    icon.into()
        .size(px(ICON))
        .flex_none()
        .text_color(cx.theme().muted_foreground)
}

/// The icon a call of `kind` shows: one per kind, so a run of lines reads
/// by its glyphs. A Connector's call shows the Connectors' plug.
pub(super) fn kind_icon(kind: &ToolKind) -> Icon {
    match kind {
        ToolKind::Read => Icon::new(IconName::FileText),
        ToolKind::Write => Drawn::FilePlus.into(),
        ToolKind::Edit => Drawn::FilePen.into(),
        ToolKind::Search => Icon::new(IconName::Search),
        ToolKind::Shell => Icon::new(IconName::SquareTerminal),
        ToolKind::Web => Icon::new(IconName::Globe),
        ToolKind::Mcp { .. } => Drawn::Plug.into(),
        ToolKind::Control { icon, .. } => control_icon(*icon),
        ToolKind::SubAgent => Icon::new(IconName::Bot),
        ToolKind::Worktree => Icon::default().path("icons/git-fork.svg"),
        ToolKind::Tasks => Icon::new(IconName::CircleCheck),
        ToolKind::Other => Icon::new(IconName::Asterisk),
    }
}

/// Returns the glyph for a Control layer operation family, none borrowing
/// another tool's meaning (no edit pen for naming, no file page for a report,
/// no brain for models). Split in two so each match stays small.
///
/// # Arguments
/// * `kind` - The family to draw.
fn control_icon(kind: ControlIcon) -> Icon {
    let path = conversation_path(kind).unwrap_or_else(|| work_path(kind));
    Icon::default().path(path)
}

/// The glyph path of a family about agents and conversation, or `None` for
/// the work families `work_path` draws.
fn conversation_path(kind: ControlIcon) -> Option<&'static str> {
    Some(match kind {
        ControlIcon::Agent => "icons/bot.svg",
        ControlIcon::FollowUp => "icons/message-square.svg",
        ControlIcon::Wait => "icons/timer.svg",
        ControlIcon::Report => "icons/message-square-text.svg",
        ControlIcon::Tab => "icons/panel-left.svg",
        ControlIcon::Naming => "icons/tag.svg",
        ControlIcon::Question => "icons/message-circle-question-mark.svg",
        ControlIcon::Plan => "icons/list-checks.svg",
        ControlIcon::Memory => "icons/sticky-note.svg",
        ControlIcon::Concierge => "icons/sparkles.svg",
        _ => return None,
    })
}

/// The glyph path of a work family: terminals, queue, git, diff, Linear,
/// settings and models.
fn work_path(kind: ControlIcon) -> &'static str {
    match kind {
        ControlIcon::Terminal => "icons/terminal.svg",
        ControlIcon::Queue => "icons/list-ordered.svg",
        ControlIcon::Workspace => "icons/square-kanban.svg",
        ControlIcon::Worktree => "icons/git-fork.svg",
        ControlIcon::Diff => "icons/file-diff.svg",
        ControlIcon::Review => "icons/message-square-plus.svg",
        ControlIcon::PullRequest => "icons/git-pull-request.svg",
        ControlIcon::Linear => "icons/circle-dot.svg",
        ControlIcon::Settings => "icons/wrench.svg",
        ControlIcon::Model => "icons/cpu.svg",
        _ => "icons/bot.svg",
    }
}

/// The chevron a line that opens ends with: shown while it is open or the
/// pointer is over it, so a run of lines doesn't end in a column of them.
pub(super) fn chevron(open: bool, cx: &App) -> Div {
    let chevron = icon(
        if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        },
        cx,
    );
    div()
        .flex_none()
        .when(!open, |slot| {
            slot.opacity(0.)
                .group_hover(LINE_GROUP, |style| style.opacity(1.))
        })
        .child(chevron)
}

/// The chevron's place on a line that can't open yet, so what ends the
/// line keeps the column the other lines' ends sit in.
pub(super) fn chevron_slot() -> Div {
    div().flex_none().size(px(ICON))
}

/// Words in ink at the medium weight: a line's verb or outcome.
pub(super) fn strong(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(text.into())
}

/// A path, a command or an argument: mono at the small step, cut at the
/// line's end.
pub(super) fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(text.into())
}

/// Small secondary text in tabular figures: a duration, a count.
pub(super) fn figure(text: impl Into<SharedString>, cx: &App) -> Div {
    tabular(
        div()
            .flex_none()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text.into()),
    )
}

/// `div` set in tabular figures, so a column of durations ends on one edge.
pub(super) fn tabular(div: Div) -> Div {
    div.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
}

/// `figure`, shown always or on hover as the preset says.
pub(super) fn timed(figure: Div, column: &Column) -> Div {
    match column.preset.durations {
        Durations::Always => figure,
        Durations::Hover => figure
            .opacity(0.)
            .group_hover(LINE_GROUP, |style| style.opacity(1.)),
    }
}

/// The mark a call or a card in `state` shows, if any: done carries none,
/// and neither does one still running. The working row and a running task
/// are the column's only spinners; a running line ends in its time so far
/// where it has one, still, so a busy turn doesn't spin in six places.
pub(super) fn state_mark(state: &CallState, cx: &App) -> Option<AnyElement> {
    let (shape, tone) = match state {
        CallState::Running | CallState::Done => return None,
        CallState::Failed { .. } => (Shape::Failed, Tone::Failed),
        CallState::AwaitingApproval => (Shape::NeedsYou, Tone::Needs),
        CallState::Stopped => (Shape::Stopped, Tone::Idle),
        CallState::Refused => (Shape::Refused, Tone::Idle),
    };
    Some(marks::mark(shape, tone, cx))
}

/// The check of something done, in ink: green is for a finished turn, not
/// each thing in it.
pub(super) fn done_mark(cx: &App) -> AnyElement {
    marks::mark(Shape::Finished, Tone::Ink, cx)
}

/// A block under a line, on the sunken step, indented to the line's words.
pub(super) fn sunken(cx: &App) -> Div {
    gpui_component::v_flex()
        .ml(px(INDENT))
        .mt_1()
        .mb_1()
        .px_2()
        .py_2()
        .gap_2()
        .rounded_lg()
        .bg(cx.theme().muted.opacity(0.6))
        .text_small()
}

/// A small label over part of an opened line.
pub(super) fn label(text: impl gpui::IntoElement, cx: &App) -> Div {
    div()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// Icons Lucide draws that gpui-kit's bundle leaves out (ISC licence,
/// `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`): thinking, a task
/// list, a branch, and the shields of an allowed, denied and withdrawn
/// request, a created and a changed file, and a Connector.
const BRAIN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5a3 3 0 1 0-5.997.125 4 4 0 0 0-2.526 5.77 4 4 0 0 0 .556 6.588A4 4 0 1 0 12 18Z"/><path d="M12 5a3 3 0 1 1 5.997.125 4 4 0 0 1 2.526 5.77 4 4 0 0 1-.556 6.588A4 4 0 1 1 12 18Z"/><path d="M15 13a4.5 4.5 0 0 1-3-4 4.5 4.5 0 0 1-3 4"/></svg>"##;
const LIST_CHECKS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/></svg>"##;
const GIT_BRANCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"##;

const SHIELD_CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/></svg>"##;
const SHIELD_X: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m14.5 9.5-5 5"/><path d="m9.5 9.5 5 5"/></svg>"##;
const SHIELD_MINUS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M9 12h6"/></svg>"##;

const FILE_PLUS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M9 15h6"/><path d="M12 18v-6"/></svg>"##;
const FILE_PEN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.659 22H18a2 2 0 0 0 2-2V8a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 14 2H6a2 2 0 0 0-2 2v9.34"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10.378 12.622a1 1 0 0 1 3 3.003L8.36 20.637a2 2 0 0 1-.854.506l-2.867.837a.5.5 0 0 1-.62-.62l.836-2.869a2 2 0 0 1 .506-.853z"/></svg>"##;
const PLUG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M15 8V2"/><path d="M17 8a1 1 0 0 1 1 1v4a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1z"/><path d="M9 8V2"/></svg>"##;

/// An icon drawn from one of the SVGs above.
#[derive(Debug, Clone, Copy)]
pub(super) enum Drawn {
    Brain,
    ListChecks,
    GitBranch,
    ShieldCheck,
    ShieldX,
    ShieldMinus,
    FilePlus,
    FilePen,
    Plug,
}

impl From<Drawn> for Icon {
    fn from(drawn: Drawn) -> Self {
        Self::default().data(match drawn {
            Drawn::Brain => BRAIN,
            Drawn::ListChecks => LIST_CHECKS,
            Drawn::GitBranch => GIT_BRANCH,
            Drawn::ShieldCheck => SHIELD_CHECK,
            Drawn::ShieldX => SHIELD_X,
            Drawn::ShieldMinus => SHIELD_MINUS,
            Drawn::FilePlus => FILE_PLUS,
            Drawn::FilePen => FILE_PEN,
            Drawn::Plug => PLUG,
        })
    }
}

/// "+12 −3", in the finished and failed hues, in tabular figures.
pub(super) fn plus_minus(added: usize, removed: usize, cx: &App) -> Div {
    tabular(h_flex().flex_none().gap_1().text_small())
        .child(
            div()
                .text_color(marks::tone_color(Tone::Finished, cx))
                .child(format!("+{added}")),
        )
        .child(
            div()
                .text_color(marks::tone_color(Tone::Failed, cx))
                .child(format!("−{removed}")),
        )
}
