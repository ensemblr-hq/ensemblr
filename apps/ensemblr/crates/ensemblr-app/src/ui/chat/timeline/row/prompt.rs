//! The user's prompt (the design note's Prompt row): verbatim on the
//! sunken step, stored text in a strip of small cards above it, its inline
//! attachments as chips under it, cut at about 16 lines with Show more only
//! when something is hidden, and Branch from here when the Harness can
//! branch. A message the daemon hasn't recorded yet shows the same way,
//! "Sending…" under it.

use ensemblr_core::SessionId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::{Message, Token};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::markdown::verbatim;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StyleRefinement, Styled as _, div, px, transparent_black,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{TextView, TextViewState, TextViewStyle};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::frame::{self, Drawn, READ, SMALL};
use super::menu;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::ui::agent::files::RestorePoint;

/// A prompt longer than this many lines is cut, with Show more.
pub(super) const CLAMP_LINES: usize = 16;
/// About how many characters a line of the column holds: a prompt shorter
/// than this many lines' worth can't have been cut.
const LINE_CHARS: usize = 80;
/// The part of a row a prompt's text is, in the timeline's text cache.
const PART: u32 = 0;
/// The part a pending prompt's text is, keyed by its id.
const PENDING_PART: u32 = 3;
/// The widest stored text's card and token chip.
const TRAY_WIDTH: f32 = 240.;
const CHIP_HEIGHT: f32 = 22.;
/// The lines of stored text's preview its card shows.
const PREVIEW_LINES: usize = 2;

/// The row of a prompt the daemon recorded.
pub(super) fn prompt(
    entry: &EntryRow,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> Option<AnyElement> {
    let EntryKind::UserPrompt {
        text,
        steered,
        tokens,
        tray,
        checkpoint,
        ..
    } = &entry.entry.kind
    else {
        return None;
    };
    let seq = entry.entry.seq;
    let state = timeline.update(cx, |timeline, cx| {
        timeline.text(seq, PART, &verbatim(text), cx)
    });
    let read = timeline.read(cx);
    let expanded = frame::toggled(read, seq);
    let branch = read
        .detail()
        .is_some_and(|detail| detail.can_branch)
        .then(|| (read.session(), seq));
    let restore = checkpoint
        .zip(read.summary())
        .map(|(turn, summary)| RestorePoint {
            workspace: summary.workspace,
            turn,
        });
    let meta = steered.then_some(words::STEERED);
    let block = Block {
        id: seq.0,
        seq: Some(seq),
        text,
        tokens,
        tray,
        meta,
        branch,
        restore,
    };
    Some(block.render(&state, expanded, timeline, cx))
}

/// The row of a message sent but not yet recorded.
pub(super) fn pending(
    id: u64,
    message: &Message,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let state = timeline.update(cx, |timeline, cx| {
        timeline.text(TimelineSeq(id), PENDING_PART, &verbatim(&message.text), cx)
    });
    let block = Block {
        id: u64::MAX - id,
        seq: None,
        text: &message.text,
        tokens: &message.tokens,
        tray: &message.tray,
        meta: Some(words::SENDING),
        branch: None,
        restore: None,
    };
    block.render(&state, true, timeline, cx)
}

/// What a prompt's block shows.
struct Block<'a> {
    /// Its element id: the entry's seq, or a pending message's.
    id: u64,
    /// Its entry, which Show more toggles; none while it is pending.
    seq: Option<TimelineSeq>,
    text: &'a str,
    tokens: &'a [Token],
    tray: &'a [Attachment],
    /// The line under the block.
    meta: Option<&'static str>,
    /// Where Branch from here branches, when the Harness can.
    branch: Option<(SessionId, TimelineSeq)>,
    /// The checkpoint its turn started with (phase 11).
    restore: Option<RestorePoint>,
}

impl Block<'_> {
    fn render(
        self,
        state: &Entity<TextViewState>,
        expanded: bool,
        timeline: &Entity<SessionTimeline>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let group = SharedString::from(format!("prompt-{}", self.id));
        let clamped = state.read(cx).is_clamped();
        let long = self.text.lines().count() > CLAMP_LINES
            || self.text.chars().count() > CLAMP_LINES * LINE_CHARS;
        let view = TextView::new(state)
            .selectable(true)
            .style(verbatim_style(cx))
            // A prompt with a link is a paragraph, not a code block
            // (`ensemblr_ui::markdown::verbatim`): it reads at the same size.
            .text_size(px(READ))
            .text_color(theme.foreground)
            .when(!expanded, |view| view.max_lines(CLAMP_LINES));
        let more = match (self.seq, expanded, clamped, long) {
            (Some(seq), false, true, _) => Some((words::SHOW_MORE, seq)),
            (Some(seq), true, _, true) => Some((words::SHOW_LESS, seq)),
            _ => None,
        };
        let block = v_flex()
            .id(("prompt", self.id))
            .group(group.clone())
            .relative()
            .w_full()
            .px(px(14.))
            .py(px(10.))
            .rounded_lg()
            .bg(theme.muted)
            .text_size(px(READ))
            .line_height(px(20.))
            .text_color(theme.foreground)
            .when(!self.tray.is_empty(), |block| {
                block.child(tray(self.tray, cx))
            })
            .child(
                div()
                    .pr(px(if self.branch.is_some() { 24. } else { 0. }))
                    .child(view),
            )
            .when_some(more, |block, (label, seq)| {
                block.child(show_more(self.id, label, seq, timeline))
            })
            .when(!self.tokens.is_empty(), |block| {
                block.child(chips(self.tokens, cx))
            })
            .when_some(self.branch, |block, (session, seq)| {
                block.child(branch_button(&group, session, seq, cx))
            });
        let block = menu::with_menu(block, state.clone(), self.branch, self.restore);
        v_flex()
            .w_full()
            .gap_1()
            .child(block)
            .when_some(self.meta, |row, meta| {
                row.child(
                    div()
                        .text_size(px(SMALL))
                        .text_color(theme.muted_foreground)
                        .child(meta),
                )
            })
            .into_any_element()
    }
}

