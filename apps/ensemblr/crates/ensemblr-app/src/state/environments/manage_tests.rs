//! What the app does with its list of Environments (phase 19, B5, B8): add,
//! replace, remove, reconnect, where a Workspace is for Open in, and what the
//! keyring answers to `ssh`.

use std::sync::Arc;

use ensemblr_client::{SocketDial, SshTarget, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::paths::Places;
use ensemblr_secrets::Store;
use gpui::{AppContext as _, TestAppContext};
use serde_json::json;

use super::askpass::{PromptKind, key_for, recalled, remember};
use super::{EnvironmentConn, Slot};
use crate::model::Connection;
use crate::model::environment::{Reach, SavedEnvironment};
use crate::model::open_remote::Remote;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

fn saved(n: u128, host: &str) -> SavedEnvironment {
    SavedEnvironment::over_ssh(
        env(n),
        format!("box {n}"),
        SshTarget {
            host: host.to_owned(),
            user: Some("me".to_owned()),
            port: None,
            identity: None,
        },
        None,
    )
}

fn ssh_of(host: &str) -> SshTarget {
    saved(2, host).ssh.expect("an ssh login")
}

fn names(app: &AppState) -> Vec<String> {
    app.saved_environments()
        .into_iter()
        .filter_map(|saved| saved.ssh.map(|ssh| ssh.host))
        .collect()
}

#[gpui::test]
fn an_added_environment_joins_the_list_and_the_same_one_added_again_replaces_its_entry(
    cx: &mut TestAppContext,
) {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.add_environment(&saved(2, "a.example.com"), cx);
        app.add_environment(&saved(3, "b.example.com"), cx);
        app.add_environment(&saved(2, "a2.example.com"), cx);
    });
    app.read_with(cx, |app, _| {
        assert_eq!(names(app), ["a2.example.com", "b.example.com"]);
    });
}

#[gpui::test]
fn removing_an_environment_forgets_it_and_leaves_the_others_in_order(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        for (n, host) in [(2, "a"), (3, "b"), (4, "c")] {
            app.add_environment(&saved(n, host), cx);
        }
        app.remove_environment(1, cx);
        app.remove_environment(9, cx);
    });
    app.read_with(cx, |app, _| assert_eq!(names(app), ["a", "c"]));
}

#[gpui::test]
fn reconnecting_dials_the_ones_that_are_not_ready_and_only_those(cx: &mut TestAppContext) {
    let app = cx.new(|_| {
        let mut down = EnvironmentConn::saved(env(2), "down".to_owned(), Reach::default());
        down.connection = Connection::Unreachable;
        let mut up = EnvironmentConn::saved(env(3), "up".to_owned(), Reach::default());
        up.connection = Connection::Ready;
        AppState::offline().with_environments(None, vec![down, up])
    });
    assert!(app.read_with(cx, |app, _| app.any_not_ready()));
    app.update(cx, AppState::reconnect_environments);
    app.read_with(cx, |app, _| {
        let rows = app.environment_rows();
        assert_eq!(
            rows[1].state,
            crate::state::environments::list::RowState::Connecting
        );
        assert_eq!(
            rows[2].state,
            crate::state::environments::list::RowState::Ready
        );
        assert_eq!(rows[1].slot, Slot::Other(0));
    });
}

#[gpui::test]
fn a_route_the_fleet_removed_is_not_shown_connecting_on_retry(cx: &mut TestAppContext) {
    let app = cx.new(|_| {
        let mut removed = EnvironmentConn::saved(env(2), "gone".to_owned(), Reach::Removed);
        removed.connection = Connection::Unreachable;
        AppState::offline().with_environments(None, vec![removed])
    });
    app.update(cx, |app, cx| app.reconnect_environment(Slot::Other(0), cx));
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.environments.others[0].connection,
            Connection::Unreachable
        );
    });
}

