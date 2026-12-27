//! What Add, Edit, the scope's chips and Remove send to the daemon: the
//! pickups and scope the picked Workspace's file should hold.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_client::{AutomationList, AutomationView};
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope, PickupSettings};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_core::paths::Places;
use ensemblr_ui::dialog;
use gpui::{AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::PickupSection;
use super::form::{self, PickupForm};
use crate::model::automations::testing::{list, view as command_view};
use crate::model::pickup::Field;
use crate::model::pickup::testing::{link, name, picked, pickup, view};
use crate::model::pickup_choices::{Links, List, Sources};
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
            linear_projects: vec!["Site".to_owned()],
            kaneo_projects: vec!["OPS".to_owned()],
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
    answer_listing(view(
        "build",
        block,
        AutomationState::On,
        held.scope.clone(),
    ))
}

/// The daemon's answer to a list of automations that holds `only`.
fn answer_listing(only: AutomationView) -> Value {
    let mut answer = to_json(list(vec![only], false));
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
        Self::serving(written, listed(), cx)
    }

    /// The rig on a daemon that answers a pickup write with `written` and
    /// every automation request with `answer`.
    fn serving(written: Value, answer: Value, cx: &'a mut TestAppContext) -> Self {
        let read = Arc::new(Mutex::new(to_json(settings_view())));
        Self::holding(read, Arc::new(Mutex::new(written)), answer, cx)
    }

    /// The rig on a daemon that answers a read of the settings with what
    /// `read` holds then, a pickup write with what `written` holds then, and
    /// every automation request with `answer`.
    fn holding(
        read: Arc<Mutex<Value>>,
        written: Arc<Mutex<Value>>,
        answer: Value,
        cx: &'a mut TestAppContext,
    ) -> Self {
        FakeDaemon::allow(cx);
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        cx.update(|cx| cx.set_global(Choices(Sources::default())));
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([to_json(project(1, "concierge"))]),
                &json!([to_json(workspace(1, 1, "warm-otter"))]),
            ),
            Some("read_repo_settings") => {
                let read = read.lock().unwrap_or_else(PoisonError::into_inner);
                json!({"ok": {"type": "repo_settings", "view": *read}})
            }
            Some("write_pickup") => {
                let written = written.lock().unwrap_or_else(PoisonError::into_inner);
                written.clone()
            }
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

    /// Draws a frame and gives where the element probed as `probe`, which
    /// must be in it, was drawn.
    fn drawn(&mut self, probe: &str) -> Bounds<Pixels> {
        ensemblr_ui::probe::clear();
        self.window.update(|window, _| window.refresh());
        self.window.run_until_parked();
        ensemblr_ui::probe::bounds(probe).expect("the element draws")
    }

    /// Clicks the element probed as `probe`.
    fn click(&mut self, probe: &str) {
        let at = self.drawn(probe).center();
        self.window.simulate_click(at, gpui::Modifiers::none());
    }

    /// The automation requests sent that ask for `op`.
    fn asked(&self, op: &str) -> Vec<Value> {
        let sent = self.fake.requests("automation");
        sent.into_iter()
            .filter(|request| request["op"] == op)
            .collect()
    }

    /// Whether a request of the section's is on its way to the daemon.
    fn pending(&mut self) -> bool {
        let automations = self
            .section
            .read_with(self.window, |section, _| section.automations.clone());
        automations.read_with(self.window, |automations, _| automations.pending())
    }

    /// Clicks the × at the right end of the scope chip probed as `probe`.
    fn remove_chip(&mut self, probe: &str) {
        let chip = self.drawn(probe);
        let at = gpui::point(chip.right() - gpui::px(10.), chip.center().y);
        self.window.simulate_click(at, gpui::Modifiers::none());
    }

    /// The `next` of every pickup write sent, once there are `count`.
    fn all_written(&mut self, count: usize) -> Vec<PickupSettings> {
        let fake = &self.fake;
        wait_until(self.window, |_| {
            fake.requests("write_pickup").len() >= count
        });
        let sent = fake.requests("write_pickup");
        let next = sent.iter().map(|sent| sent["next"].clone());
        next.map(|next| serde_json::from_value(next).expect("next"))
            .collect()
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
            section.refused(cx).map(AsRef::<str>::as_ref),
            Some(crate::strings::pickup::FILE_CHANGED.get())
        );
        assert_eq!(section.settings.read(cx).failure(), None);
    });
}

#[gpui::test]
fn a_write_that_would_lose_text_says_to_change_the_file(cx: &mut TestAppContext) {
    let refused = json!({"err": {"code": "invalid_request", "field": "next"}});
    let rig = Rig::answering(refused, cx);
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
            section.refused(cx).map(AsRef::<str>::as_ref),
            Some(crate::strings::pickup::FILE_UNWRITABLE.get())
        );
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

