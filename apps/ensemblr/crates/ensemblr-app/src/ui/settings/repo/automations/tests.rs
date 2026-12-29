//! What Repository → Automations does when its buttons and keys are used,
//! against a fake daemon.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_client::{
    AutomationHost, AutomationList, FleetList, FleetMember, FleetView, ListenSetting, MachineRef,
    PickupNotice, RepositoryHost,
};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::paths::Places;
use ensemblr_ui::dialog;
use gpui::{AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use super::AutomationsPane;
use super::form::{self, AutomationForm, Opened};
use crate::model::View;
use crate::model::automation_machines::testing::host;
use crate::model::automations::draft::Kind;
use crate::model::automations::testing::{command, declared, list, name, pickup};
use crate::model::environment::UNKNOWN;
use crate::model::pickup_choices::Sources;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until, wait_until_window};
use crate::state::pickup_choices::Fixture as Choices;

/// `value` as JSON; panics when it can't be.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// What the file of Workspace 1 holds.
type File = BTreeMap<AutomationName, Automation>;

/// The daemon's answer to a list that holds `list`.
fn listing(list: &AutomationList) -> Value {
    let mut answer = to_json(list);
    answer["type"] = json!("automation");
    answer["answer"] = json!("listed");
    json!({"ok": answer})
}

/// The settings read from `workspace`, holding `file`.
fn settings_view(workspace: Option<u128>, file: &File) -> Value {
    let view = RepoSettingsView {
        project: project_id(1),
        workspace: workspace.map(workspace_id),
        path: PathBuf::from("/code/website/.ensemblr/settings.toml"),
        file: RepoFile::Parsed,
        keys: Vec::new(),
        scripts: ensemblr_core::settings::Scripts::default(),
        infisical: None,
        diagnostics: Vec::new(),
        stranded: false,
        automations: file.clone(),
    };
    json!({"ok": {"type": "repo_settings", "view": to_json(view)}})
}

/// The daemon's answer to a request that made or changed Workspace `n`.
fn workspace_answer(n: u128) -> Value {
    json!({"ok": {
        "type": "workspace",
        "summary": to_json(workspace(n, 1, "warm-otter")),
        "notices": [],
    }})
}

/// What the fake daemon holds.
struct Daemon {
    /// The live Workspaces it subscribes with.
    workspaces: Vec<Value>,
    /// Its list of automations.
    listed: AutomationList,
    /// Workspace 1's file, and the checkout's while there is none.
    file: File,
    /// The answer to each write of the file, in turn; then it is written.
    writes: Vec<Value>,
    /// The repository's `origin`.
    origin: Option<&'static str>,
}

impl Daemon {
    /// A repository with one live Workspace and nothing declared.
    fn empty() -> Self {
        Self {
            workspaces: vec![to_json(workspace(1, 1, "warm-otter"))],
            listed: list(Vec::new(), false),
            file: File::new(),
            writes: Vec::new(),
            origin: None,
        }
    }

    /// The same with no live Workspace.
    fn cloneless() -> Self {
        Self {
            workspaces: Vec::new(),
            ..Self::empty()
        }
    }
}

/// The page over a fake daemon, in a window that can show dialogs.
struct Rig<'a> {
    _runtime: tokio::runtime::Runtime,
    fake: FakeDaemon,
    app: Entity<AppState>,
    pane: Entity<AutomationsPane>,
    /// What the file holds now.
    file: Arc<Mutex<File>>,
    window: &'a mut VisualTestContext,
}

