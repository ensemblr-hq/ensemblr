//! `write_scripts` reads the file again before it writes: an edit made from
//! a stale read must not drop a run script an agent added meanwhile.

use std::path::PathBuf;

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::paths::Places;
use ensemblr_core::settings::{Infisical, RunIcon, RunScript, Scripts};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::RepoSettings;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::secrets::RepoSecrets;

/// Serialises `value`.
///
/// # Arguments
///
/// * `value` - What to turn into JSON.
///
/// # Returns
///
/// Its JSON form.
///
/// # Panics
///
/// When `value` can't be serialised.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// The run script `name`, running `just name`.
///
/// # Arguments
///
/// * `name` - The script's name and `just` recipe.
///
/// # Returns
///
/// The script.
fn run_script(name: &str) -> RunScript {
    RunScript {
        name: name.to_owned(),
        command: format!("just {name}"),
        icon: RunIcon::default(),
        default: false,
        available_in: None,
    }
}

/// A `[scripts]` table holding a run script for each of `names`.
///
/// # Arguments
///
/// * `names` - The run scripts' names, in order.
///
/// # Returns
///
/// The table.
fn scripts(names: &[&str]) -> Scripts {
    Scripts {
        run: names.iter().map(|name| run_script(name)).collect(),
        ..Scripts::default()
    }
}

/// Workspace 1's settings file holding `scripts` and nothing else.
///
/// # Arguments
///
/// * `scripts` - The file's `[scripts]`.
///
/// # Returns
///
/// The view of the parsed file.
fn view(scripts: Scripts) -> RepoSettingsView {
    RepoSettingsView {
        project: project_id(1),
        workspace: Some(workspace_id(1)),
        path: PathBuf::from("/code/api/.ensemblr/settings.toml"),
        file: RepoFile::Parsed,
        keys: Vec::new(),
        scripts,
        infisical: None,
        diagnostics: Vec::new(),
        stranded: false,
        pickup: PickupSettings::default(),
    }
}

/// The daemon's refusal of a write whose file was saved in between.
fn saved_meanwhile() -> Value {
    json!({"err": {"code": "settings_changed"}})
}

/// An app and a `RepoSettings` for Workspace 1 of Project 1 (showing
/// `shown`), on a daemon whose file holds `on_disk`, refuses every Infisical
/// write as saved in between and every scripts write too when `refused`. A
/// scripts write it takes answers with the Workspace as it is now, as the
/// daemon's does.
fn connected(
    on_disk: Scripts,
    shown: Scripts,
    refused: bool,
    cx: &mut TestAppContext,
) -> (tokio::runtime::Runtime, FakeDaemon, Entity<RepoSettings>) {
    FakeDaemon::allow(cx);
    let on_disk = to_json(view(on_disk));
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([to_json(project(1, "concierge"))]),
            &json!([to_json(workspace(1, 1, "scripts"))]),
        ),
        Some("read_repo_settings") => {
            json!({"ok": {"type": "repo_settings", "view": on_disk}})
        }
        Some("write_infisical") => saved_meanwhile(),
        Some("write_scripts") if refused => saved_meanwhile(),
        Some("write_scripts") => json!({"ok": {
            "type": "workspace",
            "summary": to_json(workspace(1, 1, "scripts")),
            "notices": [],
        }}),
        _ => done(),
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-repo-settings");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let settings = cx.new(|_| RepoSettings::shown(app, Some(project_id(1)), Some(view(shown))));
    (runtime, fake, settings)
}

#[gpui::test]
fn an_edit_from_a_stale_read_writes_nothing_and_reads_again(cx: &mut TestAppContext) {
    let base = scripts(&["check"]);
    // An agent added `test` after the pane read the file.
    let on_disk = scripts(&["check", "test"]);
    let (_runtime, fake, settings) = connected(on_disk, base.clone(), false, cx);

    settings.update(cx, |settings, cx| {
        settings.write_scripts(base, scripts(&["check", "lint"]), cx);
    });
    // The guard's read, then the read that shows the file's.
    wait_until(cx, |_| fake.requests("read_repo_settings").len() >= 2);

    assert!(
        fake.requests("write_scripts").is_empty(),
        "the stale edit would have dropped the agent's script"
    );
    settings.read_with(cx, |settings, _| {
        assert_eq!(
            settings.failure(),
            Some(crate::strings::repo_settings::SCRIPTS_CHANGED.get()),
            "the user's edit isn't dropped without a word"
        );
    });
}

#[gpui::test]
fn an_edit_of_an_unchanged_file_is_written(cx: &mut TestAppContext) {
    let base = scripts(&["check"]);
    let edited = scripts(&["check", "lint"]);
    let (_runtime, fake, settings) = connected(base.clone(), base.clone(), false, cx);

    settings.update(cx, |settings, cx| {
        settings.write_scripts(base, edited.clone(), cx);
    });
    wait_until(cx, |_| fake.requests("write_scripts").len() == 1);

    let write = &fake.requests("write_scripts")[0];
    assert_eq!(write["workspace"], to_json(workspace_id(1)));
    assert_eq!(write["scripts"], to_json(edited));
    settings.read_with(cx, |settings, _| assert_eq!(settings.failure(), None));
}

#[gpui::test]
fn a_write_refused_for_a_save_in_between_says_to_make_the_change_again(cx: &mut TestAppContext) {
    let base = scripts(&["check"]);
    let (_runtime, fake, settings) = connected(base.clone(), base.clone(), true, cx);
    let changed = crate::strings::repo_settings::SCRIPTS_CHANGED.get();

    settings.update(cx, |settings, cx| {
        settings.write_scripts(base, scripts(&["check", "lint"]), cx);
    });
    wait_until(cx, |cx| {
        settings.read_with(cx, |settings, _| settings.failure().is_some())
    });
    settings.read_with(cx, |settings, _| {
        assert_eq!(settings.failure(), Some(changed));
    });

    let app = settings.read_with(cx, |settings, _| settings.app.clone());
    let secrets = cx.new(|cx| RepoSecrets::new(app, Some(project_id(1)), cx));
    wait_until(cx, |cx| secrets.read_with(cx, |secrets, _| !secrets.busy));
    secrets.update(cx, |secrets, cx| {
        let link = Infisical {
            project_id: "p".to_owned(),
            environment: "dev".to_owned(),
            path: None,
            recursive: None,
            site_url: None,
            project_name: None,
        };
        secrets.save_link(link, cx);
    });
    wait_until(cx, |_| fake.requests("write_infisical").len() == 1);
    wait_until(cx, |cx| {
        secrets.read_with(cx, |secrets, _| {
            secrets.shown_failure().map(AsRef::as_ref) == Some(changed)
        })
    });
}

#[gpui::test]
fn a_pane_with_no_client_to_ask_says_its_computer_is_not_connected(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let settings =
        cx.new(|_| RepoSettings::shown(app, Some(project_id(1)), Some(view(scripts(&["check"])))));

    settings.update(cx, RepoSettings::restore);

    settings.read_with(cx, |settings, _| {
        assert!(!settings.pending());
        assert_eq!(
            settings.failure(),
            Some(crate::strings::repo_settings::NOT_CONNECTED.get()),
            "a request that never left isn't dropped without a word"
        );
    });
}
