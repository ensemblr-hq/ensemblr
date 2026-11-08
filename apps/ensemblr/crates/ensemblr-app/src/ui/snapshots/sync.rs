//! Phase 16's scenes (Builder C's, from step 0): at every size, light and
//! dark, both chromes, from fixtures alone. The Main window signed in with
//! the selected Workspace on another Machine (the header's pill and Move
//! here, the composer's banner, rows and cards saying where Workspaces
//! work), waiting for a busy holder with messages parked, with an Orphaned
//! ref's notice, on the Board; the footer's popover; the Account sheet at
//! each step; the Collaborators sheet; the Orphaned refs.

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use ensemblr_client::{
    AccountView, Busy, CollaboratorView, LeaseView, MachineApp, MachineView, OrphanedRef,
    RemoteWorkspace, SessionState, SyncOverview, SyncStatus, WorkspaceSyncView,
};
use ensemblr_core::{
    AccountId, BoardColumn, BranchName, EmailAddress, MachineId, ProjectName, SessionId,
    WorkspaceName,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::chat::fixtures::NOW;
use super::chat::timeline::{app as chat_app, open_kinds};
use super::fixtures::{SELECTED, crowded};
use super::{Chromes, Scene};
use crate::model::View;
use crate::model::sync::SyncModel;
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::sync::account::{Field, Step};
use crate::ui::main_window::MainWindow;

/// Every phase 16 scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("sync-elsewhere", elsewhere),
        scene("sync-waiting", waiting),
        scene("sync-orphaned", orphaned),
        scene("sync-board", board),
        scene("sync-account-sign-in", account_sign_in),
        scene("sync-account-code", account_code),
        scene("sync-account-recovery-key", account_recovery_key),
        scene("sync-account-signed-in", account_signed_in),
        scene("sync-collaborators", collaborators),
        scene("sync-orphaned-list", orphaned_list),
    ]
}

/// A Machine of the Account's, or a Collaborator's with `email`.
fn machine(n: u128, name: &str, app: MachineApp, email: Option<&str>) -> MachineView {
    MachineView {
        id: MachineId::from_uuid(uuid::Uuid::from_u128(n)),
        name: name.to_owned(),
        app,
        email: email.map(|email| EmailAddress::parse(email).unwrap()),
    }
}

/// The other Ensemblr Machine of the Account.
fn brahms() -> MachineView {
    machine(2, "brahms (Ensemblr)", MachineApp::Ensemblr, None)
}

/// A Collaborator's Machine.
fn grace() -> MachineView {
    machine(
        7,
        "lovelace (Ensemblr)",
        MachineApp::Ensemblr,
        Some("grace@example.com"),
    )
}

/// The Account, signed in on three Machines of both apps.
fn account() -> AccountView {
    let this = machine(1, "bach (Ensemblr)", MachineApp::Ensemblr, None);
    AccountView {
        server: "https://sync.example.com".to_owned(),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        fingerprint: "7F3A 91C2 0B5E D4A8 66E1".to_owned(),
        this_machine: this.id,
        machines: vec![
            this,
            brahms(),
            machine(3, "bach", MachineApp::Concierge, None),
        ],
    }
}

/// A Workspace's view with `lease`.
fn view(n: u128, lease: LeaseView) -> WorkspaceSyncView {
    WorkspaceSyncView {
        workspace: workspace_id(n),
        lease,
        orphaned: Vec::new(),
        collaborators: Vec::new(),
        remote: None,
    }
}

/// A Workspace only another Machine has.
fn remote(n: u128, name: &str, project: &str) -> WorkspaceSyncView {
    WorkspaceSyncView {
        remote: Some(RemoteWorkspace {
            project: project_id(40),
            project_name: ProjectName::new(project).unwrap(),
            name: WorkspaceName::new(name).unwrap(),
            branch: BranchName::new("ada/offline-inbox").unwrap(),
            column: BoardColumn::InProgress,
        }),
        ..view(n, LeaseView::Elsewhere { machine: brahms() })
    }
}