impl<'a> Rig<'a> {
    /// The rig on `daemon`, once the list and the file arrived.
    fn new(daemon: Daemon, cx: &'a mut TestAppContext) -> Self {
        FakeDaemon::allow(cx);
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        cx.update(|cx| cx.set_global(Choices(Sources::default())));
        let Daemon {
            workspaces,
            listed,
            file,
            writes,
            origin,
        } = daemon;
        let mut website = project(1, "website");
        website.origin = origin.map(str::to_owned);
        let answer = listing(&listed);
        let writes = Arc::new(Mutex::new(writes));
        let file = Arc::new(Mutex::new(file));
        let held_file = Arc::clone(&file);
        let made = Arc::new(Mutex::new(!workspaces.is_empty()));
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("subscribe_workspaces") => {
                subscribed(&json!([to_json(&website)]), &json!(workspaces))
            }
            Some("read_repo_settings") => {
                let held = made.lock().unwrap_or_else(PoisonError::into_inner);
                let file = held_file.lock().unwrap_or_else(PoisonError::into_inner);
                let second = request["workspace"] == json!(workspace_id(2));
                settings_view((*held).then_some(if second { 2 } else { 1 }), &file)
            }
            Some("create_workspace") => {
                let mut made = made.lock().unwrap_or_else(PoisonError::into_inner);
                let n = if *made { 2 } else { 1 };
                *made = true;
                workspace_answer(n)
            }
            Some("write_automations") => {
                let mut writes = writes.lock().unwrap_or_else(PoisonError::into_inner);
                if writes.is_empty() {
                    workspace_answer(1)
                } else {
                    writes.remove(0)
                }
            }
            Some("automation") => answer.clone(),
            _ => done(),
        });
        let dir = std::env::temp_dir().join("ensemblr-app-test-automations-page");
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
        app.update(cx, |app, cx| {
            let route = Route {
                project: Some(project_id(1)),
                ..Route::opened_from(View::Workspace, Pane::RepoAutomations)
            };
            app.show(View::Settings(route), cx);
        });
        let mut pane = None;
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|cx| AutomationsPane::new(&app, Some(project_id(1)), cx));
            pane = Some(body.clone());
            gpui::base::Root::new(body, window, cx)
        });
        let pane = pane.expect("the page was made");
        wait_until(window, |cx| {
            pane.read_with(cx, |pane, cx| {
                pane.settings.read(cx).view().is_some()
                    && pane.automations.read(cx).list().is_some()
            })
        });
        Self {
            _runtime: runtime,
            fake,
            app,
            pane,
            file,
            window,
        }
    }

    /// Draws a frame and gives where the element probed as `probe`, which must
    /// be in it, was drawn.
    fn drawn(&mut self, probe: &str) -> Bounds<Pixels> {
        ensemblr_ui::probe::clear();
        self.window.update(|window, _| window.refresh());
        self.window.run_until_parked();
        ensemblr_ui::probe::bounds(probe).unwrap_or_else(|| panic!("{probe} draws"))
    }

    /// Clicks the element probed as `probe`.
    fn click(&mut self, probe: &str) {
        let at = self.drawn(probe).center();
        self.window.simulate_click(at, gpui::Modifiers::none());
        self.window.run_until_parked();
    }

    /// Opens the Add dialog of a `kind` and returns it.
    fn open(&mut self, kind: Kind, editing: Option<&str>) -> Entity<AutomationForm> {
        let pane = self.pane.clone();
        let form = self.window.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                form::open(
                    Opened {
                        settings: pane.settings.clone(),
                        automations: pane.automations.clone(),
                        choices: pane.choices.clone(),
                        kind,
                        editing: editing.map(name),
                    },
                    window,
                    cx,
                )
            })
        });
        self.window.run_until_parked();
        form
    }

    /// Has `form` save into the live Workspace 1.
    fn save_there(&mut self, form: &Entity<AutomationForm>) {
        form.update(self.window, |form, _| {
            form.save_in = crate::state::repo_settings::SaveIn::Workspace(workspace_id(1));
        });
    }

    /// Types `text` over the field `field` picks of `form`.
    fn set(
        &mut self,
        form: &Entity<AutomationForm>,
        field: fn(&AutomationForm) -> &Entity<gpui_component::input::InputState>,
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
        self.window.run_until_parked();
    }

    /// Submits `form` and returns its answer.
    fn answer(&mut self, form: &Entity<AutomationForm>) -> Result<bool, gpui::SharedString> {
        let answer = form.update_in(self.window, |form, window, cx| {
            dialog::Dialog::submit(form, window, cx)
        });
        let said = std::rc::Rc::new(std::cell::RefCell::new(None));
        let heard = std::rc::Rc::clone(&said);
        self.window
            .spawn(async move |_| *heard.borrow_mut() = Some(answer.await))
            .detach();
        wait_until(self.window, |_| said.borrow().is_some());
        said.take().expect("an answer")
    }

    /// Puts `block`, or nothing, in the file as `audit`.
    fn put(&self, block: Option<Automation>) {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        *file = block
            .map(|block| (name("audit"), block))
            .into_iter()
            .collect();
    }

    /// Pushes a list whose `audit` is `block`.
    fn merge(&mut self, block: &Automation) {
        let pushed = list(
            vec![declared("audit", block, AutomationState::Changed)],
            false,
        );
        self.app.update(self.window, |app, cx| {
            let event = ensemblr_client::WorkspacesEvent::AutomationsChanged(pushed);
            app.receive(crate::state::app::Feed::Event(event), cx);
        });
        self.window.run_until_parked();
    }

    /// The files written, once there are `count`.
    fn written(&mut self, count: usize) -> Vec<File> {
        let fake = &self.fake;
        wait_until(self.window, |_| {
            fake.requests("write_automations").len() >= count
        });
        let sent = fake.requests("write_automations");
        let next = sent.iter().map(|sent| sent["next"].clone());
        next.map(|next| serde_json::from_value(next).expect("next"))
            .collect()
    }

    /// The automation requests sent that ask for `op`.
    fn asked(&self, op: &str) -> Vec<Value> {
        let sent = self.fake.requests("automation");
        sent.into_iter()
            .filter(|request| request["op"] == op)
            .collect()
    }

    /// How many Workspaces were asked for.
    fn creates(&self) -> usize {
        self.fake.requests("create_workspace").len()
    }
}