#[gpui::test]
fn editing_a_route_to_another_machine_follows_the_twin_it_had_demoted_again(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let own = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        _ => done(),
    });
    // Both routes reach one Machine, `env(9)`: the second is the first's twin.
    let machine = |request: &serde_json::Value| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("status") => json!({"ok": {"type": "status", "status": status_of(env(9))}}),
        _ => done(),
    };
    let first = FakeDaemon::start(machine);
    let second = FakeDaemon::start(machine);
    // Its own folder each run: the edit below saves the Environments list.
    let dir = tempfile::tempdir().expect("a temporary directory");
    let dir = dir.path();
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: own.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    app.update(cx, |app, cx| {
        for fake in [&first, &second] {
            let dial = Arc::new(SocketDial {
                socket: fake.socket().to_path_buf(),
            });
            app.add_dialed(env(9), "one machine", dial, cx);
        }
    });
    let subscriptions = |fake: &FakeDaemon| fake.requests("subscribe_workspaces").len();
    // Both start holding `env(9)`, so the first's status demotes the second
    // before it dials: wait for the second's own subscribe too.
    wait_until(cx, |cx| {
        subscriptions(&second) == 1
            && app.read_with(cx, |app, _| {
                app.environments.others[0].is_ready()
                    && app.environments.others[1].duplicate_of == Some(env(9))
            })
    });

    // Edit the first into a route to another Machine, with nothing to dial.
    let elsewhere = SavedEnvironment {
        ssh: None,
        ..saved(7, "elsewhere")
    };
    app.update(cx, |app, cx| app.edit_environment(0, &elsewhere, cx));

    // The twin is followed again: a fresh pump identifies it, and it folds.
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.environments.others[1].is_ready())
    });
    assert_eq!(subscriptions(&second), 2);
    assert_eq!(subscriptions(&first), 1, "the edited route isn't re-dialed");
}

/// What a daemon of Environment `id` says of itself.
fn status_of(id: EnvironmentId) -> serde_json::Value {
    serde_json::to_value(ensemblr_client::DaemonStatus {
        product: ensemblr_core::product::Product::built(),
        version: "0".to_owned(),
        pid: 1,
        places: Places::under(std::path::Path::new("/tmp/none")),
        environment: id,
        machine: "one machine".to_owned(),
        home: "/home/x".into(),
        addresses: Vec::new(),
    })
    .expect("a status serializes")
}

/// Builds a saved entry for the given daemon id, SSH presence and Fleet revision.
fn bigtasty(id: u128, ssh: bool, revision: u64) -> SavedEnvironment {
    let entry = saved(id, "localhost");
    SavedEnvironment {
        name: "BigTasty".to_owned(),
        ssh: entry.ssh.filter(|_| ssh).map(|target| SshTarget {
            port: Some(0),
            ..target
        }),
        fleet: Some(ensemblr_client::FleetMember {
            key: ensemblr_core::fleet::MachineKey([2; 32]),
            environment: env(2),
            name: "BigTasty".to_owned(),
            added_by: ensemblr_core::fleet::MachineKey([1; 32]),
            revision,
            addresses: Vec::new(),
            hostnames: Vec::new(),
            port: 7733,
        }),
        ..entry
    }
}

/// Starts the app with `list` in `cx` and returns the entries after checking the saved file.
fn starting_list(cx: &mut TestAppContext, list: &[SavedEnvironment]) -> Vec<SavedEnvironment> {
    let (active, bytes) =
        start_with_list_file(cx, &serde_json::to_string(list).expect("serializes"));
    assert_eq!(
        serde_json::from_str::<Vec<SavedEnvironment>>(&bytes).expect("a saved list"),
        active
    );
    active
}

