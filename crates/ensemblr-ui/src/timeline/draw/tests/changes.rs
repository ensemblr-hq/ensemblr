//! A turn's diff summary: its head, the chips that fit, and the rows once
//! shown whole.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Modifiers, TestAppContext, VisualTestContext};

use super::super::Column;
use super::super::changes::chips_that_fit;
use super::{FileGrid, line, selector};
use crate::timeline::actions::{Actions, FileAction, FilesPress};
use crate::timeline::model::{Changes, Entry, FileDiff, Line};
use crate::timeline::preset::Preset;

/// What the app was asked, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    Open(PathBuf),
    Files(FilesPress),
    Restore,
}

/// A turn's diff summary of `count` files, the first two named alike.
fn diff(count: usize, all: bool, restore: bool) -> Line {
    let files = (0..count)
        .map(|n| FileDiff {
            path: match n {
                0 => "crates/a/src/mod.rs".into(),
                1 => "crates/b/src/mod.rs".into(),
                n => format!("crates/a/src/f{n}.rs").into(),
            },
            added: 10 + n,
            removed: n,
        })
        .collect();
    line(
        "d",
        Entry::Changes(Changes::Diff {
            files,
            all,
            restore,
        }),
    )
}

/// Actions that note what they were asked into `asked`.
fn noting(asked: &Rc<RefCell<Vec<Asked>>>) -> Actions {
    let (open, files, restore) = (Rc::clone(asked), Rc::clone(asked), Rc::clone(asked));
    Actions {
        file: Some(Rc::new(move |_, path, action, _, _| {
            assert_eq!(action, FileAction::Open);
            open.borrow_mut().push(Asked::Open(path.to_path_buf()));
        })),
        files: Some(Rc::new(move |_, press, _, _| {
            files.borrow_mut().push(Asked::Files(press));
        })),
        restore: Some(Rc::new(move |_, _, _| {
            restore.borrow_mut().push(Asked::Restore);
        })),
        ..Actions::default()
    }
}

/// `line` drawn `width` wide under `actions`, measured and fitted: the first
/// frame measures the column, the second fits the chips to it.
fn drawn(
    cx: &mut TestAppContext,
    line: Line,
    actions: Actions,
    width: f32,
) -> &mut VisualTestContext {
    cx.update(gpui_component::init);
    let column = Column::new(Preset::ensemblr(), actions);
    let (_, cx) = cx.add_window_view(|_, _| FileGrid {
        column,
        line,
        width,
    });
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }
    cx
}

/// Whether the debug selector `name` drew.
fn has(cx: &mut VisualTestContext, name: &str) -> bool {
    cx.debug_bounds(selector(name.to_owned())).is_some()
}

#[test]
fn chips_fill_the_room_to_four_and_keep_room_for_more() {
    let widths = [100.; 6];
    let more = |_| 60.;
    assert_eq!(chips_that_fit(&widths, more, 1000.), 4);
    assert_eq!(chips_that_fit(&widths, more, 384.), 3);
    assert_eq!(chips_that_fit(&widths, more, 383.), 2);
    assert_eq!(chips_that_fit(&widths, more, 10.), 1);
}

#[test]
fn chips_need_no_more_chip_when_none_are_left() {
    assert_eq!(chips_that_fit(&[50., 50., 50.], |_| 60., 166.), 3);
    assert_eq!(chips_that_fit(&[50., 50., 50.], |_| 60., 165.), 1);
    assert_eq!(chips_that_fit(&[50.], |_| 60., 10.), 1);
}

#[gpui::test]
fn a_folded_summary_draws_chips_and_the_rest_as_more(cx: &mut TestAppContext) {
    let actions = noting(&Rc::default());
    let cx = drawn(cx, diff(13, false, true), actions, 900.);
    assert!(has(cx, "diff-heading-d"));
    assert!(has(cx, "diff-restore-d"));
    assert!(has(cx, "diff-chip-d-3"));
    assert!(!has(cx, "diff-chip-d-4"));
    assert!(has(cx, "diff-more-d"));
    assert!(!has(cx, "diff-row-d-0"));
}

#[gpui::test]
fn the_chip_row_never_wraps_or_leaves_the_column(cx: &mut TestAppContext) {
    for width in [320., 480., 900.] {
        let actions = noting(&Rc::default());
        let cx = drawn(cx, diff(13, false, true), actions, width);
        let block = cx.debug_bounds("diff-d").expect("the block");
        let first = cx.debug_bounds("diff-chip-d-0").expect("a chip");
        let more = cx.debug_bounds("diff-more-d").expect("more");
        assert_eq!(first.top(), more.top(), "{width}: one row");
        assert!(
            more.right() <= block.right(),
            "{width}: {more:?} in {block:?}"
        );
    }
}

