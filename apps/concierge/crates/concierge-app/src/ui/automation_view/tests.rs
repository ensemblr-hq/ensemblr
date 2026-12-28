use crate::state::automation::tests::automation_id;
use concierge_client::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, TaskStatus, TriggerSpec,
};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{AutomationView, bind_keys};
use crate::model::automations::RUN_STATES;
use crate::model::automations::tabs::AutomationTab;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::automation::AutomationModel;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

/// The key that moves the cursor to the end of the editor's text: Ctrl+End on
/// Linux, ⌘↓ on a Mac.
const END_OF_TEXT: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

/// The fixture Automation named `name` that sends `prompt`, without Folders
/// and not yet due.
fn receipts(name: &str, prompt: &str) -> AutomationInfo {
    let base = crate::state::automation::tests::receipts();
    AutomationInfo {
        slug: concierge_core::Slug::of(name).to_string(),
        spec: AutomationSpec {
            name: name.to_owned(),
            prompt: prompt.to_owned(),
            folders: Vec::new(),
            ..base.spec.clone()
        },
        next_run: None,
        ..base
    }
}

/// The editor of `saved`, or of a new Automation for `None`, in a window
/// of its own with the screen's keys bound and the keyboard in it, with the
/// app it reads and the runtime the app's I/O runs on.
fn editor(
    saved: Option<AutomationInfo>,
    prepare: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
    cx: &mut TestAppContext,
) -> (
    Entity<AutomationView>,
    Entity<AutomationModel>,
    Entity<AppState>,
    &mut VisualTestContext,
    Runtime,
) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    cx.update(|cx| {
        gpui_component::init(cx);
        bind_keys(cx);
    });
    let app = cx.new(|_| AppState::new(io));
    let id = saved.as_ref().map(|info| info.id);
    app.update(cx, |app, cx| {
        app.automations_loaded(saved.into_iter().collect(), cx);
        prepare(app, cx);
    });
    let mut shown: Option<(Entity<AutomationView>, Entity<AutomationModel>)> = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let model = cx.new(|cx| AutomationModel::new(app.clone(), id, cx));
        let view = cx.new(|cx| AutomationView::new(model.clone(), app.clone(), window, cx));
        view.update(cx, |view, cx| view.focus_first(window, cx));
        shown = Some((view.clone(), model));
        gpui::base::Root::new(view, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let (view, model) = shown.unwrap();
    (view, model, app, cx, runtime)
}

fn tab(view: &Entity<AutomationView>, cx: &VisualTestContext) -> AutomationTab {
    view.read_with(cx, |view, _| view.tab())
}

#[gpui::test]
fn the_form_shows_the_draft_whoever_changed_it(cx: &mut TestAppContext) {
    let (view, model, app, cx, _runtime) =
        editor(Some(receipts("Receipts", "Sort them")), |_, _| {}, cx);
    let texts = |cx: &VisualTestContext| view.read_with(cx, AutomationView::texts);
    assert_eq!(
        texts(cx),
        ("Receipts".into(), "Sort them".into(), "0 9 * * MON".into())
    );

    // A change from another client reaches a form with nothing typed.
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts("Receipts 2026", "Sort them by month")], cx);
    });
    cx.run_until_parked();
    assert_eq!(
        texts(cx),
        (
            "Receipts 2026".into(),
            "Sort them by month".into(),
            "0 9 * * MON".into()
        )
    );

    // A draft changed by anything but typing shows in the boxes too.
    model.update(cx, |model, cx| {
        model.edit(|draft| draft.schedule = "*/5 * * * *".to_owned(), cx);
    });
    cx.run_until_parked();
    assert_eq!(texts(cx).2, "*/5 * * * *");
}

/// The same Automation accepts edits again after its restart question closes.
#[gpui::test]
fn a_restart_question_pauses_automation_edits(cx: &mut TestAppContext) {
    use concierge_client::{UpdatePolicy, UpdateSnapshot, UpdateState};
    let (_, model, app, window, _runtime) =
        editor(Some(receipts("Receipts", "Sort them")), |_, _| {}, cx);
    window.update(|window, cx| {
        let snapshot = UpdateSnapshot {
            policy: UpdatePolicy::SelfUpdating,
            automatic_updates: true,
            state: UpdateState::Ready {
                version: "4.0".into(),
            },
            last_install_error: None,
        };
        app.update(cx, |app, cx| app.preview_updates(snapshot, cx));
        let controls = app.read(cx).updates().unwrap().clone();
        controls.update(cx, |controls, cx| {
            controls.preview_confirmation(2, window.window_handle(), cx);
        });
    });
    window.run_until_parked();
    model.update(window, |model, cx| {
        model.edit(|draft| draft.name = "Too late".into(), cx);
    });
    assert_eq!(
        model.read_with(window, |model, _| model.draft().name.clone()),
        "Receipts"
    );
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    model.update(window, |model, cx| {
        model.edit(|draft| draft.name = "My receipts".into(), cx);
    });
    assert_eq!(
        model.read_with(window, |model, _| model.draft().name.clone()),
        "My receipts"
    );
}