#[gpui::test]
fn adding_a_pickup_writes_the_block_into_the_live_workspace(cx: &mut TestAppContext) {
    let mut rig = Rig::new(Daemon::empty(), cx);
    let form = rig.open(Kind::Pickup, None);
    rig.save_there(&form);
    rig.set(&form, |form| &form.name, "implement");
    rig.set(&form, |form| &form.marker, "Ready for agent");
    let prompt = form.read_with(rig.window, |form, _| form.prompt.clone());
    rig.window.update(|window, cx| {
        prompt.update(cx, |input, cx| input.set_value("/go", window, cx));
    });

    rig.submit();

    let written = rig.written(1);
    assert_eq!(
        written[0],
        File::from([(name("implement"), pickup("Ready for agent", "/go", "15m"))])
    );
    assert_eq!(rig.creates(), 0);
}

#[gpui::test]
fn adding_a_command_by_keyboard_with_no_workspace_makes_one_first(cx: &mut TestAppContext) {
    let mut rig = Rig::new(Daemon::cloneless(), cx);
    rig.click("automations-add-command");

    rig.window.simulate_input("audit");
    rig.window.simulate_keystrokes("tab");
    rig.window.simulate_input("just audit");
    rig.window.simulate_keystrokes("tab enter");

    let written = rig.written(1);
    let added = written[0].get(&name("audit")).expect("the block");
    assert_eq!(rig.creates(), 1);
    assert!(matches!(
        &added.action,
        ensemblr_core::automation::declaration::Action::Command { command, .. }
            if command == "just audit"
    ));
}

#[gpui::test]
fn a_write_refused_after_the_workspace_was_made_makes_no_second_one(cx: &mut TestAppContext) {
    let refused = json!({"err": {"code": "settings_changed"}});
    let mut rig = Rig::new(
        Daemon {
            writes: vec![refused],
            ..Daemon::cloneless()
        },
        cx,
    );
    let form = rig.open(Kind::Command, None);
    rig.set(&form, |form| &form.name, "audit");
    let line = form.read_with(rig.window, |form, _| form.command.clone());
    rig.window.update(|window, cx| {
        line.update(cx, |input, cx| input.set_value("just audit", window, cx));
    });

    rig.submit();
    rig.written(1);
    wait_until(rig.window, |cx| {
        form.read_with(cx, |form, _| {
            form.save_in == crate::state::repo_settings::SaveIn::Workspace(workspace_id(1))
        })
    });
    rig.submit();
    rig.written(2);

    assert_eq!(rig.creates(), 1);
}

