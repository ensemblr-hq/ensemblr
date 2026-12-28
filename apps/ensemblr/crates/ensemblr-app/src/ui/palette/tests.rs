//! Tests of the palette's view: its field, its rows and what a pick opens.

use ensemblr_client::ReviewFailure;
use gpui::{App, AppContext as _, Entity, TestAppContext, VisualTestContext};

use crate::model::View;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::fake_daemon::wait_until_window;
use crate::state::layout::Layout;
use crate::state::palette::Palette;
use crate::state::review::code_doc::Content;
use crate::ui::main_window::MainWindow;

#[gpui::test]
fn the_palette_opens_with_its_field_taking_the_keys(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    let view = window.update(|window, cx| {
        let app = cx.new(|_| AppState::offline());
        let layout = cx.new(|_| Layout::in_memory());
        let palette = cx.new(|cx| Palette::new(app.clone(), None, cx));
        super::show(&app, &layout, &palette, window, cx)
    });
    window.run_until_parked();
    window.simulate_input("rename");
    window.run_until_parked();
    let typed = window.update(|_, cx| view.read(cx).input.read(cx).value().to_string());
    assert_eq!(typed, "rename");
}

#[test]
fn workspace_rows_take_two_lines_and_the_list_fits_what_shows() {
    use crate::model::palette::{Group, Item, Line, Row};
    use crate::model::workspaces::testing::workspace_id;
    let heading = Line::Heading(Group::Workspaces);
    let workspace = Line::Row(Row::plain(Item::Workspace(workspace_id(1)), "Fix".into()));
    assert!(super::line_height(&workspace) > super::line_height(&heading));
    let lines = vec![heading, workspace];
    let sum = super::line_height(&lines[0]) + super::line_height(&lines[1]);
    assert!((super::list_height(&lines) - sum).abs() < f32::EPSILON);
    assert!((super::list_height(&[]) - super::ROW).abs() < f32::EPSILON);
}

/// Picks `src/lib.rs` of Workspace 1 with Enter from the palette's recent
/// files, over the Board with Workspace 2 selected. The daemon answers a
/// read of a text with `read`, and places its socket beside `dir`. Returns
/// the app, the Main window's root and its context.
fn pick_a_recent_file<'a>(
    dir: &str,
    read: serde_json::Value,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<gpui::base::Root>,
    &'a mut VisualTestContext,
) {
    use ensemblr_core::paths::Places;
    use gpui::base::Root;
    use serde_json::json;

    use crate::model::palette::Pick;
    use crate::model::workspaces::testing::{project, workspace};
    use crate::runtime::{self, Io};
    use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
    use crate::state::prefs::Prefs;

    FakeDaemon::allow(cx);
    let workspaces = json!([workspace(1, 1, "One"), workspace(2, 1, "Two")]);
    let projects = json!([project(1, "ensemblr")]);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("review") if request["review"] == "read_text" => read.clone(),
        Some("subscribe_workspaces") => json!({"ok": {
            "type": "workspaces_subscribed",
            "projects": projects,
            "workspaces": workspaces,
            "sessions": [],
            "harnesses": [],
        }}),
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(dir);
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| Prefs::offline(&app, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().live().count() == 2)
    });
    app.update(cx, |app, cx| {
        app.select(workspace_id(2), cx);
        app.show(View::Board, cx);
    });
    layout.update(cx, |layout, cx| {
        let pick = Pick::File {
            workspace: workspace_id(1),
            path: "src/lib.rs".to_owned(),
        };
        layout.update(|saved| saved.palette_recent = vec![pick], cx);
    });
    let (root, cx) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
        Root::new(main, window, cx)
    });
    cx.run_until_parked();

    cx.update(|window, cx| super::open(&app, &layout, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    (app, root, cx)
}

/// The Main window inside the test window's `root`, read through `cx`.
fn main_of(root: &Entity<gpui::base::Root>, cx: &App) -> Entity<MainWindow> {
    root.read(cx)
        .view()
        .clone()
        .downcast::<MainWindow>()
        .expect("the root holds the Main window")
}

#[gpui::test]
fn picking_a_recent_file_from_the_board_opens_it_in_its_workspace(cx: &mut TestAppContext) {
    use ensemblr_core::RepoPath;

    let (app, root, cx) = pick_a_recent_file(
        "ensemblr-app-test-palette-file",
        crate::state::fake_daemon::done(),
        cx,
    );

    cx.update(|_, cx| {
        assert_eq!(app.read(cx).view(), View::Workspace);
        assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
        let main = main_of(&root, cx);
        let tabs = main.read(cx).chat().read(cx).current().unwrap().read(cx);
        assert_eq!(tabs.workspace(), workspace_id(1));
        let preview = tabs.previews().shown_preview().unwrap();
        assert_eq!(
            preview.path(),
            Some(&RepoPath::parse("src/lib.rs").unwrap())
        );
    });
}

#[gpui::test]
fn a_recent_file_that_is_gone_opens_a_tab_that_says_so(cx: &mut TestAppContext) {
    use ensemblr_core::RepoPath;

    let gone = serde_json::json!({"err": {
        "code": "review",
        "review": "not_a_file",
        "path": "src/lib.rs",
    }});
    let (_, root, cx) = pick_a_recent_file("ensemblr-app-test-palette-gone", gone, cx);
    let said = crate::strings::review::failure(&ReviewFailure::NotAFile {
        path: RepoPath::parse("src/lib.rs").unwrap(),
    });

    wait_until_window(cx, |cx| {
        cx.update(|_, cx| {
            let main = main_of(&root, cx);
            let surface = main.read(cx).chat().read(cx).surface().cloned();
            surface.is_some_and(|surface| {
                matches!(
                    surface.read(cx).doc().read(cx).content(),
                    Content::Failed(why) if why.as_ref() == said
                )
            })
        })
    });
}
