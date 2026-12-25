//! The Outputs panel and the turns' Outputs as files come and go: Work files
//! stay out of both but for the panel's own folded section, and a file found
//! gone leaves the panel while its chip in its turn turns off, until the
//! file is back.

use std::fs;
use std::path::{Path, PathBuf};

use concierge_client::{EntryKind, TaskStatus};
use concierge_core::OutputChange;
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{attach, draw, entry, history, shown, task_view};
use crate::model::outputs::OutputList;
use crate::model::rows::Row;
use crate::state::presence::RECHECK;
use crate::ui::task_view::TaskView;

/// The turn of [`history`], then a browser's snapshot Claude kept in a
/// hidden folder of `files`.
fn with_a_work_file(files: &Path) -> Vec<concierge_client::Entry> {
    let snapshot = files.join(".playwright-cli/page-1.yml");
    fs::create_dir_all(snapshot.parent().unwrap()).unwrap();
    fs::write(&snapshot, "- heading \"Form\"").unwrap();
    let mut entries = history(files);
    entries.push(entry(
        7,
        EntryKind::Output {
            path: snapshot,
            change: OutputChange::Created,
            work_file: true,
        },
    ));
    entries
}

/// What the Outputs panel lists now.
fn listed(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> OutputList {
    view.read_with(cx, |view, cx| {
        OutputList::of(
            view.model.read(cx).timeline(),
            view.presence.read(cx).gone(),
            view.model.read(cx).elsewhere_files(),
        )
    })
}

/// Whether each file of the last turn's card is marked gone, by name.
fn chips(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    shown(view, cx)
        .into_iter()
        .filter_map(|row| match row {
            Row::Outputs { files, .. } => Some(files),
            _ => None,
        })
        .flatten()
        .map(|file| {
            let name = file
                .path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (name, file.gone)
        })
        .collect()
}

/// Lets the next check of the files run.
fn recheck(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(RECHECK);
    draw(cx);
}

#[gpui::test]
fn work_files_stay_out_of_the_turn_and_wait_folded_under_the_outputs(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(
        &model,
        with_a_work_file(kept.files.path()),
        TaskStatus::Idle,
        cx,
    );
    draw(cx);

    assert_eq!(
        chips(&view, cx),
        [
            ("chart.png".to_owned(), false),
            ("notes.md".to_owned(), false)
        ]
    );
    let list = listed(&view, cx);
    assert_eq!(list.outputs.len(), 2);
    assert_eq!(list.work_files.len(), 1);
    assert!(cx.debug_bounds("work-files-toggle").is_some());
    assert_eq!(cx.debug_bounds("work-files"), None);
    assert_eq!(panel_rows(&view, cx), 3);

    view.update(cx, TaskView::toggle_work_files);
    draw(cx);
    assert!(cx.debug_bounds("work-files").is_some());
    assert_eq!(panel_rows(&view, cx), 4);
}

/// How many rows the Outputs panel has.
fn panel_rows(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, _| view.panel_rows.len())
}

#[gpui::test]
fn a_task_with_no_work_files_has_no_work_files_section(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);

    assert_eq!(cx.debug_bounds("work-files-toggle"), None);
}

#[gpui::test]
fn a_deleted_output_leaves_the_panel_and_its_chip_turns_off_until_it_is_back(
    cx: &mut TestAppContext,
) {
    let (view, model, cx, kept) = task_view(cx);
    attach(
        &model,
        with_a_work_file(kept.files.path()),
        TaskStatus::Idle,
        cx,
    );
    draw(cx);
    assert_eq!(cx.debug_bounds("gone-output"), None);

    let chart = kept.files.path().join("chart.png");
    let picture = fs::read(&chart).unwrap();
    fs::remove_file(&chart).unwrap();
    fs::remove_dir_all(kept.files.path().join(".playwright-cli")).unwrap();
    recheck(cx);

    assert_eq!(
        chips(&view, cx),
        [
            ("chart.png".to_owned(), true),
            ("notes.md".to_owned(), false)
        ]
    );
    let list = listed(&view, cx);
    assert_eq!(list.outputs, [kept.files.path().join("notes.md")]);
    assert_eq!(list.work_files, Vec::<PathBuf>::new());
    // A missing file takes no place in the grid's first row: it waits
    // behind Show all, after the file that is there.
    assert_eq!(cx.debug_bounds("gone-output"), None);
    let show_all = cx.debug_bounds("outputs-toggle-0").unwrap();
    cx.simulate_click(show_all.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(cx.debug_bounds("gone-output").is_some());
    assert_eq!(cx.debug_bounds("work-files-toggle"), None);

    fs::write(&chart, picture).unwrap();
    recheck(cx);

    assert_eq!(
        chips(&view, cx),
        [
            ("chart.png".to_owned(), false),
            ("notes.md".to_owned(), false)
        ]
    );
    assert_eq!(listed(&view, cx).outputs.len(), 2);
    assert_eq!(cx.debug_bounds("gone-output"), None);
}
