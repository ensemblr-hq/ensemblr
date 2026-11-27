use std::time::Duration;

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, px,
};

use super::questions;
use crate::timeline::actions::Actions;
use crate::timeline::draw::Column;
use crate::timeline::model::{Answered, Asked, Id, Questions};
use crate::timeline::preset::Preset;

/// `questions` drawn alone in a column `width` px wide.
struct Panel {
    column: Column,
    questions: Questions,
    width: f32,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::div().w(px(self.width)).child(questions(
            &self.column,
            &Id::new("q", 1),
            &self.questions,
            cx,
        ))
    }
}

fn asked(question: &str, picks: &[&str]) -> Asked {
    Asked {
        header: Some("Store".into()),
        question: question.to_owned().into(),
        picks: picks.iter().map(|pick| (*pick).to_owned().into()).collect(),
        notes: None,
    }
}

fn answered(asked: Vec<Asked>, declined: bool) -> Questions {
    Questions::Answered(Answered {
        title: "You answered 2 questions".into(),
        asked,
        declined,
        took: Some(Duration::from_secs(12)),
    })
}

/// The height of `questions` drawn `width` px wide.
fn height_at(cx: &mut TestAppContext, questions: &Questions, width: f32) -> f32 {
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Panel {
            column: Column::new(Preset::ensemblr(), Actions::default()),
            questions: questions.clone(),
            width,
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    f32::from(
        cx.debug_bounds("answered-q")
            .expect("the panel draws")
            .size
            .height,
    )
}

#[gpui::test]
fn a_long_question_wraps_instead_of_being_cut(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let long = "Where should the timeline's attachments live once a Session closes, and who \
                keeps the copy when the Workspace is archived and the worktree is deleted?";
    let panel = answered(vec![asked(long, &["In the store"])], false);
    let wide = height_at(cx, &panel, 900.);
    let narrow = height_at(cx, &panel, 320.);
    assert!(
        narrow > wide + 30.,
        "narrow {narrow} should wrap past wide {wide}"
    );
}

#[gpui::test]
fn every_pick_of_a_multi_select_has_its_own_line(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let one = height_at(cx, &answered(vec![asked("Which?", &["a"])], false), 600.);
    let three = height_at(
        cx,
        &answered(vec![asked("Which?", &["a", "b", "c"])], false),
        600.,
    );
    assert!(three > one + 40., "three picks {three} against one {one}");
}

#[gpui::test]
fn a_blank_answer_says_so_and_a_declined_set_is_the_head_alone(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let blank = height_at(cx, &answered(vec![asked("Which?", &[])], false), 600.);
    let declined = height_at(cx, &answered(Vec::new(), true), 600.);
    assert!(blank > declined + 40., "blank {blank}, declined {declined}");
    assert!(declined < 40., "the head alone is one line, got {declined}");
}