/// Starts the app in `cx` with the supplied file text and returns its entries and the resulting file.
fn start_with_list_file(cx: &mut TestAppContext, text: &str) -> (Vec<SavedEnvironment>, String) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let own = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("status") => json!({"ok": {"type": "status", "status": status_of(env(1))}}),
        _ => done(),
    });
    let places = Places {
        socket: own.socket().to_path_buf(),
        ..Places::under(dir.path())
    };
    let file = super::saved::file(&places);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("creates parent");
    std::fs::write(&file, text).expect("writes");
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let active = app.read_with(cx, |app, _| app.saved_environments());
    (active, std::fs::read_to_string(file).expect("reads"))
}

#[gpui::test]
fn startup_keeps_bigtastys_ssh_entry_in_either_saved_order(cx: &mut TestAppContext) {
    let ssh = bigtasty(3, true, 59);
    let fleet_only = bigtasty(2, false, 59);
    let other = SavedEnvironment {
        fleet: None,
        ..bigtasty(4, true, 59)
    };
    for entries in [
        vec![ssh.clone(), other.clone(), fleet_only.clone()],
        vec![fleet_only, ssh.clone(), other.clone()],
    ] {
        assert_eq!(starting_list(cx, &entries), [ssh.clone(), other.clone()]);
    }
}

#[gpui::test]
fn startup_moves_a_newer_fleet_revision_to_the_ssh_survivor(cx: &mut TestAppContext) {
    let ssh = bigtasty(3, true, 59);
    let fleet_only = bigtasty(2, false, 60);
    let expected = bigtasty(3, true, 60);
    assert_eq!(starting_list(cx, &[ssh, fleet_only]), [expected]);
}

#[gpui::test]
fn startup_keeps_both_ssh_entries_that_share_a_key(cx: &mut TestAppContext) {
    let first = bigtasty(3, true, 59);
    let second = bigtasty(4, true, 58);
    let fleet_only = bigtasty(2, false, 60);
    assert_eq!(
        starting_list(cx, &[fleet_only, first, second.clone()]),
        [bigtasty(3, true, 60), second]
    );
}

#[gpui::test]
fn startup_keeps_the_first_fleet_only_entry_with_the_newest_revision(cx: &mut TestAppContext) {
    let first = bigtasty(3, false, 59);
    let second = bigtasty(2, false, 60);
    assert_eq!(
        starting_list(cx, &[first, second]),
        [bigtasty(3, false, 60)]
    );
}

#[gpui::test]
fn startup_leaves_an_unchanged_list_byte_for_byte(cx: &mut TestAppContext) {
    let entry = bigtasty(3, true, 59);
    let text = format!(
        " {}\n",
        serde_json::to_string(std::slice::from_ref(&entry)).expect("serializes")
    );
    assert_eq!(start_with_list_file(cx, &text), (vec![entry], text));
}

#[gpui::test]
fn startup_leaves_an_invalid_list_byte_for_byte(cx: &mut TestAppContext) {
    let text = " {";
    assert_eq!(
        start_with_list_file(cx, text),
        (Vec::new(), text.to_owned())
    );
}

#[gpui::test]
fn an_adopted_environment_id_reaches_the_saved_list(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let places = Places::under(dir.path());
    let file = super::saved::file(&places);
    let entry = bigtasty(3, true, 59);
    super::saved::save(&file, std::slice::from_ref(&entry)).expect("saves");
    let app = cx.new(|_| {
        let conn = EnvironmentConn::saved(entry.id, entry.name.clone(), entry.reach());
        let mut state = AppState::offline().with_environments(None, vec![conn]);
        state.places = Some(places);
        state
    });
    let status = serde_json::from_value(status_of(env(2))).expect("a status");
    app.update(cx, |app, cx| {
        app.receive_from(Slot::Other(0), crate::state::app::Feed::Status(status), cx);
    });
    let on_disk = super::saved::load(&file);
    assert_eq!(on_disk.len(), 1);
    assert_eq!(on_disk[0].id, env(2));
    assert_eq!(on_disk[0].ssh, entry.ssh);
    assert_eq!(on_disk[0].fleet, entry.fleet);
}

