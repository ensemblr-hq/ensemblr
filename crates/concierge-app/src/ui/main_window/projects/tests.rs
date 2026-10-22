use concierge_client::ProjectInfo;
use concierge_core::ProjectId;
use gpui::{AppContext as _, Entity, TestAppContext};

use super::MainWindow;
use crate::model::selection::Selection;
use crate::runtime::{self, Io};
use crate::state::app::AppState;

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

fn window<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> (Entity<MainWindow>, &'a mut gpui::VisualTestContext) {
    cx.update(gpui_component::init);
    let mut main: Option<Entity<MainWindow>> = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
        main = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    (main.unwrap(), cx)
}

#[gpui::test]
fn a_blank_project_name_sends_nothing_and_keeps_the_box_open(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let (main, cx) = window(&app, cx);

    main.update_in(cx, MainWindow::start_naming);
    let input = main.read_with(cx, |main, _| main.naming.as_ref().unwrap().input.clone());
    input.update_in(cx, |input, window, cx| input.set_value("   ", window, cx));
    main.update(cx, MainWindow::finish_naming);

    assert!(main.read_with(cx, |main, _| main.naming.is_some()));
    assert_eq!(
        app.read_with(cx, |app, _| app.error().map(str::to_owned)),
        None
    );

    input.update_in(cx, |input, window, cx| input.set_value("Taxes", window, cx));
    main.update(cx, MainWindow::finish_naming);

    // The name went to the daemon, which isn't there.
    assert!(main.read_with(cx, |main, _| main.naming.is_none()));
    assert_eq!(
        app.read_with(cx, |app, _| app.error().map(str::to_owned)),
        Some("Concierge isn't connected to its daemon.".to_owned())
    );
}

#[gpui::test]
fn a_project_opens_on_its_screen_and_its_screen_goes_when_it_does(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let id: ProjectId = PROJECT.parse().unwrap();
    let taxes = ProjectInfo {
        id,
        name: "Taxes".to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        conflicts: Vec::new(),
    };
    app.update(cx, |app, cx| app.projects_loaded(vec![taxes], cx));
    let (main, cx) = window(&app, cx);

    app.update(cx, |app, cx| app.select_project(id, cx));
    cx.run_until_parked();
    let shown = main.read_with(cx, |main, cx| {
        main.project_view().map(|view| view.read(cx).project(cx))
    });
    assert_eq!(shown, Some(id));

    // Deleted by another client: the next list doesn't have it.
    app.update(cx, |app, cx| app.projects_loaded(Vec::new(), cx));
    cx.run_until_parked();
    assert!(main.read_with(cx, |main, _| main.project_view().is_none()));
    assert_eq!(app.read_with(cx, |app, _| app.selection()), None);
}

// The row's `on_click` calls `AppState::select_project` and the fold
// button's calls `AppState::toggle_project`; these call them as the
// handlers do, because gpui's test windows don't lay the sidebar out
// where a simulated click could find the row.
#[gpui::test]
fn a_click_on_a_projects_row_opens_its_screen_and_doesnt_fold_it(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let id: ProjectId = PROJECT.parse().unwrap();
    let (_main, cx) = window(&app, cx);

    app.update(cx, |app, cx| app.select_project(id, cx));

    assert_eq!(
        app.read_with(cx, |app, _| app.selection()),
        Some(Selection::Project(id))
    );
    assert!(!app.read_with(cx, |app, _| app.layout().project_collapsed(id)));
}

#[gpui::test]
fn the_fold_button_folds_a_project_and_brings_it_back_without_opening_it(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let id: ProjectId = PROJECT.parse().unwrap();
    let (_main, cx) = window(&app, cx);

    app.update(cx, |app, cx| app.toggle_project(id, cx));
    assert!(app.read_with(cx, |app, _| app.layout().project_collapsed(id)));
    assert_eq!(app.read_with(cx, |app, _| app.selection()), None);

    app.update(cx, |app, cx| app.toggle_project(id, cx));
    assert!(!app.read_with(cx, |app, _| app.layout().project_collapsed(id)));
    assert_eq!(app.read_with(cx, |app, _| app.selection()), None);
}

#[gpui::test]
fn a_new_automation_started_from_a_project_runs_in_it_and_isnt_an_edit(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let id: ProjectId = PROJECT.parse().unwrap();
    let (main, cx) = window(&app, cx);

    app.update(cx, |app, cx| app.start_new_automation_in(Some(id), cx));
    cx.run_until_parked();

    let model = main.read_with(cx, |main, cx| {
        main.automation_view().unwrap().read(cx).model().clone()
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.draft().project, Some(id));
        assert!(!model.has_unsaved_changes());
    });
}

#[gpui::test]
fn a_blank_or_unchanged_project_name_sends_nothing_and_a_new_one_goes_out(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let id: ProjectId = PROJECT.parse().unwrap();
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![ProjectInfo {
                id,
                name: "Taxes".to_owned(),
                folders: Vec::new(),
                read_only: Vec::new(),
                conflicts: Vec::new(),
                places: Vec::new(),
            }],
            cx,
        );
    });
    let (main, cx) = window(&app, cx);
    let rename = |value: &'static str, cx: &mut gpui::VisualTestContext| {
        main.update_in(cx, |main, window, cx| {
            main.start_renaming_project(id, window, cx);
        });
        let input = main.read_with(cx, |main, _| {
            main.renaming_project.as_ref().unwrap().input.clone()
        });
        input.update_in(cx, |input, window, cx| input.set_value(value, window, cx));
        main.update(cx, MainWindow::finish_renaming_project);
        assert!(main.read_with(cx, |main, _| main.renaming_project.is_none()));
    };

    rename("   ", cx);
    rename(" Taxes ", cx);
    assert_eq!(
        app.read_with(cx, |app, _| app.error().map(str::to_owned)),
        None
    );

    // The new name went to the daemon, which isn't there.
    rename("Taxes 2026", cx);
    assert_eq!(
        app.read_with(cx, |app, _| app.error().map(str::to_owned)),
        Some("Concierge isn't connected to its daemon.".to_owned())
    );
}
