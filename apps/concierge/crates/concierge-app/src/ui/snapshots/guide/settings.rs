//! Settings' Language menu, the end of Tasks and storage and its questions,
//! and Skills: each Harness's own, moving one, and leaving one unsaved.

use std::path::{Path, PathBuf};

use concierge_client::{
    AccountThing, HarnessSkill, HarnessSkills, SkillsList, StorageItemKind, StorageReport,
};
use concierge_core::Harness;
use gpui_component::ThemeMode;
use gpui_component::input::Position;

use super::{open, scroll};
use crate::model::placement::MovedKind;
use crate::model::selection::SettingsSection;
use crate::state::app::AppState;
use crate::state::now_ms;
use crate::ui::placement::open_move;
use crate::ui::snapshots::surfaces::Opened;
use crate::ui::snapshots::surfaces_pickers::{open_skills, skills};
use crate::ui::snapshots::{accounts, render_scenes, storage, task_id};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    Language,
    Orphans,
    RemoveOrphans,
    RemoveFromServer,
    OwnSkills,
    /// Skills whose descriptions are longer than their rows show.
    LongSkills,
    MoveSkill,
    SaveSkill,
}

/// A storage report with two orphans, and a deleted Task the Sync server can
/// drop.
fn report() -> StorageReport {
    let mut report = storage::report(now_ms());
    let mut second = report.orphans[0].clone();
    second.path = PathBuf::from("/home/me/.local/share/concierge/scratch/leftover-2");
    second.kind = StorageItemKind::Scratch { attachments: 0 };
    second.size = 212_000;
    report.orphans.push(second);
    report.tasks[1].removable_from_server = true;
    report.sync_server = Some("https://sync.example.com".to_owned());
    report
}

/// Tasks and storage in `mode`'s theme, holding [`report`], Task `expanded`
/// open.
fn storage_pane(mode: ThemeMode, expanded: Option<u8>) -> Opened {
    let mut opened = open(mode, |app, cx| {
        app.show_settings_section(SettingsSection::Storage, cx);
    });
    opened.in_window(|main, _, cx| {
        let settings = main.read(cx).settings_view().cloned().unwrap();
        let model = settings.read(cx).storage_model().cloned().unwrap();
        model.update(cx, |model, cx| {
            model.loaded(report(), cx);
            if let Some(task) = expanded {
                model.toggle(task_id(task), cx);
            }
        });
    });
    opened
}

/// Three Harnesses' own skills beside Concierge's.
fn with_own_skills() -> SkillsList {
    let own = |name: &str, description: &str, directory: &str| HarnessSkill {
        name: name.to_owned(),
        description: Some(description.to_owned()),
        path: PathBuf::from(format!("{directory}/{name}/SKILL.md")),
    };
    let claude = "/home/me/.claude/skills";
    let codex = "/home/me/.codex/skills";
    let muse = "/home/me/.local/share/muse/skills";
    SkillsList {
        harnesses: vec![
            HarnessSkills {
                harness: Harness::ClaudeCode,
                directories: vec![claude.into()],
                skills: vec![
                    own("meeting-notes", "Turns a transcript into notes.", claude),
                    own("release-notes", "Writes what changed since a tag.", claude),
                ],
            },
            HarnessSkills {
                harness: Harness::Codex,
                directories: vec![codex.into()],
                skills: vec![own("spreadsheet", "Reads and fixes spreadsheets.", codex)],
            },
            HarnessSkills {
                harness: Harness::Muse,
                directories: vec![muse.into()],
                skills: vec![own("trip-planner", "Plans a trip day by day.", muse)],
            },
        ],
        ..skills()
    }
}

/// [`with_own_skills`], each description longer than its row shows.
fn with_long_descriptions() -> SkillsList {
    let longer = |description: &str| format!("{description} ").repeat(12);
    let mut list = with_own_skills();
    for skill in &mut list.concierge {
        skill.description = longer(&skill.description);
    }
    for skill in list
        .harnesses
        .iter_mut()
        .flat_map(|harness| &mut harness.skills)
    {
        skill.description = skill.description.as_deref().map(longer);
    }
    list
}