#[gpui::test]
fn setting_up_the_factory_types_adopt_into_one_unsent_tab(cx: &mut TestAppContext) {
    let mut rig = Rig::new(Daemon::cloneless(), cx);

    rig.click("automations-set-up-factory");
    let app = rig.app.clone();
    wait_until(rig.window, |cx| {
        app.read_with(cx, |app, _| {
            !app.chat().draft_texts(workspace_id(1)).is_empty()
        })
    });

    let typed = app.read_with(rig.window, |app, _| app.chat().draft_texts(workspace_id(1)));
    assert_eq!(typed, ["/factory:adopt"]);
    assert_eq!(rig.creates(), 1);
    assert_eq!(rig.fake.requests("send_message").len(), 0);
}

#[gpui::test]
fn a_commands_switch_sends_the_command_its_row_shows(cx: &mut TestAppContext) {
    let block = command("just audit", "24h");
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![declared("audit", &block, AutomationState::Off)], false),
            file: File::from([(name("audit"), block)]),
            ..Daemon::empty()
        },
        cx,
    );

    rig.click("automation-switch-0");

    let fake = &rig.fake;
    wait_until(rig.window, |_| {
        fake.requests("automation")
            .iter()
            .any(|request| request["op"] == "enable")
    });
    let sent = rig.asked("enable");
    assert_eq!(sent[0]["automation"], "audit");
    assert_eq!(sent[0]["shown"]["command"], "just audit");
}

#[gpui::test]
fn the_one_button_of_a_row_that_is_on_runs_it(cx: &mut TestAppContext) {
    let block = command("just audit", "24h");
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![declared("audit", &block, AutomationState::On)], false),
            file: File::from([(name("audit"), block)]),
            ..Daemon::empty()
        },
        cx,
    );

    rig.click("automation-fix-0");

    let fake = &rig.fake;
    wait_until(rig.window, |_| {
        fake.requests("automation")
            .iter()
            .any(|request| request["op"] == "run_now")
    });
}

#[gpui::test]
fn an_edit_writes_what_the_fields_spell_over_the_block(cx: &mut TestAppContext) {
    let block = command("just audit", "24h");
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![declared("audit", &block, AutomationState::On)], false),
            file: File::from([(name("audit"), block)]),
            ..Daemon::empty()
        },
        cx,
    );
    let form = rig.open(Kind::Command, Some("audit"));
    rig.save_there(&form);
    rig.set(&form, |form| &form.every, "1h");

    rig.submit();

    let written = rig.written(1);
    assert_eq!(
        written[0].get(&name("audit")),
        Some(&command("just audit", "1h"))
    );
}

#[gpui::test]
fn a_save_makes_a_workspace_unless_the_block_is_pending_in_one(cx: &mut TestAppContext) {
    use crate::state::repo_settings::SaveIn;

    let merged = command("just audit", "24h");
    let written = File::from([
        (name("audit"), merged.clone()),
        (name("links"), command("just links", "1h")),
    ]);
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![declared("audit", &merged, AutomationState::On)], false),
            file: written,
            ..Daemon::empty()
        },
        cx,
    );
    let into = |rig: &mut Rig<'_>, kind, editing| {
        let form = rig.open(kind, editing);
        form.read_with(rig.window, |form, _| form.save_in)
    };

    assert_eq!(into(&mut rig, Kind::Pickup, None), SaveIn::New);
    assert_eq!(into(&mut rig, Kind::Command, Some("audit")), SaveIn::New);
    assert_eq!(
        into(&mut rig, Kind::Command, Some("links")),
        SaveIn::Workspace(workspace_id(1))
    );
}

/// The daemon of `block`, turned on as `audit` and held by Workspace 1 too.
fn auditing(block: &Automation) -> Daemon {
    Daemon {
        listed: list(vec![declared("audit", block, AutomationState::On)], false),
        file: File::from([(name("audit"), block.clone())]),
        ..Daemon::empty()
    }
}

#[gpui::test]
fn a_changed_interval_leaves_a_command_of_several_lines_as_it_was(cx: &mut TestAppContext) {
    let text = "cd web\njust audit\n";
    let mut rig = Rig::new(auditing(&command(text, "24h")), cx);
    let form = rig.open(Kind::Command, Some("audit"));
    rig.save_there(&form);
    rig.set(&form, |form| &form.every, "1h");

    rig.submit();

    let written = rig.written(1);
    assert_eq!(written[0].get(&name("audit")), Some(&command(text, "1h")));
}

