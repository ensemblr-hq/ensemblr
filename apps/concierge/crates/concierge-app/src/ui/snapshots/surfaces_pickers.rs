//! The pickers no other scene shows open, each dropped down by a click on
//! it: Settings' section menu in a narrow window, Defaults' model, Harness
//! and thinking level, the Default Account, Storage's Project filter, the
//! Skill editor's Account, and the targets in the Sign out and Move to
//! Account dialogs.

use std::path::Path;

use concierge_client::{AccountThing, ConciergeSkill, SkillsList};
use concierge_core::{AccountChoice, Harness};
use gpui_component::ThemeMode;

use super::settings::{self, Scene as Settings};
use super::surfaces::{Opened, open_main};
use super::{accounts, task_id};
use crate::model::placement::MovedKind;
use crate::model::selection::SettingsSection;
use crate::ui::placement::open_move;

/// Which picker the window shows open.
#[derive(Clone, Copy)]
enum Scene {
    Section,
    Model,
    Harness,
    Thinking,
    DefaultAccount,
    StorageProject,
    SkillAccount,
    SignOutTarget,
    MoveTarget,
}

/// Three Concierge Skills, one off, in the two Accounts and on This
/// Machine only.
pub(super) fn skills() -> SkillsList {
    let skill = |name: &str, description: &str, enabled, account| ConciergeSkill {
        name: name.to_owned(),
        description: description.to_owned(),
        enabled,
        account,
    };
    SkillsList {
        concierge: vec![
            skill(
                "tax-prep",
                "Prepares the yearly tax return from the receipts.",
                true,
                accounts::work(),
            ),
            skill(
                "trip-planner",
                "Plans a trip: trains, rooms and a day-by-day list.",
                true,
                accounts::home(),
            ),
            skill(
                "photo-names",
                "Renames photos by the date they were taken.",
                false,
                AccountChoice::ThisMachineOnly,
            ),
        ],
        directory: "/home/me/.local/share/concierge/skills".into(),
        harnesses: Vec::new(),
    }
}

/// Settings' Skills section with [`skills`] listed, and the editor open on
/// a new Skill when `editing`.
pub(super) fn open_skills(mode: ThemeMode, editing: bool) -> Opened {
    let mut opened = open_main(mode, |app, cx| {
        app.take_in_accounts(&accounts::entries(), cx);
        app.take_in_default_account(Some(accounts::work()), cx);
        app.show_settings_section(SettingsSection::Skills, cx);
    });
    let main = opened.main.clone();
    opened.cx.update(|cx| {
        let settings = main.read(cx).settings_view().cloned().unwrap();
        let model = settings.read(cx).skills_model().cloned().unwrap();
        model.update(cx, |model, cx| {
            model.show_list(skills(), cx);
            if editing {
                model.begin_new(cx);
            }
        });
    });
    opened.redraw();
    opened
}

/// The Move to Account dialog over the sidebar grouped by Account.
fn open_moving(mode: ThemeMode) -> Opened {
    let mut opened = open_main(mode, accounts::sign_in_to_both);
    let app = opened.app.clone();
    opened.in_window(|_, window, cx| {
        open_move(
            app,
            AccountThing::Task { id: task_id(2) },
            MovedKind::Task,
            "Plan the Lisbon trip",
            accounts::home(),
            window,
            cx,
        );
    });
    opened
}

/// Writes `scene`'s open picker in `mode`'s theme to `path`. The section picker
/// is shot at a width where the nav folds into the header's menu of the
/// sections.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = match scene {
        Scene::Section => {
            let mut opened = settings::open(Settings::AccountsNarrow, mode);
            let app = opened.app.clone();
            opened
                .cx
                .update(|cx| app.update(cx, crate::state::app::AppState::toggle_sidebar));
            opened
        }
        Scene::Model | Scene::Harness | Scene::Thinking => {
            let mut opened = settings::open(Settings::Defaults, mode);
            if matches!(scene, Scene::Harness) {
                let main = opened.main.clone();
                opened.cx.update(|cx| {
                    let settings = main.read(cx).settings_view().cloned().unwrap();
                    let model = settings.read(cx).defaults_model().cloned().unwrap();
                    model.update(cx, |model, cx| {
                        model.harnesses_loaded(Harness::ALL.to_vec(), cx);
                    });
                });
            }
            opened
        }
        Scene::DefaultAccount => settings::open(Settings::AccountsSeveral, mode),
        Scene::StorageProject => settings::open(Settings::Storage, mode),
        Scene::SkillAccount => open_skills(mode, true),
        Scene::SignOutTarget => settings::open(Settings::AccountSigningOut, mode),
        Scene::MoveTarget => open_moving(mode),
    };
    opened.redraw();
    match scene {
        Scene::Section => opened.click_probed("settings-section-menu"),
        Scene::Model => opened.click_probed("default-model"),
        Scene::Harness => opened.click_probed("default-harness"),
        Scene::Thinking => opened.click_probed("default-thinking"),
        Scene::DefaultAccount => opened.click(987., 177.),
        Scene::StorageProject => opened.click_probed("storage-project"),
        Scene::SkillAccount => opened.click_probed("skill-account"),
        Scene::SignOutTarget => opened.click_probed("sign-out-target"),
        Scene::MoveTarget => opened.click_probed("move-target"),
    }
    opened.save(path);
}

pub(super) fn render_the_pickers() {
    super::render_scenes(
        &[
            (Scene::Section, "surface-settings-section-menu"),
            (Scene::Model, "surface-defaults-model-picker"),
            (Scene::Harness, "surface-defaults-harness-picker"),
            (Scene::Thinking, "surface-defaults-thinking-picker"),
            (Scene::DefaultAccount, "surface-default-account-picker"),
            (Scene::StorageProject, "surface-storage-project-picker"),
            (Scene::SkillAccount, "surface-skill-account-picker"),
            (Scene::SignOutTarget, "surface-sign-out-target-picker"),
            (Scene::MoveTarget, "surface-move-target-picker"),
        ],
        render,
    );
}
