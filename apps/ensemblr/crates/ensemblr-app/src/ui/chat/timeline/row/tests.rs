//! The rows drawn in a window: a long prompt is cut with Show more and a
//! short one isn't; every kind draws.

use std::fmt::Write as _;

use ensemblr_ui::markdown::verbatim;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, px,
};
use gpui_component::v_flex;

use super::prompt::CLAMP_LINES;
use super::row;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::fixtures;

/// Every row of a timeline, stacked in the column's width.
struct Rows(Entity<SessionTimeline>);

impl Render for Rows {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let rows = self.0.read(cx).rows().to_vec();
        let timeline = self.0.clone();
        v_flex()
            .w(px(700.))
            .children(rows.iter().map(|shown| row(shown, &timeline, window, cx)))
    }
}

/// `rows` drawn in a window, settled; their timeline.
fn drawn(
    rows: Vec<crate::model::chat::timeline::Row>,
    cx: &mut TestAppContext,
) -> Entity<SessionTimeline> {
    cx.update(gpui_component::init);
    let timeline = cx.new(|_| {
        SessionTimeline::with_rows(
            fixtures::session(),
            rows,
            Vec::new(),
            Some(fixtures::idle_detail()),
        )
    });
    let shown = timeline.clone();
    let (_, window) = cx.add_window_view(|_, _| Rows(shown));
    // The clamp is known once a frame painted; the view draws again then.
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }
    timeline
}

#[gpui::test]
fn a_long_prompt_is_clamped_and_a_short_one_isnt(cx: &mut TestAppContext) {
    let long = (1..=40).fold(String::new(), |mut log, n| {
        let _ = writeln!(log, "line {n} of the log");
        log
    });
    let short = "Run the Mac check again.";
    let timeline = drawn(
        vec![fixtures::prompt(1, 1, &long), fixtures::prompt(2, 2, short)],
        cx,
    );
    let clamped = |seq: u64, text: &str, cx: &mut TestAppContext| {
        cx.update(|cx| {
            let state = timeline.update(cx, |timeline, cx| {
                timeline.text(
                    ensemblr_core::timeline::TimelineSeq(seq),
                    0,
                    &verbatim(text),
                    cx,
                )
            });
            state.read(cx).is_clamped()
        })
    };
    assert!(long.lines().count() > CLAMP_LINES);
    assert!(clamped(1, &long, cx), "the long prompt isn't cut");
    assert!(!clamped(2, short, cx), "the short prompt is cut");
}

#[gpui::test]
fn every_kind_of_row_draws(cx: &mut TestAppContext) {
    let mut rows = fixtures::kinds();
    rows.extend(fixtures::failures());
    rows.extend(fixtures::subagents());
    rows.extend(fixtures::clamped());
    let count = rows.len();
    let timeline = drawn(rows, cx);
    cx.update(|cx| {
        assert_eq!(timeline.read(cx).rows().len(), count);
    });
}