#[gpui::test]
fn a_command_turned_into_a_pickup_is_not_approved_from_the_pickups_row(cx: &mut TestAppContext) {
    let merged = command_view("build", "just audit", AutomationState::Off);
    let done = json!({"ok": {"type": "done"}});
    let mut rig = Rig::serving(done, answer_listing(merged), cx);

    rig.click("pickup-switch-0");

    assert!(!rig.pending(), "a row that isn't merged sends nothing");
    assert_eq!(rig.asked("enable"), Vec::<Value>::new());
    assert!(
        ensemblr_ui::probe::bounds("pickup-run-now-0").is_none(),
        "nor offers to run the command under it"
    );
}

#[gpui::test]
fn enabling_a_merged_pickup_the_workspace_list_lacks_sends_what_the_row_shows(
    cx: &mut TestAppContext,
) {
    let block = held().pickups[&name("build")].clone();
    let merged = view("audit", &block, AutomationState::Off, held().scope);
    let ops = link(LinkKind::Container, "Operations", &[]);
    let links_shown = [7; 32];
    let mut answer = answer_listing(merged);
    answer["ok"]["links"] = to_json([picked(LinkTracker::Linear, vec![ops])]);
    answer["ok"]["links_shown"] = to_json(links_shown);
    let repository = "github.com/octocat/upstream";
    answer["ok"]["repository"] = json!({"state": "read", "name": repository});
    let done = json!({"ok": {"type": "done"}});
    let mut rig = Rig::serving(done, answer, cx);

    rig.click("pickup-switch-0");

    wait_until(rig.window, |_| {
        rig.fake
            .requests("automation")
            .iter()
            .any(|request| request["op"] == "enable")
    });
    let asked = &rig.asked("enable")[0];
    assert_eq!(asked["automation"], to_json(name("audit")));
    let shown = block.action.shown(links_shown, Some(repository));
    assert_eq!(asked["shown"], to_json(shown));
}

#[gpui::test]
fn editing_each_field_of_a_pickup_writes_what_the_fields_spell(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(Some("build"));
    rig.set(&form, |form| &form.marker, "Queued");
    let prompt = form.read_with(rig.window, |form, _| form.prompt.clone());
    rig.window.update(|window, cx| {
        prompt.update(cx, |input, cx| input.set_value("/build", window, cx));
    });
    rig.set(&form, |form| &form.every, "2h");
    rig.set(&form, |form| &form.at_most, "5");

    rig.submit();

    let mut expected = pickup("Queued", "/build", "2h");
    if let Action::Pickup { max_active, .. } = &mut expected.action {
        *max_active = PickupLimit::new(5).expect("in range");
    }
    let next = rig.written();
    assert_eq!(next.pickups.get(&name("build")), Some(&expected));
    assert_eq!(next.scope, held().scope);
}

#[gpui::test]
fn each_scope_list_takes_an_entry(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let lists = [List::LinearTeams, List::LinearProjects, List::KaneoProjects];

    for (sent, list) in lists.into_iter().enumerate() {
        let section = rig.section.clone();
        section.update(rig.window, |section, cx| {
            section.change_scope(list, cx, |entries| entries.push("NEW".to_owned()));
        });
        let next = rig.all_written(sent + 1).remove(sent);
        let mut expected = list.of(&held().scope).to_vec();
        expected.push("NEW".to_owned());
        assert_eq!(list.of(&next.scope), expected, "{list:?}");
        assert_eq!(next.pickups, held().pickups);
    }
}

#[gpui::test]
fn each_scope_chip_removes_its_entry(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let lists = [List::LinearTeams, List::LinearProjects, List::KaneoProjects];

    for (sent, list) in lists.into_iter().enumerate() {
        let settings = rig
            .section
            .read_with(rig.window, |section, _| section.settings.clone());
        wait_until(rig.window, |cx| {
            settings.read_with(cx, |settings, _| !settings.pending())
        });
        rig.remove_chip(&format!("pickup-chip-{list:?}-0"));
        let next = rig.all_written(sent + 1).remove(sent);
        assert_eq!(list.of(&next.scope), Vec::<String>::new(), "{list:?}");
    }
}

