use concierge_client::TaskListEvent;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::model::selection::SettingsSection;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::skills::Phase;
use crate::ui::settings::SettingsView;

/// A daemon with one Concierge Skill, and Claude Code's own skills.
fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [{
                "name": "tax-prep",
                "description": "Prepares taxes.",
                "enabled": true,
            }],
            "directory": "/data/concierge/skills",
            "harnesses": [{
                "harness": "claude-code",
                "directories": ["/home/ada/.claude/skills"],
                "skills": [{
                    "name": "pdf",
                    "description": "Read and fill PDFs.",
                    "path": "/home/ada/.claude/skills/pdf/SKILL.md",
                }],
            }],
        }}}),
        _ => refused("unsupported", "not in this test"),
    })
}

/// Lays the window out again, as a frame would.
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Settings open on the Skills section in a window of its own, connected
/// to `fake`, with the list read.
fn skills_section<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<SettingsView>,
    &'a mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        app.open_settings(cx);
        app.show_settings_section(SettingsSection::Skills, cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(app.clone(), cx));
        view = Some(settings.clone());
        gpui::base::Root::new(settings, window, cx)
    });
    let view = view.unwrap();
    draw(cx);
    let model = view.read_with(cx, |view, _| view.skills_model().unwrap().clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.list().is_some())
    });
    draw(cx);
    (app, view, cx, runtime)
}

#[gpui::test]
fn the_pane_lists_the_concierge_skills_and_folds_each_harnesss_own(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_app, view, cx, _runtime) = skills_section(&fake, cx);

    assert!(cx.debug_bounds("skill-tax-prep").is_some());
    // The agent's own skills are folded until its header is opened.
    assert!(cx.debug_bounds("own-skill-pdf").is_none());

    let model = view.read_with(cx, |view, _| view.skills_model().unwrap().clone());
    model.update(cx, |model, cx| {
        model.toggle(concierge_core::Harness::ClaudeCode, cx);
    });
    draw(cx);
    assert!(cx.debug_bounds("own-skill-pdf").is_some());
}

#[gpui::test]
fn a_new_skill_opens_the_editor_with_the_template_in_its_box(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_app, view, cx, _runtime) = skills_section(&fake, cx);
    let (model, pane) = view.read_with(cx, |view, _| {
        (
            view.skills_model().unwrap().clone(),
            view.skills_pane().unwrap().clone(),
        )
    });

    model.update(cx, crate::state::skills::SkillsModel::begin_new);
    draw(cx);

    let boxed = pane.read_with(cx, |pane, cx| pane.editor().read(cx).value().to_string());
    assert_eq!(boxed, crate::model::skills::TEMPLATE);
    assert!(cx.debug_bounds("skill-editor").is_some());

    model.update(cx, crate::state::skills::SkillsModel::cancel_edit);
    draw(cx);
    assert!(cx.debug_bounds("skill-editor").is_none());
}

#[gpui::test]
fn an_outputs_skill_md_opens_the_editor_with_its_text_as_a_new_skill(cx: &mut TestAppContext) {
    let fake = daemon();
    let (app, view, cx, _runtime) = skills_section(&fake, cx);
    // Somewhere else in Settings, as when the Output's menu is used.
    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::General, cx);
    });
    draw(cx);
    let dir = std::env::temp_dir().join(format!("concierge-output-skill-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("SKILL.md");
    let drafted = "---\nname: invoices\ndescription: Files them.\n---\nSteps.\n";
    std::fs::write(&file, drafted).unwrap();

    app.update(cx, |_, cx| AppState::add_to_skills(file, cx));
    draw(cx);
    draw(cx);

    let (model, pane) = view.read_with(cx, |view, _| {
        (
            view.skills_model().unwrap().clone(),
            view.skills_pane().unwrap().clone(),
        )
    });
    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.previous, None);
        assert_eq!(editing.phase, Phase::Ready);
        assert_eq!(editing.seed, drafted);
    });
    let boxed = pane.read_with(cx, |pane, cx| pane.editor().read(cx).value().to_string());
    assert_eq!(boxed, drafted);
    // Nothing was saved: the user reviews it first.
    assert_eq!(fake.requests("save_skill"), Vec::<Value>::new());
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui::test]
fn typed_skill_text_is_asked_about_before_settings_closes(cx: &mut TestAppContext) {
    let fake = daemon();
    let (app, view, cx, _runtime) = skills_section(&fake, cx);
    let (model, pane) = view.read_with(cx, |view, _| {
        (
            view.skills_model().unwrap().clone(),
            view.skills_pane().unwrap().clone(),
        )
    });
    model.update(cx, crate::state::skills::SkillsModel::begin_new);
    draw(cx);
    // An untouched template is nothing to lose.
    app.update(cx, |app, cx| {
        app.close_settings(cx);
        assert!(!app.settings_open());
        app.show_settings_section(SettingsSection::Skills, cx);
    });

    cx.simulate_input("typed ");
    draw(cx);
    let text = pane.read_with(cx, |pane, cx| pane.editor().read(cx).value().to_string());
    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::General, cx);
        app.close_settings(cx);
        assert!(app.is_asking_to_discard());
        // The text it asks about comes into view.
        assert_eq!(app.settings_section(), SettingsSection::Skills);
        app.save_edits(cx);
    });
    // The fake refuses every save.
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model.editor().is_some_and(|editor| editor.error.is_some())
        })
    });
    draw(cx);

    app.read_with(cx, |app, _| {
        assert!(!app.is_asking_to_discard());
        assert!(app.settings_open());
    });
    assert_eq!(fake.requests("save_skill").len(), 1);
    assert_eq!(fake.requests("save_skill")[0]["text"], text);
    app.update(cx, |app, cx| {
        app.close_settings(cx);
        app.discard_edits(cx);
        assert!(!app.settings_open());
    });
}