/// The overview with the selected Workspace's lease `selected`, other rows
/// elsewhere, waiting and moving, and two Workspaces only other Machines
/// have.
fn overview(selected: LeaseView) -> SyncOverview {
    SyncOverview {
        status: SyncStatus::Synced { at: NOW - 40_000 },
        account: Some(account()),
        workspaces: vec![
            view(SELECTED, selected),
            view(2, LeaseView::Elsewhere { machine: brahms() }),
            view(4, LeaseView::Elsewhere { machine: grace() }),
            view(
                6,
                LeaseView::Moving {
                    from: Some(brahms()),
                },
            ),
            view(9, LeaseView::Free),
            remote(101, "Offline sync for the inbox", "mobile-app"),
            remote(102, "Shared tokens", "design-system"),
        ],
    }
}

/// `state` signed in with `overview`.
fn signed_in(mut state: AppState, overview: SyncOverview) -> AppState {
    *state.sync_mut() = SyncModel {
        overview: Some(overview),
    };
    state
}

/// The Main window on the selected Workspace's chat, signed in with
/// `overview`; `then` runs on its app once it is built.
fn chat_window(
    overview: SyncOverview,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<AppState>, &mut Window, &mut App),
) -> AnyView {
    let app = cx.new(|_| signed_in(chat_app(SessionState::Idle), overview));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    open_kinds(&main, window, cx);
    then(&app, window, cx);
    main.into()
}

/// The selected Workspace works on brahms: the header's pill and Move
/// here, the composer's banner, rows saying where others work.
fn elsewhere(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        overview(LeaseView::Elsewhere { machine: brahms() }),
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}

/// This Machine waits for a busy brahms, two messages parked.
fn waiting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut overview = overview(LeaseView::Asking {
        holder: brahms(),
        busy: vec![
            Busy::Turn {
                session: SessionId::from_uuid(uuid::Uuid::from_u128(70)),
            },
            Busy::RunScript {
                name: "dev".to_owned(),
            },
        ],
        parked: 2,
    });
    overview.status = SyncStatus::Syncing;
    chat_window(overview, chrome, window, cx, |_, _, _| {})
}

/// Changes kept as an Orphaned ref after the lease moved, the server out
/// of reach.
fn orphaned(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut overview = overview(LeaseView::Here);
    overview.status = SyncStatus::Offline {
        since: NOW - 4 * 60_000,
    };
    overview.workspaces[0].orphaned = orphans();
    chat_window(overview, chrome, window, cx, |_, _, _| {})
}

/// Two Orphaned refs.
fn orphans() -> Vec<OrphanedRef> {
    let selected = workspace_id(SELECTED);
    vec![
        OrphanedRef {
            name: format!(
                "refs/ensemblr/orphaned/{selected}/{}/20261026T091500Z",
                brahms().id
            ),
            machine: brahms(),
            at: NOW - 3 * 3_600_000,
        },
        OrphanedRef {
            name: format!(
                "refs/ensemblr/orphaned/{selected}/{}/20261026T114200Z",
                brahms().id
            ),
            machine: brahms(),
            at: NOW - 20 * 60_000,
        },
    ]
}

/// The Board, with cards saying where their Workspaces work.
fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| signed_in(crowded(), overview(LeaseView::Here)));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app, cx| app.show(View::Board, cx));
    main.into()
}