#[gpui::test]
fn an_edit_whose_merged_block_changed_is_refused_once_and_then_saved(cx: &mut TestAppContext) {
    let mut rig = Rig::new(auditing(&command("just audit", "24h")), cx);
    let form = rig.open(Kind::Command, Some("audit"));
    form.update(rig.window, |form, _| {
        form.save_in = crate::state::repo_settings::SaveIn::New;
    });
    let merged = command("just audit --all", "24h");
    rig.merge(&merged);
    rig.put(Some(merged));
    rig.set(&form, |form| &form.every, "1h");

    assert!(rig.answer(&form).is_err());
    assert_eq!(rig.creates(), 0);
    assert_eq!(rig.fake.requests("write_automations").len(), 0);

    assert_eq!(rig.answer(&form), Ok(true));
    let written = rig.written(1);
    assert_eq!(
        written[0].get(&name("audit")),
        Some(&command("just audit", "1h"))
    );
}

#[gpui::test]
fn a_block_only_a_new_workspace_held_is_expected_in_that_one_alone(cx: &mut TestAppContext) {
    use crate::state::repo_settings::SaveIn;

    let merged = command("just audit", "24h");
    let mut rig = Rig::new(auditing(&merged), cx);
    let form = rig.open(Kind::Command, Some("audit"));
    form.update(rig.window, |form, _| form.save_in = SaveIn::New);
    let ahead = command("just audit --all", "24h");
    rig.put(Some(ahead.clone()));
    rig.set(&form, |form| &form.every, "1h");

    assert!(rig.answer(&form).is_err());

    let mut expected_in = |n: u128| {
        form.update(rig.window, |form, cx| {
            form.save_in = SaveIn::Workspace(workspace_id(n));
            form.change(cx).expect("a change").expected
        })
    };
    assert_eq!(expected_in(2), Some(ahead));
    assert_eq!(expected_in(3), Some(merged));
}

/// Removes `audit`, `holds` being the block its row showed for Workspace `n`,
/// and returns what the page then says is wrong, once it does.
fn removal_refused(rig: &mut Rig<'_>, n: u128, holds: Automation) -> String {
    let shown = super::row::Written {
        name: name("audit"),
        into: crate::state::repo_settings::SaveIn::Workspace(workspace_id(n)),
        workspace: Some("calm-heron".to_owned()),
        holds: Some(holds),
    };
    rig.pane.update_in(rig.window, |pane, window, cx| {
        pane.write_over(&shown, None, window, cx);
    });
    let pane = rig.pane.clone();
    wait_until(rig.window, |cx| {
        pane.read_with(cx, |pane, _| pane.refused.is_some())
    });
    pane.read_with(rig.window, |pane, _| pane.refused.clone())
        .expect("a refusal")
        .to_string()
}

#[gpui::test]
fn a_removal_from_a_workspace_that_went_writes_nowhere_else(cx: &mut TestAppContext) {
    let block = command("just audit", "24h");
    let mut rig = Rig::new(auditing(&block), cx);

    let why = removal_refused(&mut rig, 9, block);

    assert!(why.contains("calm-heron"), "{why}");
    assert_eq!(rig.creates(), 0);
    assert_eq!(rig.fake.requests("write_automations").len(), 0);
}

#[gpui::test]
fn a_removal_of_a_block_edited_since_it_was_shown_is_refused(cx: &mut TestAppContext) {
    let mut rig = Rig::new(auditing(&command("just audit --all", "24h")), cx);

    removal_refused(&mut rig, 1, command("just audit", "24h"));

    assert_eq!(rig.fake.requests("write_automations").len(), 0);
}

#[gpui::test]
fn a_save_goes_through_when_the_page_is_gone_before_the_workspace_is_made(cx: &mut TestAppContext) {
    let mut rig = Rig::new(Daemon::cloneless(), cx);
    let app = rig.app.clone();
    let settings = rig
        .window
        .new(|cx| super::RepoSettings::new(app, Some(project_id(1)), cx));
    let change = super::Change {
        name: name("audit"),
        block: Some(command("just audit", "24h")),
        expected: None,
    };
    let into = crate::state::repo_settings::SaveIn::New;
    settings
        .update(rig.window, |settings, cx| {
            settings.save_automation(into, change, None, cx)
        })
        .detach();
    drop(settings);

    assert_eq!(rig.written(1).len(), 1);
}

