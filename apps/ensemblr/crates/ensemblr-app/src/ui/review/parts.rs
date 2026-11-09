//! Small pieces the review views share: the status pill (DL §2.3), a
//! panel row's frame, a section heading, change stats, a status letter,
//! the pull request's pill and mark, and a tab that follows the review.

use ensemblr_client::ChangeTotals;
use ensemblr_core::activity::Mark;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::review::{ChangeStatus, Lines};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::state::Fill;
use ensemblr_ui::status_mark::{Shape, Tone as MarkTone};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Div, Entity, FontFeatures, FontWeight, Hsla, ParentElement as _, SharedString,
    Styled as _, Subscription, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::palette;
use crate::model::status::{shape, tone};
use crate::state::review::ReviewState;
use crate::strings::review::{checks as checks_words, panel as words};

/// A file row's, a check's and a heading's height (DL §2.8).
pub(crate) const ROW: f32 = ensemblr_ui::space::rows::DENSE;

pub(crate) use ensemblr_ui::pill::{Tone, pill};

/// The tone a pull request's pill wears: ready to merge is a success,
/// in green; the attention yellow stays the agents' (ADR 0138).
pub(crate) const fn pr_tone(pill: PrPill) -> Tone {
    match pill {
        PrPill::Ready | PrPill::Merged => Tone::Finished,
        PrPill::Failing => Tone::Failed,
        PrPill::Draft | PrPill::Open | PrPill::Checking | PrPill::Closed => Tone::Neutral,
    }
}

/// The 12 px mark a pull request's state draws beside its pill or tab,
/// when it has one: running checks turn, a failure is the crossed circle,
/// ready is the pull request with a check, in green.
pub(crate) fn pr_mark(pill: PrPill) -> Option<(Shape, MarkTone)> {
    let mark = match pill {
        PrPill::Ready => return Some((Shape::PullRequestReady, MarkTone::Finished)),
        PrPill::Checking => Mark::Working,
        PrPill::Failing => Mark::Failed {
            failure: TurnFailure::Refusal,
        },
        PrPill::Merged => Mark::Finished,
        PrPill::Draft | PrPill::Open | PrPill::Closed => return None,
    };
    Some((shape(&mark), tone(&mark)))
}

/// A pull request's pill.
pub(crate) fn pr_pill(pill: PrPill, cx: &App) -> Div {
    let tone = pr_tone(pill);
    pill_with_mark(tone, checks_words::pill(pill), pr_mark(pill), cx)
}

/// A pill with a mark before its words.
fn pill_with_mark(
    tone: Tone,
    text: &'static str,
    mark: Option<(Shape, MarkTone)>,
    cx: &App,
) -> Div {
    pill(tone, text, cx)
        .gap_1()
        .when_some(mark, |pill, (shape, tone)| {
            pill.pl_2()
                .child(ensemblr_ui::status_mark::mark(shape, tone, cx))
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
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .font_features(tnum())
            .child(text)
    })
}

/// A diff's `+a −r` in the diff's own colours: the code surface's header.
pub(crate) fn diff_stats(lines: Option<Lines>, cx: &App) -> Option<Div> {
    let colors = palette::colors(cx);
    stats_in(lines, (colors.add, colors.remove))
}

/// `+a −r` in `add` and `remove`, a zero side left out.
fn stats_in(lines: Option<Lines>, (add, remove): (Hsla, Hsla)) -> Option<Div> {
    let lines = lines?;
    Some(
        h_flex()
            .flex_none()
            .gap_2()
            .text_small()
            .font_features(tnum())
            .when(lines.added > 0, |row| {
                row.child(div().text_color(add).child(format!("+{}", lines.added)))
            })
            .when(lines.removed > 0, |row| {
                row.child(
                    div()
                        .text_color(remove)
                        .child(format!("\u{2212}{}", lines.removed)),
                )
            }),
    )
}

/// A Workspace's change totals on its Board card: quiet metadata in the
/// meta ink, where a column of them in green and red would outshout the
/// names; nothing while they aren't known or the diff is empty, so a card
/// with no changes says nothing rather than `±0`.
pub(crate) fn change_stats(totals: Option<&ChangeTotals>, cx: &App) -> Option<Div> {
    let muted = ensemblr_ui::ink::meta(cx);
    stats_in(changed_lines(totals), (muted, muted))
}

/// [`change_stats`] in the diff's own green and red: a sidebar row's, as
/// Ensemblr 0.2's rows showed them.
pub(crate) fn change_stats_in_color(totals: Option<&ChangeTotals>, cx: &App) -> Option<Div> {
    diff_stats(changed_lines(totals), cx)
}

/// A Workspace's change totals as lines; `None` while they aren't known or
/// the diff is empty.
fn changed_lines(totals: Option<&ChangeTotals>) -> Option<Lines> {
    let totals = totals.filter(|totals| totals.added > 0 || totals.removed > 0)?;
    let lines = |count: u64| u32::try_from(count).unwrap_or(u32::MAX);
    Some(Lines {
        added: lines(totals.added),
        removed: lines(totals.removed),
    })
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
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(color)
        .child(words::letter(status))
}

/// A section's heading row: its name, then whatever sits at its right.
pub(crate) fn heading(name: &'static str, cx: &App) -> Div {
    // A section's gap above it is twice a row's, so sections read apart.
    h_flex()
        .h(px(ROW + 16.))
        .pt_4()
        .px_3()
        .gap_2()
        .items_center()
        .text_heading()
        .text_color(cx.theme().foreground)
        .child(name)
}

/// A sentence in secondary text where a section's rows would be.
pub(crate) fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_3()
        .py_1()
        .text_body()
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
    Fill::Selected.color(cx)
}

/// The fill of a row under the pointer.
pub(crate) fn hover_fill(cx: &App) -> Hsla {
    Fill::Hover.color(cx)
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