#[gpui::test]
fn a_new_automation_opens_on_its_prompt_with_the_keyboard_in_its_name(cx: &mut TestAppContext) {
    let (view, _model, _app, cx, _runtime) = editor(None, |_, _| {}, cx);

    assert_eq!(tab(&view, cx), AutomationTab::Prompt);
    cx.simulate_input("Weekly receipts");
    assert_eq!(
        view.read_with(cx, AutomationView::texts).0,
        "Weekly receipts"
    );
}

#[gpui::test]
fn a_saved_automation_opens_on_the_tab_it_last_showed(cx: &mut TestAppContext) {
    let (view, _model, app, cx, _runtime) = editor(
        Some(receipts("Receipts", "Sort them")),
        |app, cx| app.show_automation_tab(automation_id(), AutomationTab::Runs, cx),
        cx,
    );
    assert_eq!(tab(&view, cx), AutomationTab::Runs);

    cx.simulate_keystrokes("secondary-2");
    assert_eq!(tab(&view, cx), AutomationTab::Settings);
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.layout().automation_tab(automation_id()),
            AutomationTab::Settings
        );
    });
}

#[gpui::test]
fn edits_survive_switching_tabs_and_the_save_keys_save_them(cx: &mut TestAppContext) {
    let (view, model, _app, cx, _runtime) =
        editor(Some(receipts("Receipts", "Sort them")), |_, _| {}, cx);
    // A saved prompt opens to read, the keyboard on it; Enter gives the
    // editor the keyboard at the end of the text.
    assert!(reading(cx));
    cx.simulate_keystrokes("enter");
    assert!(!reading(cx));
    cx.simulate_input(" by month");

    // The keys work from inside the editor too.
    cx.simulate_keystrokes("secondary-2");
    assert_eq!(tab(&view, cx), AutomationTab::Settings);
    for keys in ["secondary-3", "secondary-4", "secondary-1"] {
        cx.simulate_keystrokes(keys);
    }
    // Back on the Prompt tab the editor still has the keyboard.
    assert_eq!(tab(&view, cx), AutomationTab::Prompt);
    assert!(!reading(cx));
    cx.simulate_keystrokes(END_OF_TEXT);
    cx.simulate_input(" and year");
    assert_eq!(
        view.read_with(cx, AutomationView::texts).1,
        "Sort them by month and year"
    );
    model.read_with(cx, |model, _| {
        assert_eq!(model.draft().prompt, "Sort them by month and year");
        assert!(model.is_dirty());
    });

    // No daemon here: the save goes out and is refused for that.
    cx.simulate_keystrokes("secondary-s");
    cx.run_until_parked();
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(crate::state::app::NOT_CONNECTED.get()));
        assert_eq!(model.draft().prompt, "Sort them by month and year");
    });
}

#[gpui::test]
fn typing_in_a_saved_prompts_reading_edits_it_where_the_text_ends(cx: &mut TestAppContext) {
    let (view, model, _app, cx, _runtime) =
        editor(Some(receipts("Receipts", "Sort them")), |_, _| {}, cx);
    assert!(reading(cx));

    // The first key turns the reading to the editor and lands; the rest
    // follow it there.
    cx.simulate_input("x now");
    assert!(!reading(cx));
    assert_eq!(
        view.read_with(cx, AutomationView::texts).1,
        "Sort themx now"
    );
    model.read_with(cx, |model, _| {
        assert_eq!(model.draft().prompt, "Sort themx now");
    });
}

#[gpui::test]
fn a_long_prompts_frame_stays_put_while_its_text_scrolls(cx: &mut TestAppContext) {
    let long = (1..=200)
        .map(|n| format!("Step {n}: read the next receipt."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let (view, _model, _app, cx, _runtime) =
        editor(Some(receipts("Receipts", &long)), |_, _| {}, cx);
    cx.simulate_resize(size(px(1000.), px(700.)));
    assert!(reading(cx));
    let frame = cx.debug_bounds("automation-prompt-reading").unwrap();
    let text = view.read_with(cx, |view, _| view.reading_bounds.get());
    assert!(
        frame.bottom() <= px(700.),
        "the frame ends inside the window: {frame:?}"
    );

    cx.simulate_event(gpui::ScrollEvent {
        position: frame.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-2000.))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        ..Default::default()
    });
    assert!(reading(cx));

    let scrolled = view.read_with(cx, |view, _| view.reading_bounds.get());
    assert!(
        scrolled.top() < text.top() - px(1000.),
        "the text scrolls: {text:?} to {scrolled:?}"
    );
    assert_eq!(
        cx.debug_bounds("automation-prompt-reading").unwrap(),
        frame,
        "the frame, border and all, stays where it was"
    );
}

