//! Small pieces the review views share: the status pill (DL §2.3), a
//! panel row's frame, a section heading, change stats, a status letter,
//! the pull request's pill and mark, and a tab that follows the review.

use ensemblr_client::ChangeTotals;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::review::{ChangeStatus, Lines};
use ensemblr_core::timeline::TurnFailure;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Div, Entity, FontFeatures, FontWeight, Hsla, ParentElement as _, SharedString,
    Styled as _, Subscription, div, px, rgb,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::palette;
use crate::state::review::ReviewState;
use crate::strings::review::{checks as checks_words, panel as words};

/// A file row's, a check's and a heading's height (DL §2.8).
pub(crate) const ROW: f32 = 28.;

/// A pill's tone (DL §2.3): what it says, by colour as well as words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Grey.
    Neutral,
    /// The one blue: the user's move.
    Needs,
    /// Failed.
    Failed,
    /// Finished.
    Finished,
}

/// A pill's tint and text in the theme's mode.
fn tone_colors(tone: Tone, cx: &App) -> (Hsla, Hsla) {
    let dark = cx.theme().is_dark();
    let pair = |light: (u32, u32), dark_pair: (u32, u32)| {
        let (bg, fg) = if dark { dark_pair } else { light };
        (rgb(bg).into(), rgb(fg).into())
    };
    match tone {
        Tone::Neutral => (
            if dark {
                rgb(0x2b_2a29).into()
            } else {
                rgb(0xef_eeed).into()
            },
            cx.theme().muted_foreground,
        ),
        Tone::Needs => pair((0xe6_ecf5, 0x1d_5fbf), (0x25_2f3c, 0x5c_9cf5)),
        Tone::Failed => pair((0xf6_e6e6, 0xb3_202a), (0x3d_2626, 0xff_7a83)),
        Tone::Finished => pair((0xe7_efe8, 0x25_6b33), (0x24_3427, 0x52_bd72)),
    }
}

/// A 20 px pill: `text` on its tone's tint.
pub(crate) fn pill(tone: Tone, text: impl Into<SharedString>, cx: &App) -> Div {
    let (bg, fg) = tone_colors(tone, cx);
    div()
        .flex_none()
        .h(px(20.))
        .px_2()
        .flex()
        .items_center()
        .rounded_full()
        .bg(bg)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .child(text.into())
}

/// The tone a pull request's pill wears.
pub(crate) const fn pr_tone(pill: PrPill) -> Tone {
    match pill {
        PrPill::Ready => Tone::Needs,
        PrPill::Failing => Tone::Failed,
        PrPill::Merged => Tone::Finished,
        PrPill::Draft | PrPill::Open | PrPill::Checking | PrPill::Closed => Tone::Neutral,
    }
}

/// The 12 px mark a pull request's state draws beside its pill or tab,
/// when it has one: running checks turn, a failure is a triangle, ready
/// is the diamond.
pub(crate) const fn pr_mark(pill: PrPill) -> Option<Mark> {
    match pill {
        PrPill::Checking => Some(Mark::Working),
        PrPill::Failing => Some(Mark::Failed {
            failure: TurnFailure::Refusal,
        }),
        PrPill::Ready => Some(Mark::NeedsYou {
            why: NeedsYou::Approval,
        }),
        PrPill::Merged => Some(Mark::Finished),
        PrPill::Draft | PrPill::Open | PrPill::Closed => None,
    }
}

/// A pull request's pill.
pub(crate) fn pr_pill(pill: PrPill, cx: &App) -> Div {
    let tone = pr_tone(pill);
    pill_with_mark(tone, checks_words::pill(pill), pr_mark(pill), cx)
}

/// A pill with a mark before its words.
fn pill_with_mark(tone: Tone, text: &'static str, mark: Option<Mark>, cx: &App) -> Div {
    pill(tone, text, cx).gap_1().when_some(mark, |pill, mark| {
        pill.pl_1p5()
            .child(crate::ui::status_mark::status_mark(mark, cx))
    })
}