#[gpui::test]
fn a_refused_change_is_told_when_the_page_is_gone(cx: &mut TestAppContext) {
    let refused = json!({"err": {"code": "automation", "problem": "store_failed"}});
    let rig = Rig::new(
        Daemon {
            writes: vec![refused],
            ..Daemon::empty()
        },
        cx,
    );
    let app = rig.app.clone();
    let pane = rig
        .window
        .new(|cx| AutomationsPane::new(&app, Some(project_id(1)), cx));
    wait_until(rig.window, |cx| {
        pane.read_with(cx, |pane, cx| pane.settings.read(cx).view().is_some())
    });
    let change = super::Change {
        name: name("audit"),
        block: Some(command("just audit", "24h")),
        expected: None,
    };
    let into = crate::state::repo_settings::SaveIn::Workspace(workspace_id(1));
    pane.update_in(rig.window, |pane, window, cx| {
        pane.change(change, into, window, cx);
    });

    drop(pane);

    wait_until_window(rig.window, |window| {
        window.update(|window, cx| !window.notifications(cx).is_empty())
    });
}

#[gpui::test]
fn a_tracker_signed_out_beside_a_source_that_works_offers_to_connect_it(cx: &mut TestAppContext) {
    let block = pickup("Ready", "/implement", "15m");
    let mut shown = declared("implement", &block, AutomationState::On);
    if let Some(status) = &mut shown.pickup {
        status.notices = vec![PickupNotice::NotConnected {
            tracker: IssueSource::Linear,
        }];
    }
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![shown], false),
            file: File::from([(name("implement"), block)]),
            ..Daemon::empty()
        },
        cx,
    );

    rig.click("automation-aside-0");

    let view = rig.app.read_with(rig.window, |app, _| app.view());
    assert!(matches!(view, View::Settings(route) if route.pane == Pane::Integrations));
}

