//! What Add, Edit, the scope's chips and Remove send to the daemon: the
//! pickups and scope the picked Workspace's file should hold.

use std::path::PathBuf;

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope, PickupSettings};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::paths::Places;
use ensemblr_ui::dialog;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::PickupSection;
use super::form::{self, PickupForm};
use crate::model::automations::testing::list;
use crate::model::pickup::Field;
use crate::model::pickup::testing::{name, pickup, view};
use crate::model::pickup_choices::{List, Sources};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::pickup_choices::Fixture as Choices;
use crate::state::repo_settings::RepoSettings;

/// `value` as JSON; panics when it can't be.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// What Workspace 1's file holds: the pickup `build`, three at once, over the
/// Linear team WEB.
fn held() -> PickupSettings {
    let mut block = pickup("Ready for agent", "/go", "15m");
    if let Action::Pickup { max_active, .. } = &mut block.action {
        *max_active = PickupLimit::new(3).expect("in range");
    }
    PickupSettings {
        pickups: std::iter::once((name("build"), block)).collect(),
        scope: PickupScope {
            linear_teams: vec!["WEB".to_owned()],
            ..PickupScope::default()
        },
    }
}

/// The settings read from Workspace 1, holding [`held`].
fn settings_view() -> RepoSettingsView {
    RepoSettingsView {
        project: project_id(1),
        workspace: Some(workspace_id(1)),
        path: PathBuf::from("/code/api/.ensemblr/settings.toml"),
        file: RepoFile::Parsed,
        keys: Vec::new(),
        scripts: ensemblr_core::settings::Scripts::default(),
        infisical: None,
        diagnostics: Vec::new(),
        stranded: false,
        pickup: held(),
    }
}

/// A section over a daemon whose Base branch and Workspace both declare
/// [`held`], in a window that can show dialogs.
struct Rig<'a> {
    _runtime: tokio::runtime::Runtime,
    fake: FakeDaemon,
    section: Entity<PickupSection>,
    window: &'a mut VisualTestContext,
}

/// The daemon's answer to a list of automations: [`held`]'s block, on.
fn listed() -> Value {
    let held = held();
    let block = &held.pickups[&name("build")];
    let shown = list(
        vec![view(
            "build",
            block,
            AutomationState::On,
            held.scope.clone(),
        )],
        false,
    );
    let mut answer = to_json(shown);
    answer["type"] = json!("automation");
    answer["answer"] = json!("listed");
    json!({"ok": answer})
}

impl<'a> Rig<'a> {
    /// The rig, once the list and the Workspace's file arrived.
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::answering(
            json!({"ok": {
                "type": "workspace",
                "summary": to_json(workspace(1, 1, "warm-otter")),
                "notices": [],
            }}),
            cx,
        )
    }

    /// The rig on a daemon that answers a pickup write with `written`.
    fn answering(written: Value, cx: &'a mut TestAppContext) -> Self {
        FakeDaemon::allow(cx);
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        cx.update(|cx| cx.set_global(Choices(Sources::default())));
        let read = to_json(settings_view());
        let answer = listed();
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([to_json(project(1, "concierge"))]),
                &json!([to_json(workspace(1, 1, "warm-otter"))]),
            ),
            Some("read_repo_settings") => {
                json!({"ok": {"type": "repo_settings", "view": read}})
            }
            Some("write_pickup") => written.clone(),
            Some("automation") => answer.clone(),
            _ => done(),
        });
        let dir = std::env::temp_dir().join("ensemblr-app-test-pickup");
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
        let settings = cx.new(|cx| RepoSettings::new(app.clone(), Some(project_id(1)), cx));
        settings.update(cx, |settings, cx| {
            settings.read_from(Some(workspace_id(1)), cx);
        });
        let automations = cx.new(|cx| Automations::new(app, Some(project_id(1)), cx));
        let mut section = None;
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|cx| PickupSection::new(settings.clone(), automations.clone(), cx));
            section = Some(body.clone());
            gpui::base::Root::new(body, window, cx)
        });
        let section = section.expect("the section was made");
        wait_until(window, |cx| {
            settings.read_with(cx, |settings, _| settings.view().is_some())
                && automations.read_with(cx, |automations, _| automations.list().is_some())
        });
        Self {
            _runtime: runtime,
            fake,
            section,
            window,
        }
    }

    /// Opens the Add dialog, or the Edit dialog of `editing`.
    fn open(&mut self, editing: Option<&str>) -> Entity<PickupForm> {
        let editing = editing.map(name);
        let section = self.section.clone();
        let form = self.window.update(|window, cx| {
            section.update(cx, |section, cx| {
                form::open(
                    form::Target {
                        settings: section.settings.clone(),
                        automations: section.automations.clone(),
                        choices: section.choices.clone(),
                        workspace: "warm-otter".to_owned(),
                        editing,
                    },
                    window,
                    cx,
                )
            })
        });
        self.window.run_until_parked();
        form
    }

    /// Types `text` over the field `field` picks of `form`.
    fn set(
        &mut self,
        form: &Entity<PickupForm>,
        field: fn(&PickupForm) -> &Entity<gpui_component::input::InputState>,
        text: &str,
    ) {
        let input = form.read_with(self.window, |form, _| field(form).clone());
        let text = text.to_owned();
        self.window.update(|window, cx| {
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        });
    }

    /// Presses the top dialog's button.
    fn submit(&mut self) {
        self.window.update(dialog::submit);
    }

    /// The `next` of the only write sent, once it arrives.
    fn written(&mut self) -> PickupSettings {
        let fake = &self.fake;
        wait_until(self.window, |_| !fake.requests("write_pickup").is_empty());
        let sent = fake.requests("write_pickup");
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(
            serde_json::from_value::<PickupSettings>(sent[0]["was"].clone()).expect("was"),
            held()
        );
        serde_json::from_value(sent[0]["next"].clone()).expect("next")
    }
}