#[gpui::test]
fn a_new_automation_opens_its_prompt_in_the_editor(cx: &mut TestAppContext) {
    let (_view, _model, _app, cx, _runtime) = editor(None, |_, _| {}, cx);
    cx.simulate_keystrokes("secondary-1");
    assert!(!reading(cx));
}

/// Whether the Prompt tab shows the prompt formatted, to read.
fn reading(cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx.debug_bounds("automation-prompt-reading").is_some()
}

#[gpui::test]
fn a_new_automation_saved_on_a_tab_opens_on_it_next_time(cx: &mut TestAppContext) {
    let saved = serde_json::to_value(receipts("Receipts", "Sort them")).unwrap();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("create_automation") => json!({"ok": {"type": "automation", "automation": saved}}),
        _ => refused("unsupported", "not in this test"),
    });
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let (view, model, app, cx, _runtime) = editor(
        None,
        move |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        },
        cx,
    );
    cx.simulate_keystrokes("secondary-4");
    model.update(cx, |model, cx| {
        model.edit(
            |draft| {
                draft.name = "Receipts".to_owned();
                draft.prompt = "Sort them".to_owned();
                draft.schedule = "0 9 * * MON".to_owned();
            },
            cx,
        );
    });

    cx.simulate_keystrokes("secondary-s");
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.id().is_some())
    });

    assert_eq!(tab(&view, cx), AutomationTab::Runs);
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.layout().automation_tab(automation_id()),
            AutomationTab::Runs
        );
    });
}

#[gpui::test]
fn the_save_keys_do_nothing_while_save_is_greyed_out(cx: &mut TestAppContext) {
    let (_view, model, _app, cx, _runtime) =
        editor(Some(receipts("Receipts", "Sort them")), |_, _| {}, cx);

    cx.simulate_keystrokes("secondary-s");
    cx.run_until_parked();

    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), None);
        assert_eq!(model.pending(), None);
    });
}

#[gpui::test]
fn the_terminal_commands_button_copies_it(cx: &mut TestAppContext) {
    let saved = receipts("Receipts", "Sort them");
    let saved = AutomationInfo {
        spec: AutomationSpec {
            trigger: TriggerSpec::TerminalCommand,
            ..saved.spec
        },
        ..saved
    };
    let (_view, _model, _app, cx, _runtime) = editor(
        Some(saved),
        |app, cx| app.show_automation_tab(automation_id(), AutomationTab::Settings, cx),
        cx,
    );
    // Tall enough that the Trigger section is in view.
    cx.simulate_resize(size(px(1200.), px(1600.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });

    let button = cx.debug_bounds("copy-command").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    let copied = cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("concierge run receipts"));
}

/// One Run of the test Automation per state a Run can be in, each with a
/// title too long for its row.
fn a_run_in_every_state() -> Vec<RunInfo> {
    RUN_STATES
        .into_iter()
        .enumerate()
        .map(|(index, state)| RunInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000004{index:02}")
                .parse()
                .unwrap(),
            automation: automation_id(),
            task: format!("0190f0e2-6c1e-7b1a-9f00-0000000005{index:02}")
                .parse()
                .unwrap(),
            cause: RunCause::Schedule,
            started: 0,
            title: Some("Sort the receipts of the whole quarter ".repeat(6)),
            task_deleted: false,
            status: TaskStatus::Idle,
            outcome: None,
            state,
        })
        .collect()
}

#[gpui::test]
fn every_state_tag_is_whole_and_the_titles_start_in_one_line(cx: &mut TestAppContext) {
    let _language = ensemblr_lang::serial();
    let (view, _model, _app, cx, _runtime) = editor(
        Some(receipts("Receipts", "Sort them")),
        |app, cx| {
            app.runs_loaded(automation_id(), a_run_in_every_state(), cx);
            app.show_automation_tab(automation_id(), AutomationTab::Runs, cx);
        },
        cx,
    );
    cx.simulate_resize(size(px(700.), px(900.)));

    for language in ensemblr_lang::Language::ALL {
        ensemblr_lang::set(language);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        let mut starts = Vec::new();
        for index in 0..RUN_STATES.len() {
            let tag = bounds(cx, format!("run-state-{index}"));
            let title = bounds(cx, format!("run-title-{index}"));
            assert!(
                tag.right() < title.left(),
                "{language:?} {index}: {tag:?} {title:?}"
            );
            starts.push(title.left());
        }
        assert!(
            starts.windows(2).all(|pair| pair[0] == pair[1]),
            "{language:?}: {starts:?}"
        );
    }
}

/// Where the element the test calls `name` was last drawn.
fn bounds(cx: &mut VisualTestContext, name: String) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(name.leak()).unwrap()
}