/// Tabular figures, for numbers that are compared or change.
pub(crate) fn tnum() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// A file's `+a −r`, a zero side left out (DL §2.4), in secondary text.
pub(crate) fn stats(lines: Option<Lines>, cx: &App) -> Option<Div> {
    let lines = lines?;
    let side = |sign: &str, count: u32| (count > 0).then(|| format!("{sign}{count}"));
    let text = [side("+", lines.added), side("\u{2212}", lines.removed)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then(|| {
        div()
            .flex_none()
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .font_features(tnum())
            .child(text)
    })
}

/// A diff's `+a −r` in the diff's own colours: the code surface's header.
pub(crate) fn diff_stats(lines: Option<Lines>, cx: &App) -> Option<Div> {
    let lines = lines?;
    let colors = palette::colors(cx);
    Some(
        h_flex()
            .flex_none()
            .gap_1p5()
            .text_size(px(12.))
            .font_features(tnum())
            .when(lines.added > 0, |row| {
                row.child(
                    div()
                        .text_color(colors.add)
                        .child(format!("+{}", lines.added)),
                )
            })
            .when(lines.removed > 0, |row| {
                row.child(
                    div()
                        .text_color(colors.remove)
                        .child(format!("\u{2212}{}", lines.removed)),
                )
            }),
    )
}

/// A Workspace's change totals as [`diff_stats`] draws them, green and
/// red; nothing while they aren't known or the diff is empty, so a row
/// with no changes says nothing rather than `±0`.
pub(crate) fn change_stats(totals: Option<&ChangeTotals>, cx: &App) -> Option<Div> {
    let totals = totals.filter(|totals| totals.added > 0 || totals.removed > 0)?;
    let lines = |count: u64| u32::try_from(count).unwrap_or(u32::MAX);
    diff_stats(
        Some(Lines {
            added: lines(totals.added),
            removed: lines(totals.removed),
        }),
        cx,
    )
}

/// A status's letter in a 14 px slot, coloured where the diff colours
/// it: added and untracked green, deleted red, conflicted failed.
pub(crate) fn status_letter(status: &ChangeStatus, cx: &App) -> Div {
    let colors = palette::colors(cx);
    let color = match status {
        ChangeStatus::Added | ChangeStatus::Untracked => colors.add,
        ChangeStatus::Deleted => colors.remove,
        ChangeStatus::Conflicted => {
            crate::ui::status_mark::color(crate::model::status::Tone::Failed, cx)
        }
        ChangeStatus::Modified | ChangeStatus::Renamed { .. } => cx.theme().muted_foreground,
    };
    div()
        .flex_none()
        .w(px(14.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(color)
        .child(words::letter(status))
}

/// A section's heading row: its name, then whatever sits at its right.
pub(crate) fn heading(name: &'static str, cx: &App) -> Div {
    h_flex()
        .h(px(ROW + 8.))
        .pt_2()
        .px_3()
        .gap_2()
        .items_center()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(name)
}

/// A sentence in secondary text where a section's rows would be.
pub(crate) fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_3()
        .py_1p5()
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// `element` with a line one device pixel thin along its bottom, in the
/// panel's border colour (`docs/gpui.md` §Borders).
pub(crate) fn hairline_bottom(mut element: Div, window: &gpui::Window, cx: &App) -> Div {
    element.style().border_widths.bottom = Some(px(1. / window.scale_factor()).into());
    element.border_color(cx.theme().border)
}

/// The fill of a selected row: Concierge's 7% ink pill.
pub(crate) fn selected_fill(cx: &App) -> Hsla {
    cx.theme().list_active
}

/// The fill of a row under the pointer.
pub(crate) fn hover_fill(cx: &App) -> Hsla {
    cx.theme().list_hover
}

/// A tab of `review`, made by `make` with the subscription that lays it
/// out again with `relayout` and redraws it whenever `review` changes;
/// laid out once now.
pub(crate) fn tab<T: 'static>(
    review: Entity<ReviewState>,
    relayout: fn(&mut T, &App),
    cx: &mut Context<'_, T>,
    make: impl FnOnce(Entity<ReviewState>, Vec<Subscription>) -> T,
) -> T {
    let subscriptions = vec![cx.observe(&review, move |tab, _, cx| {
        relayout(tab, cx);
        cx.notify();
    })];
    let mut tab = make(review, subscriptions);
    relayout(&mut tab, cx);
    tab
}
