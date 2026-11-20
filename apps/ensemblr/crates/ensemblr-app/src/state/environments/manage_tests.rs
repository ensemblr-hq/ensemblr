//! What the app does with its list of Environments (phase 19, B5, B8): add,
//! replace, remove, reconnect, where a Workspace is for Open in, and what the
//! keyring answers to `ssh`.

use ensemblr_client::{SshTarget, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_secrets::Store;
use gpui::{AppContext as _, TestAppContext};

use super::askpass::{PromptKind, key_for, recalled, remember};
use super::{EnvironmentConn, Slot};
use crate::model::Connection;
use crate::model::environment::{Reach, SavedEnvironment};
use crate::model::open_remote::Remote;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::AppState;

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