/// The Main window signed out, with the Account sheet open at `step`.
fn account_at(
    step: Step,
    fields: [&'static str; 3],
    failure: Option<&'static str>,
    signed: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let failure = failure.map(|why| (why, None));
    account_at_fault(step, fields, failure, signed, chrome, window, cx)
}

/// [`account_at`], its failure about the field it names, if any.
fn account_at_fault(
    step: Step,
    fields: [&'static str; 3],
    failure: Option<(&'static str, Option<Field>)>,
    signed: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let overview = if signed {
        overview(LeaseView::Here)
    } else {
        SyncOverview {
            status: SyncStatus::SignedOut,
            account: None,
            workspaces: Vec::new(),
        }
    };
    chat_window(overview, chrome, window, cx, move |app, window, cx| {
        // The dialog opens once the window's root exists.
        let app = app.clone();
        window.defer(cx, move |window, cx| {
            let sheet = crate::ui::sync::show_account(&app, window, cx);
            sheet.update(cx, |sheet, cx| {
                sheet.showing(step, fields, failure.map(|(why, _)| why), window, cx);
                sheet.fault = failure.and_then(|(_, fault)| fault);
            });
        });
    })
}

/// Signing in: the server and the address.
fn account_sign_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    account_at(
        Step::Start,
        ["https://sync.example.com", "ada@example.com", ""],
        None,
        false,
        chrome,
        window,
        cx,
    )
}

/// The code step of an Account that exists, its Recovery key asked for,
/// after a code the server refused.
fn account_code(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    account_at_fault(
        Step::Code { needs_key: true },
        ["https://sync.example.com", "ada@example.com", "482913"],
        Some((
            "That code wasn't accepted. A code works once and expires; get a new one to try again.",
            Some(Field::Code),
        )),
        false,
        chrome,
        window,
        cx,
    )
}

/// A new Account's Recovery key, shown once.
fn account_recovery_key(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    account_at(
        Step::Key {
            recovery_key: "K7QD-2MXP-9RTA-4WVE-HB3N-6LFC-ZJ8S-YU5G".to_owned(),
        },
        ["https://sync.example.com", "ada@example.com", "482913"],
        None,
        true,
        chrome,
        window,
        cx,
    )
}

/// Signed in: the Account and its Machines of both apps.
fn account_signed_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    account_at(Step::Start, ["", "", ""], None, true, chrome, window, cx)
}

/// The Collaborators sheet: one invited, one whose key changed, one
/// removed.
fn collaborators(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut overview = overview(LeaseView::Here);
    let collaborator =
        |n: u128, email: &str, fingerprint: &str, removed, key_changed| CollaboratorView {
            account: AccountId::from_uuid(uuid::Uuid::from_u128(n)),
            email: EmailAddress::parse(email).unwrap(),
            fingerprint: fingerprint.to_owned(),
            removed,
            key_changed,
        };
    overview.workspaces[0].collaborators = vec![
        collaborator(
            81,
            "grace@example.com",
            "2C9E 41B7 0D3F A68E 15C2",
            false,
            false,
        ),
        collaborator(
            82,
            "alan@example.com",
            "B4D1 7E20 9A6C 3F58 E0B9",
            false,
            true,
        ),
        collaborator(
            83,
            "edsger@example.com",
            "51AF C803 6E2D 94B7 1C0A",
            true,
            false,
        ),
    ];
    chat_window(overview, chrome, window, cx, |app, window, cx| {
        let app = app.clone();
        window.defer(cx, move |window, cx| {
            crate::ui::sync::show_collaborators(&app, workspace_id(SELECTED), window, cx);
        });
    })
}

/// The Orphaned refs dialog.
fn orphaned_list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut overview = overview(LeaseView::Here);
    overview.workspaces[0].orphaned = orphans();
    chat_window(overview, chrome, window, cx, |app, window, cx| {
        let app = app.clone();
        window.defer(cx, move |window, cx| {
            crate::ui::sync::show_orphaned(&app, workspace_id(SELECTED), window, cx);
        });
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_client::LeaseView;

    use super::{brahms, overview};
    use crate::model::sync::{SyncModel, line};

    #[test]
    fn the_fixtures_name_where_each_workspace_works() {
        let model = SyncModel {
            overview: Some(overview(LeaseView::Elsewhere { machine: brahms() })),
        };
        assert_eq!(model.remote().len(), 2);
        let selected = crate::model::workspaces::testing::workspace_id(super::SELECTED);
        assert_eq!(
            model.lease(selected).and_then(line).as_deref(),
            Some("Working on brahms")
        );
    }
}
