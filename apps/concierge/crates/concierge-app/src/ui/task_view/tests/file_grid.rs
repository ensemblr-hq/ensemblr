//! A turn's Outputs as the history's file grid: more than fit its first
//! row fold to it, by how many files the turn made and how wide the column
//! is; a press shows them all or folds them again; and each turn keeps
//! what the user chose while the history lays itself out again.

use std::path::Path;

use concierge_client::{Author, Entry, EntryKind, TaskStatus, Update};
use concierge_core::OutputChange;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use image::{Rgba, RgbaImage};

use super::{attach, draw, entry, shown, task_view};
use crate::model::rows::Row;
use crate::state::task::TaskFeed;
use crate::ui::task_view::TaskView;

/// Turns in `files`: for each count, the user asks, Claude answers, and the
/// turn made that many pictures.
fn turns(files: &Path, counts: &[usize]) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut sequence = 0;
    let mut next = || {
        sequence += 1;
        sequence
    };
    for (turn, count) in counts.iter().enumerate() {
        let message = |author, text: &str| EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        };
        entries.push(entry(next(), message(Author::User, "Make the icons")));
        entries.push(entry(next(), message(Author::Claude, "Here they are.")));
        for n in 0..*count {
            let path = files.join(format!("icon-{turn}-{n}.png"));
            RgbaImage::from_pixel(64, 64, Rgba([40, 120, 220, 255]))
                .save(&path)
                .unwrap();
            entries.push(entry(
                next(),
                EntryKind::Output {
                    path,
                    change: OutputChange::Created,
                    work_file: false,
                },
            ));
        }
    }
    entries
}

/// Each turn's Outputs row: its turn, and whether all its files show.
fn grids(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> Vec<(usize, bool)> {
    shown(view, cx)
        .into_iter()
        .filter_map(|row| match row {
            Row::Outputs { turn, all, .. } => Some((turn, all)),
            _ => None,
        })
        .collect()
}

/// Draws the window `width` wide.
fn resize(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(900.)));
    draw(cx);
}

/// The debug selector of the control under the grid of the turn `turn`.
fn toggle_of(turn: usize) -> &'static str {
    // A test asks for a handful; the lookup wants them for good.
    format!("outputs-toggle-{turn}").leak()
}

/// Whether the grid of the turn `turn` draws folded: its first row alone,
/// with its control under it.
fn folded(turn: usize, cx: &mut VisualTestContext) -> bool {
    let control = cx.debug_bounds(toggle_of(turn));
    let first = cx.debug_bounds("outputs-first-0");
    control.is_some() && first.is_some()
}

/// Presses the control under the grid of the turn `turn`.
fn press(turn: usize, cx: &mut VisualTestContext) {
    let control = cx
        .debug_bounds(toggle_of(turn))
        .expect("a grid that folds has its control");
    cx.simulate_click(control.center(), Modifiers::default());
    draw(cx);
}

#[gpui::test]
fn three_pictures_fold_only_in_a_column_too_narrow_for_them(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, turns(kept.files.path(), &[3]), TaskStatus::Idle, cx);
    // The column is 720 at most: at 1280 and at 2560 it holds three.
    for wide in [2560., 1280.] {
        resize(wide, cx);
        assert!(!folded(0, cx), "{wide}");
        assert!(cx.debug_bounds("outputs-toggle-0").is_none(), "{wide}");
    }
    // A narrow window's column holds two, so the third waits.
    resize(560., cx);
    assert!(folded(0, cx));
}

#[gpui::test]
fn twelve_pictures_fold_at_every_width(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(
        &model,
        turns(kept.files.path(), &[12]),
        TaskStatus::Idle,
        cx,
    );
    for width in [2560., 1280., 560.] {
        resize(width, cx);
        assert!(folded(0, cx), "{width}");
    }
}

#[gpui::test]
fn the_control_shows_all_the_files_and_folds_them_again(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(
        &model,
        turns(kept.files.path(), &[12]),
        TaskStatus::Idle,
        cx,
    );
    resize(1280., cx);
    assert_eq!(grids(&view, cx), [(0, false)]);
    press(0, cx);
    assert_eq!(grids(&view, cx), [(0, true)]);
    assert!(cx.debug_bounds("outputs-first-0").is_none());
    assert!(cx.debug_bounds("outputs-toggle-0").is_some(), "Show fewer");
    press(0, cx);
    assert_eq!(grids(&view, cx), [(0, false)]);
    assert!(folded(0, cx));
}

#[gpui::test]
fn the_heading_folds_and_unfolds_its_grid_too(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    // Five pictures: two rows, so the heading stays in view whole.
    attach(&model, turns(kept.files.path(), &[5]), TaskStatus::Idle, cx);
    resize(1280., cx);
    let heading = cx.debug_bounds("outputs-heading-0").unwrap();
    cx.simulate_click(heading.center(), Modifiers::default());
    draw(cx);
    assert_eq!(grids(&view, cx), [(0, true)]);
    let heading = cx.debug_bounds("outputs-heading-0").unwrap();
    cx.simulate_click(heading.center(), Modifiers::default());
    draw(cx);
    assert_eq!(grids(&view, cx), [(0, false)]);
}

#[gpui::test]
fn each_turn_keeps_its_choice_as_the_history_lays_out_again(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(
        &model,
        turns(kept.files.path(), &[12, 12]),
        TaskStatus::Idle,
        cx,
    );
    resize(1280., cx);
    let [(first, false), (second, false)] = grids(&view, cx)[..] else {
        panic!("two folded grids: {:?}", grids(&view, cx));
    };
    view.update(cx, |view, cx| {
        let row = view
            .history
            .rows()
            .iter()
            .position(|row| matches!(row, Row::Outputs { turn, .. } if *turn == first))
            .unwrap();
        view.toggle_all_files((first, row), false, cx);
    });
    draw(cx);
    // The history lays itself out again, as it does when the Task moves
    // on, and across a resize: the first turn still shows all, the second
    // is still folded.
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Idle,
            }),
            cx,
        );
    });
    resize(560., cx);
    resize(1280., cx);
    assert_eq!(grids(&view, cx), [(first, true), (second, false)]);
}