#[gpui::test]
fn an_edit_made_under_the_dialog_is_never_written_over(cx: &mut TestAppContext) {
    let read = Arc::new(Mutex::new(to_json(settings_view())));
    let written = Arc::new(Mutex::new(json!({"err": {"code": "settings_changed"}})));
    let (file, answer) = (Arc::clone(&read), Arc::clone(&written));
    let mut rig = Rig::holding(read, written, listed(), cx);
    let form = rig.open(Some("build"));
    let mut theirs = settings_view();
    let block = pickup("Ready for agent", "/theirs", "15m");
    theirs.pickup.pickups.insert(name("build"), block);
    *file.lock().unwrap_or_else(PoisonError::into_inner) = to_json(&theirs);
    rig.set(&form, |form| &form.every, "1h");
    rig.submit();
    let settings = rig
        .section
        .read_with(rig.window, |section, _| section.settings.clone());
    wait_until(rig.window, |cx| {
        settings.read_with(cx, |settings, _| {
            !settings.pending() && settings.view().map(|view| &view.pickup) == Some(&theirs.pickup)
        })
    });

    rig.submit();
    rig.window.run_until_parked();

    assert!(form.read_with(rig.window, |form, cx| form.next(cx).is_none()));
    assert_eq!(
        rig.fake.requests("write_pickup").len(),
        1,
        "no second write"
    );

    *answer.lock().unwrap_or_else(PoisonError::into_inner) = json!({"ok": {
        "type": "workspace",
        "summary": to_json(workspace(1, 1, "warm-otter")),
        "notices": [],
    }});
    rig.window.update(|window, cx| {
        use gpui_component::WindowExt as _;
        window.close_dialog(cx);
    });
    let form = rig.open(Some("build"));
    rig.set(&form, |form| &form.every, "1h");
    rig.submit();

    let next = rig.all_written(2).remove(1);
    assert_eq!(
        next.pickups.get(&name("build")),
        Some(&pickup("Ready for agent", "/theirs", "1h"))
    );
}

#[gpui::test]
fn the_first_pickup_goes_by_the_links_picked_in_the_app(cx: &mut TestAppContext) {
    let ops = link(LinkKind::Container, "OPS", &[]);
    let picked = vec![picked(LinkTracker::Linear, vec![ops])];
    let mut answer = to_json(AutomationList {
        links: picked.clone(),
        ..list(Vec::new(), false)
    });
    answer["type"] = json!("automation");
    answer["answer"] = json!("listed");
    let mut rig = Rig::serving(json!({}), json!({"ok": answer}), cx);

    let form = rig.open(None);

    let links = rig.window.update(|_, cx| form.read(cx).links(cx));
    assert_eq!(links, Links::of(&held().scope, &picked));
    assert_ne!(links, Links::of(&held().scope, &[]));
}

#[gpui::test]
fn a_long_list_of_picked_links_opens_from_its_count(cx: &mut TestAppContext) {
    let teams = (1..=9).map(|n| link(LinkKind::Container, &format!("Team {n}"), &[]));
    let links = vec![picked(LinkTracker::Linear, teams.collect())];
    let block = held().pickups[&name("build")].clone();
    let merged = view("build", &block, AutomationState::Off, held().scope);
    let mut answer = answer_listing(merged);
    answer["ok"]["links"] = to_json(&links);
    let mut rig = Rig::serving(json!({}), answer, cx);
    let height = || {
        let card = ensemblr_ui::probe::bounds("pickup-section").expect("the section draws");
        card.size.height
    };
    let folded = height();

    rig.click("pickup-links-linear");
    assert!(height() > folded + gpui::px(9. * 14.));
    rig.click("pickup-links-linear");
    assert_eq!(height(), folded);
}

/// [`held`]'s block, batching.
fn batched() -> Automation {
    let mut block = held().pickups[&name("build")].clone();
    if let Action::Pickup { batch, .. } = &mut block.action {
        *batch = true;
    }
    block
}

#[gpui::test]
fn the_batch_switch_writes_batch(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let form = rig.open(Some("build"));
    assert!(!form.read_with(rig.window, |form, _| form.batch));

    rig.click("pickup-batch");
    rig.submit();

    assert_eq!(rig.written().pickups.get(&name("build")), Some(&batched()));
}

#[gpui::test]
fn editing_another_field_of_a_batched_pickup_keeps_the_batch(cx: &mut TestAppContext) {
    let mut held_batched = settings_view();
    held_batched.pickup.pickups.insert(name("build"), batched());
    let read = Arc::new(Mutex::new(to_json(&held_batched)));
    let written = Arc::new(Mutex::new(json!({"ok": {"type": "done"}})));
    let mut rig = Rig::holding(read, written, listed(), cx);
    let form = rig.open(Some("build"));
    assert!(form.read_with(rig.window, |form, _| form.batch));

    rig.set(&form, |form| &form.every, "2h");
    rig.submit();

    let next = &rig.all_written(1)[0];
    let block = &next.pickups[&name("build")];
    assert_eq!(block.action, batched().action);
    assert_eq!(block.every.to_string(), "2h");
}

#[gpui::test]
fn only_a_batched_row_says_that_it_batches(cx: &mut TestAppContext) {
    let done = json!({"ok": {"type": "done"}});
    let merged = view("build", &batched(), AutomationState::Off, held().scope);
    let mut rig = Rig::serving(done, answer_listing(merged), cx);

    rig.drawn("pickup-batched-0");
}

#[gpui::test]
fn an_unbatched_row_says_nothing_of_batches(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);

    rig.drawn("pickup-switch-0");

    assert!(ensemblr_ui::probe::bounds("pickup-batched-0").is_none());
}
