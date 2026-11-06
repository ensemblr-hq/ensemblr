use std::sync::{Arc, Mutex, PoisonError};

use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{Phase, SkillsModel};
use crate::model::skills::TEMPLATE;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

/// One Concierge Skill as the fake keeps it: name, description, on or off.
type Skill = (String, String, bool);

fn skill(name: &str, description: &str, enabled: bool) -> Skill {
    (name.to_owned(), description.to_owned(), enabled)
}

/// The list the fake sends: its Concierge Skills, and Claude Code's own.
fn list(skills: &[Skill]) -> Value {
    json!({
        "concierge": skills.iter().map(|(name, description, enabled)| {
            json!({"name": name, "description": description, "enabled": enabled})
        }).collect::<Vec<_>>(),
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
    })
}

fn skills(list: &Value) -> Value {
    json!({"ok": {"type": "skills", "skills": list}})
}

/// The value of `key:` in a SKILL.md's front matter.
fn front(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}:")))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// A daemon that keeps Concierge Skills the way the real one does: it saves
/// a text under its `name:` and refuses one with no `description:`. With
/// `refusing`, it refuses every switch and deletion.
fn daemon(start: Vec<Skill>, refusing: bool) -> FakeDaemon {
    let kept = Arc::new(Mutex::new(start));
    FakeDaemon::start(move |request| {
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        let text = request["text"].as_str().unwrap_or_default();
        let name = request["name"].as_str().unwrap_or_default();
        match request["type"].as_str() {
            Some("list_skills") => skills(&list(&kept)),
            Some("read_skill") => {
                json!({"ok": {"type": "skill_text", "text": format!("---\nname: {name}\ndescription: Prepares taxes.\n---\nSteps.\n")}})
            }
            Some("set_skill_enabled" | "delete_skill") if refusing => {
                refused("invalid_request", "there is no such Skill")
            }
            Some("set_skill_enabled") => {
                for kept in kept.iter_mut().filter(|kept| kept.0 == name) {
                    kept.2 = request["enabled"].as_bool().unwrap_or_default();
                }
                skills(&list(&kept))
            }
            Some("delete_skill") => {
                kept.retain(|kept| kept.0 != name);
                skills(&list(&kept))
            }
            Some("save_skill") => {
                let (Some(name), Some(description)) =
                    (front(text, "name"), front(text, "description"))
                else {
                    return refused(
                        "invalid_request",
                        "SKILL.md needs a name: and a description: in its front matter.",
                    );
                };
                if let Some(previous) = request["previous"].as_str() {
                    kept.retain(|kept| kept.0 != previous);
                }
                kept.retain(|kept| kept.0 != name);
                kept.push((name, description, true));
                skills(&list(&kept))
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

/// The model, with the list read from `fake`.
fn loaded(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<SkillsModel>, Runtime) {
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
    });
    let model = cx.new(|cx| SkillsModel::new(app.clone(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.list().is_some())
    });
    (app, model, runtime)
}

/// The names of the Concierge Skills the model lists, in order.
fn names(model: &Entity<SkillsModel>, cx: &TestAppContext) -> Vec<String> {
    model.read_with(cx, |model, _| {
        model
            .list()
            .unwrap()
            .concierge
            .iter()
            .map(|skill| skill.name.clone())
            .collect()
    })
}

#[gpui::test]
fn the_list_holds_the_concierge_skills_and_each_harnesss_own(cx: &mut TestAppContext) {
    let fake = daemon(
        vec![
            skill("tax-prep", "Prepares taxes.", true),
            skill("inbox", "Triages mail.", false),
        ],
        false,
    );
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.read_with(cx, |model, _| {
        let list = model.list().unwrap();
        assert_eq!(list.concierge.len(), 2);
        assert!(model.is_on(&list.concierge[0]));
        assert!(!model.is_on(&list.concierge[1]));
        assert_eq!(list.harnesses.len(), 1);
        assert_eq!(list.harnesses[0].skills[0].name, "pdf");
        assert_eq!(list.directory.to_str(), Some("/data/concierge/skills"));
        assert!(model.editor().is_none());
        assert_eq!(model.refusal(), None);
    });
}

#[gpui::test]
fn a_harnesss_own_skills_open_and_fold(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (_app, model, _runtime) = loaded(&fake, cx);
    let harness = concierge_core::Harness::ClaudeCode;

    model.read_with(cx, |model, _| assert!(!model.is_open(harness)));
    model.update(cx, |model, cx| model.toggle(harness, cx));
    model.read_with(cx, |model, _| assert!(model.is_open(harness)));
    model.update(cx, |model, cx| model.toggle(harness, cx));
    model.read_with(cx, |model, _| assert!(!model.is_open(harness)));
}

#[gpui::test]
fn a_switch_moves_at_once_and_the_daemons_list_keeps_it(cx: &mut TestAppContext) {
    let fake = daemon(vec![skill("tax-prep", "Prepares taxes.", true)], false);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| model.set_enabled("tax-prep", false, cx));
    model.read_with(cx, |model, _| {
        let shown = &model.list().unwrap().concierge[0];
        assert!(shown.enabled, "the daemon hasn't answered yet");
        assert!(!model.is_on(shown), "the switch shows what was asked");
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.requests.asked.is_empty())
    });

    let sent = fake.requests("set_skill_enabled");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["name"], "tax-prep");
    assert_eq!(sent[0]["enabled"], false);
    model.read_with(cx, |model, _| {
        let shown = &model.list().unwrap().concierge[0];
        assert!(!shown.enabled);
        assert!(!model.is_on(shown));
    });
}