/// Puts this computer, which is the default, alone in a Fleet.
fn joined(rig: &mut Rig<'_>) {
    let me = FleetMember {
        key: MachineKey([1; 32]),
        environment: UNKNOWN,
        name: "Laptop".to_owned(),
        added_by: MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let view = FleetView {
        me: Some(me.clone()),
        list: FleetList {
            members: [(me.key, me.clone())].into_iter().collect(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };
    let word = AutomationHost {
        environment: UNKNOWN,
        ..host(
            1,
            Some(MachineRef {
                key: me.key,
                environment: UNKNOWN,
                name: me.name,
            }),
            Vec::new(),
        )
    };
    rig.app.update(rig.window, |app, cx| {
        app.set_fleet_for_test(view, cx);
        app.take_automation_host(UNKNOWN, word, cx);
    });
    rig.window.run_until_parked();
}

#[gpui::test]
fn the_picker_and_the_dialog_it_opens_work_by_keyboard(cx: &mut TestAppContext) {
    let daemon = Daemon {
        origin: Some("github.com/acme/website"),
        ..Daemon::empty()
    };
    let mut rig = Rig::new(daemon, cx);
    rig.window.cx.update(ensemblr_ui::focus::bind_keys);
    joined(&mut rig);
    rig.drawn("automations-runs-on-picker");

    rig.window.update(gpui::Window::focus_next);
    rig.window.run_until_parked();
    assert!(
        rig.window.update(|window, cx| window.focused(cx).is_some()),
        "a control has the focus"
    );
    rig.window.simulate_keystrokes("enter");
    rig.window.run_until_parked();
    assert!(
        rig.window.debug_bounds("choice-Laptop").is_some(),
        "the menu opened"
    );
    rig.window.simulate_keystrokes("down down enter");
    rig.window.run_until_parked();

    assert!(rig.window.debug_bounds("choose-machine").is_some());

    rig.window.simulate_keystrokes("escape");
    rig.window.run_until_parked();
    rig.window
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    rig.window.run_until_parked();

    assert!(rig.window.debug_bounds("choose-machine").is_none());
}

#[gpui::test]
fn the_machine_of_the_page_can_be_clicked_once_the_repositorys_own_left(cx: &mut TestAppContext) {
    let daemon = Daemon {
        origin: Some("github.com/acme/website"),
        ..Daemon::empty()
    };
    let mut rig = Rig::new(daemon, cx);
    joined(&mut rig);
    let word = AutomationHost {
        environment: UNKNOWN,
        repositories: vec![RepositoryHost {
            repository: "github.com/acme/website".to_owned(),
            selected: None,
            follows: false,
            stopping: Vec::new(),
            held: Some(Held::NoSelection),
        }],
        ..host(1, None, Vec::new())
    };
    rig.app.update(rig.window, |app, cx| {
        app.take_automation_host(UNKNOWN, word, cx);
    });
    rig.window.run_until_parked();

    rig.click("automations-runs-on-picker");
    let row = rig
        .window
        .debug_bounds("choice-Laptop")
        .expect("the menu opened");
    rig.window
        .simulate_click(row.center(), gpui::Modifiers::none());
    rig.window.run_until_parked();

    assert!(rig.window.debug_bounds("choose-machine").is_some());
}

/// Where an edit in [`edit_saved`] goes.
#[derive(Debug, Clone, Copy)]
enum Into {
    /// The Workspace that gave the form its block.
    Origin,
    /// A new one.
    New,
}

/// Whether an edit is saved that was opened on `shown`, which Workspace 1 or
/// else the Base branch's `merged` gave, when it goes `into` a Workspace whose
/// file then holds `there`.
fn edit_saved(
    (shown, merged): (Option<&Automation>, Option<&Automation>),
    into: Into,
    there: Option<&Automation>,
    cx: &mut TestAppContext,
) -> bool {
    let base = merged.map(|block| declared("audit", block, AutomationState::On));
    let daemon = Daemon {
        listed: list(base.into_iter().collect(), false),
        file: shown
            .map(|block| (name("audit"), block.clone()))
            .into_iter()
            .collect(),
        ..Daemon::empty()
    };
    let mut rig = Rig::new(daemon, cx);
    let form = rig.open(Kind::Command, Some("audit"));
    if matches!(into, Into::New) {
        form.update(rig.window, |form, _| {
            form.save_in = crate::state::repo_settings::SaveIn::New;
        });
    }
    rig.set(&form, |form| &form.every, "2h");
    rig.put(there.cloned());

    let saved = rig.answer(&form).is_ok();

    let writes = rig.fake.requests("write_automations").len();
    assert_eq!(writes, usize::from(saved));
    saved
}

#[gpui::test]
fn an_edit_expects_its_own_block_where_it_came_from_and_the_merged_one_elsewhere(
    cx: &mut TestAppContext,
) {
    let merged = command("just audit", "24h");
    let edited = command("just audit --all", "24h");
    let (merged, edited) = (Some(&merged), Some(&edited));
    let cases = [
        ((edited, merged), Into::Origin, edited, true),
        ((edited, merged), Into::Origin, merged, false),
        ((edited, None), Into::Origin, edited, true),
        ((edited, None), Into::Origin, None, false),
        ((edited, merged), Into::New, merged, true),
        ((edited, merged), Into::New, edited, false),
        ((edited, None), Into::New, None, true),
        ((edited, None), Into::New, edited, false),
    ];
    for (n, (opened, into, there, saved)) in cases.into_iter().enumerate() {
        assert_eq!(edit_saved(opened, into, there, cx), saved, "case {n}");
    }
}

#[gpui::test]
fn a_workspace_made_from_a_newer_base_is_said_once_and_then_written(cx: &mut TestAppContext) {
    let mut rig = Rig::new(auditing(&command("just audit", "24h")), cx);
    let form = rig.open(Kind::Command, Some("audit"));
    form.update(rig.window, |form, _| {
        form.save_in = crate::state::repo_settings::SaveIn::New;
    });
    rig.set(&form, |form| &form.every, "1h");
    rig.put(Some(command("just audit --all", "24h")));

    assert!(rig.answer(&form).is_err());
    assert_eq!(rig.answer(&form), Ok(true));

    assert_eq!(rig.creates(), 1);
}

#[gpui::test]
fn with_no_live_workspace_the_form_reads_nothing_of_an_old_file(cx: &mut TestAppContext) {
    let merged = command("just audit", "24h");
    let mut rig = Rig::new(
        Daemon {
            listed: list(vec![declared("audit", &merged, AutomationState::On)], false),
            file: File::from([
                (name("audit"), command("just old", "24h")),
                (name("sweep"), command("just sweep", "24h")),
            ]),
            ..Daemon::cloneless()
        },
        cx,
    );

    let edit = rig.open(Kind::Command, Some("audit"));
    let command = edit.read_with(rig.window, |form, cx| {
        form.command.read(cx).value().to_string()
    });
    let add = rig.open(Kind::Command, None);
    rig.set(&add, |form| &form.name, "sweep");
    let line = add.read_with(rig.window, |form, _| form.command.clone());
    rig.window.update(|window, cx| {
        line.update(cx, |input, cx| input.set_value("just sweep", window, cx));
    });

    assert_eq!(command, "just audit");
    assert!(add.read_with(rig.window, |form, cx| form.change(cx).is_some()));
}

#[gpui::test]
fn a_removal_of_a_block_the_base_branch_changed_makes_no_workspace(cx: &mut TestAppContext) {
    let block = command("just audit --all", "24h");
    let rig = Rig::new(auditing(&block), cx);
    let shown = super::row::Written {
        name: name("audit"),
        into: crate::state::repo_settings::SaveIn::New,
        workspace: None,
        holds: Some(command("just audit", "24h")),
    };

    rig.pane.update_in(rig.window, |pane, window, cx| {
        pane.write_over(&shown, None, window, cx);
    });
    let pane = rig.pane.clone();
    wait_until(rig.window, |cx| {
        pane.read_with(cx, |pane, _| pane.refused.is_some())
    });

    assert_eq!(rig.creates(), 0);
}

#[gpui::test]
fn a_refused_change_is_told_when_another_page_is_on_screen(cx: &mut TestAppContext) {
    let refused = json!({"err": {"code": "automation", "problem": "store_failed"}});
    let rig = Rig::new(
        Daemon {
            writes: vec![refused],
            ..auditing(&command("just audit", "24h"))
        },
        cx,
    );
    let shown = super::row::Written {
        name: name("audit"),
        into: crate::state::repo_settings::SaveIn::Workspace(workspace_id(1)),
        workspace: Some("warm-otter".to_owned()),
        holds: Some(command("just audit", "24h")),
    };
    rig.pane.update_in(rig.window, |pane, window, cx| {
        pane.write_over(&shown, None, window, cx);
    });

    let app = rig.app.clone();
    rig.window
        .update(|_, cx| super::row::open_pane(&app, Pane::General, None, cx));

    wait_until_window(rig.window, |window| {
        window.update(|window, cx| !window.notifications(cx).is_empty())
    });
}

#[gpui::test]
fn a_link_to_another_page_of_the_repository_keeps_its_machine(cx: &mut TestAppContext) {
    let rig = Rig::new(Daemon::empty(), cx);
    let env = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(9));
    let route = Route {
        pane: Pane::RepoAutomations,
        project: Some(project_id(1)),
        env: Some(env),
    };
    rig.app.update(rig.window, |app, cx| {
        app.show(View::Settings(route), cx);
    });

    let app = rig.app.clone();
    rig.window
        .update(|_, cx| super::row::open_pane(&app, Pane::RepoIssues, None, cx));

    let view = rig.app.read_with(rig.window, |app, _| app.view());
    assert!(
        matches!(view, View::Settings(route) if route.env == Some(env)),
        "{view:?}"
    );
}

#[gpui::test]
fn an_open_form_redraws_for_what_it_shows_and_not_for_every_change(cx: &mut TestAppContext) {
    let mut rig = Rig::new(auditing(&command("just audit", "24h")), cx);
    let form = rig.open(Kind::Command, Some("audit"));
    let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&drawn);
    let _counting = rig
        .window
        .update(|_, cx| cx.observe(&form, move |_, _| counted.set(counted.get() + 1)));

    rig.app.update(rig.window, |_, cx| cx.notify());
    rig.window.run_until_parked();
    assert_eq!(drawn.get(), 0);

    rig.merge(&command("just audit --all", "24h"));
    assert!(drawn.get() > 0);
}