#[gpui::test]
fn a_summary_that_fits_has_no_more_chip(cx: &mut TestAppContext) {
    let actions = noting(&Rc::default());
    let cx = drawn(cx, diff(3, false, false), actions, 900.);
    assert!(has(cx, "diff-chip-d-2"));
    assert!(!has(cx, "diff-more-d"));
    assert!(!has(cx, "diff-restore-d"));
}

#[gpui::test]
fn each_control_asks_the_app_its_own_thing(cx: &mut TestAppContext) {
    let asked: Rc<RefCell<Vec<Asked>>> = Rc::default();
    let cx = drawn(cx, diff(13, false, true), noting(&asked), 900.);
    for name in [
        "diff-restore-d",
        "diff-chip-d-1",
        "diff-more-d",
        "diff-heading-d",
    ] {
        let at = cx.debug_bounds(name).expect(name).center();
        cx.simulate_click(at, Modifiers::default());
    }
    assert_eq!(
        *asked.borrow(),
        [
            Asked::Restore,
            Asked::Open(PathBuf::from("crates/b/src/mod.rs")),
            Asked::Files(FilesPress::Heading),
            Asked::Files(FilesPress::Heading),
        ]
    );
}

#[gpui::test]
fn restore_sits_outside_the_toggle(cx: &mut TestAppContext) {
    let actions = noting(&Rc::default());
    let cx = drawn(cx, diff(13, false, true), actions, 480.);
    let toggle = cx.debug_bounds("diff-heading-d").expect("toggle");
    let restore = cx.debug_bounds("diff-restore-d").expect("restore");
    assert!(
        toggle.right() <= restore.left(),
        "{toggle:?} then {restore:?}"
    );
}

#[gpui::test]
fn an_opened_summary_draws_a_row_per_file_and_folds_from_its_end(cx: &mut TestAppContext) {
    let asked: Rc<RefCell<Vec<Asked>>> = Rc::default();
    let cx = drawn(cx, diff(13, true, true), noting(&asked), 900.);
    assert!(has(cx, "diff-row-d-12"));
    assert!(!has(cx, "diff-chip-d-0"));
    assert!(!has(cx, "diff-more-d"));
    let end = cx.debug_bounds("outputs-toggle-d").expect("Show fewer");
    cx.simulate_click(end.center(), Modifiers::default());
    assert_eq!(*asked.borrow(), [Asked::Files(FilesPress::End)]);
}

#[gpui::test]
fn a_short_opened_summary_has_no_show_fewer_line(cx: &mut TestAppContext) {
    let actions = noting(&Rc::default());
    let cx = drawn(cx, diff(8, true, false), actions, 900.);
    assert!(has(cx, "diff-row-d-7"));
    assert!(!has(cx, "outputs-toggle-d"));
}

#[gpui::test]
fn a_summary_without_an_app_draws_its_chips_and_presses_nothing(cx: &mut TestAppContext) {
    let cx = drawn(cx, diff(13, true, true), Actions::default(), 900.);
    assert!(has(cx, "diff-chip-d-0"));
    assert!(has(cx, "diff-more-d"));
    assert!(!has(cx, "diff-heading-d"));
    assert!(!has(cx, "diff-restore-d"));
    assert!(!has(cx, "diff-row-d-0"));
}

#[gpui::test]
fn every_control_of_the_block_is_at_least_a_dense_control_tall(cx: &mut TestAppContext) {
    let floor = gpui::px(crate::parts::DENSE_CONTROL);
    let actions = noting(&Rc::default());
    let cx = drawn(cx, diff(13, false, true), actions, 900.);
    for name in [
        "diff-heading-d",
        "diff-restore-d",
        "diff-chip-d-0",
        "diff-more-d",
    ] {
        let height = cx.debug_bounds(name).expect(name).size.height;
        assert!(height >= floor, "{name} is {height} tall");
    }
    let cx = drawn(cx, diff(13, true, true), noting(&Rc::default()), 900.);
    for name in ["diff-row-d-0", "outputs-toggle-d"] {
        let height = cx.debug_bounds(name).expect(name).size.height;
        assert!(height >= floor, "{name} is {height} tall");
    }
}