#[gpui::test]
fn a_switch_the_daemon_refuses_goes_back_and_says_why(cx: &mut TestAppContext) {
    let fake = daemon(vec![skill("tax-prep", "Prepares taxes.", true)], true);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| model.set_enabled("tax-prep", false, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.refusal().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(model.is_on(&model.list().unwrap().concierge[0]));
        assert_eq!(
            model.refusal(),
            Some("Couldn't turn the Skill on or off. Try again. (there is no such Skill)")
        );
    });
    model.update(cx, SkillsModel::dismiss_refusal);
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

#[gpui::test]
fn deleting_a_skill_sends_its_name_and_shows_the_list_without_it(cx: &mut TestAppContext) {
    let fake = daemon(
        vec![
            skill("tax-prep", "Prepares taxes.", true),
            skill("inbox", "Triages mail.", true),
        ],
        false,
    );
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.delete("tax-prep", cx);
        assert!(model.is_deleting("tax-prep"));
        // A second click while the first is on its way sends nothing.
        model.delete("tax-prep", cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_deleting("tax-prep"))
    });

    assert_eq!(fake.requests("delete_skill").len(), 1);
    assert_eq!(fake.requests("delete_skill")[0]["name"], "tax-prep");
    assert_eq!(names(&model, cx), ["inbox"]);
}

#[gpui::test]
fn a_new_skill_starts_from_the_template_and_saving_it_closes_the_editor(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, SkillsModel::begin_new);
    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.seed, TEMPLATE);
        assert_eq!(editing.previous, None);
        assert_eq!(editing.phase, Phase::Ready);
        assert_eq!(model.editor_revision(), 1);
    });

    let text = "---\nname: tax-prep\ndescription: Prepares taxes.\n---\nSteps.\n";
    assert!(model.update(cx, |model, cx| model.save(text.to_owned(), cx)));
    model.read_with(cx, |model, _| {
        assert_eq!(model.editor().unwrap().phase, Phase::Saving);
    });
    // Nothing else goes out while the save is on its way.
    assert!(!model.update(cx, |model, cx| model.save("again".to_owned(), cx)));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.editor().is_none())
    });

    let sent = fake.requests("save_skill");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["text"], text);
    assert_eq!(sent[0]["previous"], Value::Null);
    assert_eq!(names(&model, cx), ["tax-prep"]);
}

#[gpui::test]
fn a_save_the_daemon_refuses_keeps_the_editor_and_shows_its_words(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (_app, model, _runtime) = loaded(&fake, cx);
    model.update(cx, SkillsModel::begin_new);

    model.update(cx, |model, cx| model.save("no front matter".to_owned(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model
                .editor()
                .is_some_and(|editing| editing.error.is_some())
        })
    });

    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.phase, Phase::Ready);
        assert_eq!(
            editing.error.as_deref(),
            Some("SKILL.md needs a name: and a description: in its front matter.")
        );
    });
    assert_eq!(names(&model, cx), Vec::<String>::new());

    // Saving again clears the old message while the new one is on its way.
    model.update(cx, |model, cx| model.save("still none".to_owned(), cx));
    model.read_with(cx, |model, _| {
        assert_eq!(model.editor().unwrap().error, None);
    });
}