/// Settings' Skills with `skills` listed, every Harness opened.
fn own_skills(mode: ThemeMode, skills: SkillsList) -> Opened {
    let mut opened = open_skills(mode, false);
    opened.in_window(|main, _, cx| {
        let settings = main.read(cx).settings_view().cloned().unwrap();
        let model = settings.read(cx).skills_model().cloned().unwrap();
        model.update(cx, |model, cx| {
            model.show_list(skills, cx);
            model.toggle(Harness::ClaudeCode, cx);
            model.toggle(Harness::Codex, cx);
            model.toggle(Harness::Muse, cx);
        });
    });
    scroll(&mut opened, (900., 600.), 2000.);
    opened
}

/// The move dialog for a Concierge Skill, over Settings' Skills.
fn moving_skill(mode: ThemeMode) -> Opened {
    let mut opened = open_skills(mode, false);
    let app = opened.app.clone();
    opened.in_window(|_, window, cx| {
        open_move(
            app,
            AccountThing::Skill {
                id: "tax-prep".to_owned(),
                from: accounts::work(),
            },
            MovedKind::Skill,
            "tax-prep",
            accounts::work(),
            window,
            cx,
        );
    });
    opened
}

/// A new Skill with something typed, and Settings asked to close over it.
fn unsaved_skill(mode: ThemeMode) -> Opened {
    let mut opened = open_skills(mode, true);
    opened.in_window(|main, window, cx| {
        let settings = main.read(cx).settings_view().cloned().unwrap();
        let pane = settings.read(cx).skills_pane().cloned().unwrap();
        let editor = pane.read(cx).editor().clone();
        editor.update(cx, |editor, cx| {
            editor.set_cursor_position(Position::new(9, 0), window, cx);
            editor.insert("Keep it short.", window, cx);
        });
    });
    let app = opened.app.clone();
    opened
        .cx
        .update(|cx| app.update(cx, AppState::close_settings));
    opened.redraw();
    opened
}

/// Where "Remove all" and "Remove from the server" sit once in view.
const REMOVE_ALL: (f32, f32) = (508., 660.);
const REMOVE_FROM_SERVER: (f32, f32) = (1080., 618.);

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let opened = match scene {
        Scene::Language => {
            let mut opened = open(mode, |app, cx| {
                app.show_settings_section(SettingsSection::General, cx);
            });
            opened.redraw();
            opened.click_probed("settings-language");
            opened
        }
        Scene::Orphans | Scene::RemoveOrphans => {
            let mut opened = storage_pane(mode, None);
            scroll(&mut opened, (900., 600.), 4000.);
            if matches!(scene, Scene::RemoveOrphans) {
                opened.click_for_dialog(REMOVE_ALL.0, REMOVE_ALL.1);
            }
            opened
        }
        Scene::RemoveFromServer => {
            let mut opened = storage_pane(mode, Some(2));
            opened.click_for_dialog(REMOVE_FROM_SERVER.0, REMOVE_FROM_SERVER.1);
            opened
        }
        Scene::OwnSkills => own_skills(mode, with_own_skills()),
        Scene::LongSkills => own_skills(mode, with_long_descriptions()),
        Scene::MoveSkill => moving_skill(mode),
        Scene::SaveSkill => unsaved_skill(mode),
    };
    opened.save(path);
}

/// Renders the Settings scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_settings() {
    render_scenes(
        &[
            (Scene::Language, "guide-settings-language-menu"),
            (Scene::Orphans, "guide-settings-orphans"),
            (Scene::RemoveOrphans, "guide-settings-remove-orphans"),
            (Scene::RemoveFromServer, "guide-settings-remove-from-server"),
            (Scene::OwnSkills, "guide-settings-own-skills"),
            (Scene::LongSkills, "settings-skills-long-description"),
            (Scene::MoveSkill, "guide-settings-move-skill"),
            (Scene::SaveSkill, "guide-settings-save-skill"),
        ],
        render,
    );
}