#[gpui::test]
fn adding_a_pickup_sends_the_block_the_fields_spell(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(None);
    rig.set(&form, |form| &form.name, "triage");
    rig.set(&form, |form| &form.marker, " Todo ");
    let prompt = form.read_with(rig.window, |form, _| form.prompt.clone());
    rig.window.update(|window, cx| {
        prompt.update(cx, |input, cx| input.set_value("/sort", window, cx));
    });
    rig.set(&form, |form| &form.every, "1h");
    rig.set(&form, |form| &form.at_most, "1");

    rig.submit();

    let next = rig.written();
    let mut expected = pickup("Todo", "/sort", "1h");
    if let Action::Pickup { max_active, .. } = &mut expected.action {
        *max_active = PickupLimit::new(1).expect("in range");
    }
    assert_eq!(next.pickups.get(&name("triage")), Some(&expected));
    assert_eq!(next.pickups.len(), 2);
    assert_eq!(next.scope, held().scope);
}

#[gpui::test]
fn clearing_at_most_goes_back_to_the_default(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(Some("build"));
    rig.set(&form, |form| &form.at_most, "");

    rig.submit();

    let next = rig.written();
    assert_eq!(
        next.pickups.get(&name("build")),
        Some(&pickup("Ready for agent", "/go", "15m"))
    );
}

#[gpui::test]
fn a_field_with_a_problem_sends_nothing(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(Some("build"));
    rig.set(&form, |form| &form.every, "10s");

    rig.submit();
    rig.window.run_until_parked();

    assert!(!form.read_with(rig.window, |form, cx| form.next(cx).is_some()));
    assert_eq!(rig.fake.requests("write_pickup"), Vec::<Value>::new());
}

#[gpui::test]
fn a_fields_problem_shows_once_the_field_was_left(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(None);
    rig.window.update(|window, _| window.activate_window());
    rig.window.run_until_parked();
    assert!(
        form.read_with(rig.window, |form, _| form.left.is_empty()),
        "an untouched form complains of nothing"
    );

    let marker = form.read_with(rig.window, |form, _| form.marker.clone());
    rig.window.update(|window, cx| {
        marker.update(cx, |input, cx| input.focus(window, cx));
    });
    rig.window.run_until_parked();

    assert!(form.read_with(rig.window, |form, _| form.left.contains(&Field::Name)));
    assert!(form.read_with(rig.window, |form, _| !form.left.contains(&Field::Marker)));
}

#[gpui::test]
fn picking_a_team_adds_it_to_the_scope(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let section = rig.section.clone();

    section.update(rig.window, |section, cx| {
        section.change_scope(List::LinearTeams, cx, |entries| {
            entries.push("API".to_owned());
        });
    });

    let next = rig.written();
    assert_eq!(next.scope.linear_teams, ["WEB", "API"]);
    assert_eq!(next.pickups, held().pickups);
}

#[gpui::test]
fn a_refused_write_is_said_over_the_rows_only(cx: &mut TestAppContext) {
    let rig = Rig::answering(json!({"err": {"code": "settings_changed"}}), cx);
    let section = rig.section.clone();

    section.update(rig.window, |section, cx| {
        section.change_scope(List::LinearTeams, cx, |entries| {
            entries.push("API".to_owned());
        });
    });
    wait_until(rig.window, |cx| {
        section.read_with(cx, |section, _| section.refused.is_some())
    });

    section.read_with(rig.window, |section, cx| {
        assert_eq!(
            section.refused.as_deref(),
            Some(crate::strings::pickup::FILE_CHANGED.get())
        );
        assert_eq!(section.settings.read(cx).failure(), None);
    });
}

#[gpui::test]
fn removing_a_pickup_asks_first_then_drops_its_block(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let section = rig.section.clone();
    rig.window.update(|window, cx| {
        section.update(cx, |_, cx| {
            PickupSection::ask_remove(name("build"), "warm-otter", true, window, cx);
        });
    });
    rig.window.run_until_parked();
    assert!(
        rig.fake.requests("write_pickup").is_empty(),
        "nothing goes before the answer"
    );

    rig.submit();

    let next = rig.written();
    assert!(next.pickups.is_empty());
    assert_eq!(next.scope, held().scope);
}