#[gpui::test]
fn editing_a_skill_reads_its_text_and_saves_over_it_by_name(cx: &mut TestAppContext) {
    let fake = daemon(vec![skill("tax-prep", "Prepares taxes.", true)], false);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| model.begin_edit("tax-prep", cx));
    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.phase, Phase::Reading);
        assert_eq!(editing.previous.as_deref(), Some("tax-prep"));
    });
    // Nothing to save until the text is there.
    assert!(!model.update(cx, |model, cx| model.save("x".to_owned(), cx)));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model
                .editor()
                .is_some_and(|editing| editing.phase == Phase::Ready)
        })
    });
    model.read_with(cx, |model, _| {
        assert!(
            model
                .editor()
                .unwrap()
                .seed
                .contains("description: Prepares taxes.")
        );
        assert_eq!(model.editor_revision(), 1);
    });

    // Renamed: the daemon replaces the old Skill.
    let text = "---\nname: taxes\ndescription: Prepares taxes.\n---\n";
    model.update(cx, |model, cx| model.save(text.to_owned(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.editor().is_none())
    });

    assert_eq!(fake.requests("save_skill")[0]["previous"], "tax-prep");
    assert_eq!(names(&model, cx), ["taxes"]);
}

#[gpui::test]
fn cancelling_closes_the_editor_unless_a_save_is_on_its_way(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, SkillsModel::begin_new);
    model.update(cx, SkillsModel::cancel_edit);
    model.read_with(cx, |model, _| assert!(model.editor().is_none()));

    model.update(cx, |model, cx| {
        model.begin_new_from("---\nname: a\ndescription: b\n---\n".to_owned(), cx);
        model.save("---\nname: a\ndescription: b\n---\n".to_owned(), cx);
        model.cancel_edit(cx);
        assert!(model.editor().is_some(), "a save can't be taken back");
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.editor().is_none())
    });
}

#[gpui::test]
fn an_outputs_text_opens_the_editor_as_a_new_skill(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (_app, model, _runtime) = loaded(&fake, cx);
    let drafted = "---\nname: invoices\ndescription: Files invoices.\n---\nSteps.\n";

    model.update(cx, |model, cx| model.begin_new_from(drafted.to_owned(), cx));

    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.seed, drafted);
        assert_eq!(editing.previous, None);
    });
}

#[gpui::test]
fn without_a_daemon_a_change_says_so(cx: &mut TestAppContext) {
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let model = cx.new(|cx| SkillsModel::new(app, cx));

    model.update(cx, |model, cx| model.set_enabled("tax-prep", true, cx));

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some("Couldn't turn the Skill on or off. Try again. (Can't reach Concierge in the background.)")
        );
        assert!(model.list().is_none());
    });
}

const DRAFT: &str = "---\nname: invoices\ndescription: Files them.\n---\n";

#[gpui::test]
fn a_draft_waits_while_an_editor_is_open_and_opens_when_it_closes(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (app, model, _runtime) = loaded(&fake, cx);
    model.update(cx, SkillsModel::begin_new);
    let revision = model.read_with(cx, |model, _| model.editor_revision());

    app.update(cx, |app, _| app.leave_skill_draft(DRAFT));
    model.update(cx, SkillsModel::open_waiting_draft);

    model.read_with(cx, |model, _| {
        assert_eq!(model.editor().unwrap().seed, TEMPLATE);
        assert_eq!(model.editor_revision(), revision);
    });

    model.update(cx, SkillsModel::cancel_edit);
    model.read_with(cx, |model, _| {
        assert_eq!(model.editor().unwrap().seed, DRAFT);
        assert_eq!(model.editor_revision(), revision + 1);
    });
    assert_eq!(app.update(cx, |app, _| app.take_skill_draft()), None);
}