#[gpui::test]
fn an_unchanged_environment_id_leaves_the_saved_file_untouched(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let places = Places::under(dir.path());
    let file = super::saved::file(&places);
    let entry = bigtasty(2, true, 59);
    super::saved::save(&file, std::slice::from_ref(&entry)).expect("saves");
    let original = format!(" {}\n", std::fs::read_to_string(&file).expect("reads"));
    std::fs::write(&file, &original).expect("writes");
    let app = cx.new(|_| {
        let conn = EnvironmentConn::saved(entry.id, entry.name.clone(), entry.reach());
        let mut state = AppState::offline().with_environments(None, vec![conn]);
        state.places = Some(places);
        state
    });
    let status = serde_json::from_value(status_of(env(2))).expect("a status");
    app.update(cx, |app, cx| {
        app.receive_from(Slot::Other(0), crate::state::app::Feed::Status(status), cx);
    });
    assert_eq!(std::fs::read_to_string(&file).expect("reads"), original);
}

#[gpui::test]
fn a_workspace_is_here_or_on_a_computer_with_ssh_details(cx: &mut TestAppContext) {
    let app = cx.new(|_| {
        let mut remote = EnvironmentConn::saved(
            env(2),
            "studio".to_owned(),
            Reach::Ssh(ssh_of("studio.local"), None),
        );
        remote.connection = Connection::Ready;
        let mut state = AppState::offline().with_environments(None, vec![remote]);
        state.fold_into_saved(0, WorkspacesEvent::ProjectChanged(project(50, "p")));
        state.fold_into_saved(
            0,
            WorkspacesEvent::WorkspaceChanged(workspace(50, 50, "there")),
        );
        state
    });
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.remote_of(workspace_id(50)),
            Remote::Ssh(ssh_of("studio.local"))
        );
        assert_eq!(app.remote_of(workspace_id(51)), Remote::Own);
    });
}

#[gpui::test]
fn a_workspace_on_a_fleet_member_with_no_login_opens_by_its_hostname(cx: &mut TestAppContext) {
    let member = ensemblr_core::fleet::FleetMember {
        key: ensemblr_core::fleet::MachineKey([2; 32]),
        environment: env(2),
        name: "BigMac".to_owned(),
        added_by: ensemblr_core::fleet::MachineKey([3; 32]),
        revision: 1,
        addresses: vec!["192.168.1.5".parse().expect("an address")],
        hostnames: vec!["bigmac.lan".to_owned()],
        port: 7733,
    };
    let app = cx.new(|_| {
        let mut remote = EnvironmentConn::saved(
            env(2),
            "BigMac".to_owned(),
            Reach::Fleet {
                member: Box::new(member),
                ssh: None,
            },
        );
        remote.connection = Connection::Ready;
        let mut state = AppState::offline().with_environments(None, vec![remote]);
        state.fold_into_saved(0, WorkspacesEvent::ProjectChanged(project(50, "p")));
        state.fold_into_saved(
            0,
            WorkspacesEvent::WorkspaceChanged(workspace(50, 50, "there")),
        );
        state
    });
    app.read_with(cx, |app, _| {
        let Remote::Ssh(ssh) = app.remote_of(workspace_id(50)) else {
            panic!("Open in is offered over ssh");
        };
        assert_eq!((ssh.host.as_str(), ssh.user), ("bigmac.lan", None));
    });
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime")
        .block_on(future)
}

#[test]
fn a_password_kept_in_the_keychain_answers_the_next_question_without_a_dialog() {
    let store = Store::memory();
    let key = key_for(&PromptKind::Password, env(2)).expect("a password has a key");
    assert_eq!(block_on(recalled(&store, &key)), None);
    block_on(remember(&store, &key, "Ensemblr SSH", "hunter2"));
    assert_eq!(block_on(recalled(&store, &key)).as_deref(), Some("hunter2"));
    // Another Environment's password is another key.
    let other = key_for(&PromptKind::Password, env(3)).expect("a key");
    assert_eq!(block_on(recalled(&store, &other)), None);
}