/// Show more or Show less, under the text.
fn show_more(
    id: u64,
    label: &'static str,
    seq: TimelineSeq,
    timeline: &Entity<SessionTimeline>,
) -> impl IntoElement {
    let timeline = timeline.downgrade();
    h_flex().mt_1().child(
        Button::new(("show-more", id))
            .text()
            .xsmall()
            .label(label)
            .on_click(move |_, _, cx| {
                let _gone = timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx));
            }),
    )
}

/// The stored text pinned above the prompt: a small card each, its name
/// and two lines of its preview.
fn tray(tray: &[Attachment], cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .flex_wrap()
        .gap_1p5()
        .mb_2()
        .children(tray.iter().map(|attachment| {
            v_flex()
                .w(px(TRAY_WIDTH))
                .max_w_full()
                .px_2()
                .py_1p5()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    h_flex()
                        .gap_1p5()
                        .text_size(px(SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            Icon::new(kind_icon(attachment.kind))
                                .size(px(12.))
                                .text_color(theme.muted_foreground),
                        )
                        .child(div().min_w_0().truncate().child(attachment.name.clone())),
                )
                .when_some(attachment.preview.as_deref(), |card, preview| {
                    card.children(preview.lines().take(PREVIEW_LINES).map(|line| {
                        div()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(SMALL))
                            .line_height(px(17.))
                            .text_color(theme.muted_foreground)
                            .child(line.to_owned())
                    }))
                })
        }))
}

/// The message's inline attachments, as chips under its text.
fn chips(tokens: &[Token], cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .flex_wrap()
        .gap_1()
        .mt_2()
        .children(tokens.iter().map(|token| {
            h_flex()
                .flex_none()
                .h(px(CHIP_HEIGHT))
                .max_w(px(TRAY_WIDTH))
                .gap_1()
                .pl_1p5()
                .pr_2()
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .text_size(px(SMALL))
                .child(
                    Icon::new(kind_icon(token.attachment.kind))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(token.attachment.name.clone()),
                )
        }))
}

/// The icon an attachment's chip or card shows.
fn kind_icon(kind: AttachmentKind) -> Icon {
    match kind {
        AttachmentKind::Folder => Icon::new(IconName::Folder),
        AttachmentKind::Image => Icon::new(gpui::assets::IconName::Image),
        AttachmentKind::TerminalSelection => Icon::new(IconName::SquareTerminal),
        AttachmentKind::Diff => Icon::new(gpui::assets::IconName::FilePen),
        AttachmentKind::ReviewThreads => Icon::new(gpui::assets::IconName::StickyNote),
        AttachmentKind::File | AttachmentKind::Text | AttachmentKind::Issue => {
            Icon::new(IconName::FileText)
        }
    }
}

/// Branch from here: a ghost button at the block's top right, shown while
/// the pointer is over the block (the menu has it too).
fn branch_button(
    group: &SharedString,
    session: SessionId,
    seq: TimelineSeq,
    cx: &App,
) -> impl IntoElement {
    div()
        .absolute()
        .top(px(6.))
        .right(px(6.))
        .opacity(0.)
        .group_hover(group.clone(), |style| style.opacity(1.))
        .child(
            Button::new(("branch", seq.0))
                .ghost()
                .xsmall()
                .icon(Icon::from(Drawn::GitBranch).text_color(cx.theme().muted_foreground))
                .tip(words::BRANCH)
                .on_click(move |_, window, cx| menu::branch(session, seq, window, cx)),
        )
}

/// How the user's text is drawn: a Markdown code block, so it shows as
/// typed ([`verbatim`]), drawn as the block's plain text rather than as
/// code (Concierge's `verbatim_style`).
fn verbatim_style(cx: &App) -> TextViewStyle {
    let block = StyleRefinement::default()
        .p_0()
        .bg(transparent_black())
        .font_family(cx.theme().font_family.clone())
        .text_size(px(READ))
        .text_color(cx.theme().foreground);
    TextViewStyle::default().code_block(block)
}