#[gpui::test]
fn a_draft_waits_while_a_save_is_on_its_way_and_opens_after_it_lands(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (app, model, _runtime) = loaded(&fake, cx);
    let text = "---\nname: tax-prep\ndescription: Prepares taxes.\n---\n";
    model.update(cx, SkillsModel::begin_new);
    model.update(cx, |model, cx| model.save(text.to_owned(), cx));

    app.update(cx, |app, _| app.leave_skill_draft(DRAFT));
    model.update(cx, SkillsModel::open_waiting_draft);
    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.phase, Phase::Saving);
        assert_eq!(editing.seed, TEMPLATE);
    });

    // The save's answer closes its own editor, then the draft opens in a
    // new one that nothing is saving.
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model.editor().is_some_and(|editing| editing.seed == DRAFT)
        })
    });
    model.read_with(cx, |model, _| {
        let editing = model.editor().unwrap();
        assert_eq!(editing.phase, Phase::Ready);
        assert_eq!(editing.error, None);
    });
    assert_eq!(names(&model, cx), ["tax-prep"]);
}

#[gpui::test]
fn a_refused_save_leaves_its_editor_and_the_draft_still_waiting(cx: &mut TestAppContext) {
    let fake = daemon(Vec::new(), false);
    let (app, model, _runtime) = loaded(&fake, cx);
    model.update(cx, SkillsModel::begin_new);
    model.update(cx, |model, cx| model.save("no front matter".to_owned(), cx));
    app.update(cx, |app, _| app.leave_skill_draft(DRAFT));

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model
                .editor()
                .is_some_and(|editing| editing.error.is_some())
        })
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.editor().unwrap().seed, TEMPLATE);
    });
    assert_eq!(
        app.update(cx, |app, _| app.take_skill_draft()).as_deref(),
        Some(DRAFT)
    );
}

/// A daemon that answers each request on a thread of its own and makes the
/// switch that turns "tax-prep" off wait until the one that turns it on has
/// been answered, so the daemon handles that one last and its answer
/// reaches the app last too.
fn daemon_answering_out_of_order() -> FakeDaemon {
    let on = Arc::new(Mutex::new(true));
    let (turned_on, waiting) = std::sync::mpsc::channel::<()>();
    let (turned_on, waiting) = (Mutex::new(turned_on), Mutex::new(waiting));
    FakeDaemon::start_concurrent(move |request| {
        let answer = |on: &Mutex<bool>| {
            let on = *on.lock().unwrap_or_else(PoisonError::into_inner);
            skills(&list(&[skill("tax-prep", "Prepares taxes.", on)]))
        };
        match (
            request["type"].as_str(),
            request["enabled"].as_bool().unwrap_or_default(),
        ) {
            (Some("list_skills"), _) => answer(&on),
            (Some("set_skill_enabled"), true) => {
                *on.lock().unwrap_or_else(PoisonError::into_inner) = true;
                let answered = answer(&on);
                let _sent = turned_on
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .send(());
                answered
            }
            (Some("set_skill_enabled"), false) => {
                let _waited = waiting
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .recv_timeout(std::time::Duration::from_secs(5));
                // Long enough for the other answer to reach the app first.
                std::thread::sleep(std::time::Duration::from_millis(300));
                *on.lock().unwrap_or_else(PoisonError::into_inner) = false;
                answer(&on)
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

#[gpui::test]
fn a_list_dropped_as_older_is_read_again_so_the_switch_shows_the_daemons_last_word(
    cx: &mut TestAppContext,
) {
    let fake = daemon_answering_out_of_order();
    let (_app, model, _runtime) = loaded(&fake, cx);

    // Off, then on again; the daemon handles them the other way round, so
    // the older request's list arrives after the newer one's.
    model.update(cx, |model, cx| {
        model.set_enabled("tax-prep", false, cx);
        model.set_enabled("tax-prep", true, cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model.requests.outstanding == 0 && !model.requests.stale
        }) && fake.requests("list_skills").len() == 2
    });

    // Without the reload the app would show "on", from the newer answer.
    assert_eq!(fake.requests("list_skills").len(), 2);
    model.read_with(cx, |model, _| {
        let shown = &model.list().unwrap().concierge[0];
        assert!(!shown.enabled);
        assert!(!model.is_on(shown));
    });
}
