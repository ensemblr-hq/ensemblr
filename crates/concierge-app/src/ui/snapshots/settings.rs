//! Settings in the Main window, open over a Task, on each of its sections
//! (General with whatever opens this machine at login),
//! the question Defaults asks before every new Task starts at Full access,
//! Defaults with a default model Claude Code no longer offers, and Network
//! with hosts a Task refused, with a file it can't change, and with one it
//! can't read; Storage with live and deleted Tasks, after a cleanup, asking
//! before one, on a fresh install, and when the daemon can't measure;
//! Connectors with one expanded, with one a Task's notice pointed out, and
//! from a daemon that doesn't know them yet; Account signed out after
//! another Machine signed this one out, with a server that refused the
//! address, with a code on its way, signed in to two Machines, and when the server
//! couldn't be told this Machine signs out; Accounts with two Accounts and
//! the Default Account, at full width and at the Main window's least width,
//! and asking before this Machine, the last of an Account's, signs out of it.

use std::fs;
use std::path::{Path, PathBuf};

use concierge_client::{
    AccountEntry, AccountMachine, AccountsStatus, AuthMethod, ClaudeAccount, ClaudeCheck,
    ClaudeStatus, ClientError, Diagnostics, Failure, FailureKind, GrantAvailability, GrantStatus,
    LogSink, ModelOption, NetworkSettings, NewTaskDefaults, PendingSignIn, ServerException,
    StorageKind, StorageUsage, Support, SyncStatus, TaskInfo, TaskListEvent, TaskStatus,
};
use concierge_core::{
    AccessLevel, AccountChoice, AccountId, ApprovalMode, Grant, MachineId, ThinkingLevel,
};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{connectors, headless_app, storage, task_id};
use crate::model::account::Action;
use crate::model::defaults::{DefaultsChange, confirmation};
use crate::model::network::HostList;
use crate::model::selection::SettingsSection;
use crate::model::status::{Hotkey, Tray, Trigger};
use crate::state::account::AccountModel;
use crate::state::app::{AppState, ListFeed};
use crate::state::connectors::ConnectorsModel;
use crate::state::shortcuts;
use crate::state::storage::StorageModel;
use crate::ui::main_window::{MainWindow, key_binding};
use crate::ui::parts::now_ms;
use crate::ui::placement::open_sign_out;
use crate::ui::settings::{SettingsView, ask_cleanup, confirm_change};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    General,
    Hotkeys,
    Defaults,
    /// Defaults, asking before every new Task starts at Full access.
    Confirming,
    /// Defaults whose model Claude Code no longer offers.
    ModelGone,
    /// Account while signed out, after another Machine signed this one out.
    Account,
    /// Account when the server refused the address.
    AccountRefused,
    /// Account signed in, after the server couldn't be told this Machine
    /// signs out.
    AccountSignOutFailed,
    /// Account while the code is being checked.
    AccountSigningIn,
    /// Account before the daemon has said anything.
    AccountWaiting,
    /// Account with a code on its way that will make a new Account.
    AccountCodeSent,
    /// Account signed in, with two Machines and a server that didn't answer.
    AccountSignedIn,
    /// Two Accounts, one syncing and one whose last Machine this is, and the
    /// Default Account.
    AccountsSeveral,
    /// The same at the Main window's least width.
    AccountsNarrow,
    /// The same, asking before this Machine signs out of the Account it is
    /// the last Machine of.
    AccountSigningOut,
    /// Connectors, with a program's tools showing.
    Connectors,
    /// Connectors from a Task's notice about one that didn't start.
    ConnectorsPointed,
    /// Connectors from a daemon that doesn't know them yet.
    ConnectorsUnsupported,
    /// Network, with hosts a Task refused and a wildcard being typed.
    Network,
    /// Network with a file home-manager links into the Nix store.
    NetworkReadOnly,
    /// Network with a file that isn't valid JSON.
    NetworkInvalid,
    /// Storage with live and deleted Tasks, one of them expanded.
    Storage,
    /// Storage after "Clean up deleted Tasks", which left one file.
    StorageCleaned,
    /// Storage asking before it cleans up deleted Tasks.
    StorageCleanup,
    /// Storage on a fresh install, with nothing but the database.
    StorageEmpty,
    /// Storage when the daemon couldn't measure.
    StorageFailed,
    Diagnostics,
    About,
}

impl Scene {
    const fn section(self) -> SettingsSection {
        match self {
            Self::General => SettingsSection::General,
            Self::Hotkeys => SettingsSection::Hotkeys,
            Self::Defaults | Self::Confirming | Self::ModelGone => SettingsSection::Defaults,
            Self::Account
            | Self::AccountRefused
            | Self::AccountCodeSent
            | Self::AccountSignedIn
            | Self::AccountsSeveral
            | Self::AccountsNarrow
            | Self::AccountSigningOut
            | Self::AccountSignOutFailed
            | Self::AccountSigningIn
            | Self::AccountWaiting => SettingsSection::Account,
            Self::Connectors | Self::ConnectorsPointed | Self::ConnectorsUnsupported => {
                SettingsSection::Connectors
            }
            Self::Network | Self::NetworkReadOnly | Self::NetworkInvalid => {
                SettingsSection::Network
            }
            Self::Storage
            | Self::StorageCleaned
            | Self::StorageCleanup
            | Self::StorageEmpty
            | Self::StorageFailed => SettingsSection::Storage,
            Self::Diagnostics => SettingsSection::Diagnostics,
            Self::About => SettingsSection::About,
        }
    }

    /// How wide the window is: the Main window's least width for the narrow
    /// scene, else a usual one.
    const fn width(self) -> f32 {
        match self {
            Self::AccountsNarrow => 760.,
            _ => 1280.,
        }
    }

    /// How tall the window is: tall enough for the pane, so nothing is cut
    /// off by the scroll area.
    const fn height(self) -> f32 {
        match self {
            Self::Hotkeys => 1180.,
            Self::Diagnostics => 1720.,
            Self::Defaults | Self::Confirming | Self::ModelGone => 1680.,
            Self::Account | Self::AccountRefused => 560.,
            Self::AccountCodeSent | Self::AccountSigningIn => 520.,
            Self::AccountWaiting | Self::General => 400.,
            Self::AccountSignedIn => 640.,
            Self::AccountSignOutFailed => 700.,
            Self::AccountsSeveral | Self::AccountSigningOut => 900.,
            Self::AccountsNarrow => 1000.,
            Self::Network => 1560.,
            Self::NetworkReadOnly => 1240.,
            Self::NetworkInvalid | Self::StorageEmpty => 760.,
            Self::Storage => 1340.,
            Self::StorageCleaned => 1440.,
            Self::StorageCleanup | Self::Connectors | Self::ConnectorsPointed => 1100.,
            Self::StorageFailed | Self::ConnectorsUnsupported => 480.,
            Self::About => 860.,
        }
    }
}

const HOUR: u64 = 60 * 60 * 1000;

fn defaults() -> NewTaskDefaults {
    NewTaskDefaults {
        access: AccessLevel::FolderAccess,
        approval_mode: ApprovalMode::Ask,
        grants: vec![Grant::BrowserControl],
        follow_last_choice: true,
        model: Some("opus".to_owned()),
        thinking_level: Some(ThinkingLevel::High),
        harness: None,
        account: None,
    }
}

/// What the latest `claude` offered, as Claude Code 2.1.292 lists it for a
/// Max subscription after the older versions are left out.
fn models() -> Vec<ModelOption> {
    [
        (
            "default",
            "Default (recommended)",
            "Use the default model (currently Opus 5.5)",
        ),
        ("opus", "Opus 5.5", "For complex work and everyday tasks"),
        ("fable", "Fable 5.1", "For your toughest challenges"),
        ("haiku", "Haiku 4.5", "Fastest for quick answers"),
    ]
    .into_iter()
    .map(|(value, display_name, description)| ModelOption {
        value: value.to_owned(),
        display_name: display_name.to_owned(),
        description: description.to_owned(),
        thinking_levels: Some(ThinkingLevel::ALL.to_vec()),
        is_default: false,
        default_level: None,
    })
    .collect()
}

/// What the daemon says about the network for `scene`.
fn network(scene: Scene) -> NetworkSettings {
    let texts = |hosts: &[&str]| hosts.iter().map(|&host| host.to_owned()).collect();
    let file = PathBuf::from("/home/me/.config/concierge/sandbox.json");
    let readable = NetworkSettings {
        file: Some(file.clone()),
        link: None,
        read_only: None,
        problem: None,
        claude_hosts: texts(&[
            "anthropic.com",
            "*.anthropic.com",
            "claude.ai",
            "*.claude.ai",
            "claude.com",
            "*.claude.com",
        ]),
        folder_access_hosts: texts(&[
            "github.com",
            "*.github.com",
            "*.githubusercontent.com",
            "registry.npmjs.org",
            "registry.yarnpkg.com",
            "pypi.org",
            "files.pythonhosted.org",
            "crates.io",
            "*.crates.io",
            "proxy.golang.org",
            "sum.golang.org",
            "rubygems.org",
            "repo.maven.apache.org",
            "jsr.io",
        ]),
        allow: texts(&["mcp.linear.app", "api.todoist.com"]),
        servers: vec![
            ServerException {
                name: "notion".to_owned(),
                read: Vec::new(),
                write: Vec::new(),
                hosts: texts(&["mcp.notion.com"]),
            },
            ServerException {
                name: "obsidian".to_owned(),
                read: vec![PathBuf::from("/home/me/Notes")],
                write: vec![PathBuf::from("/home/me/Notes/Inbox")],
                hosts: Vec::new(),
            },
        ],
    };
    match scene {
        Scene::NetworkReadOnly => NetworkSettings {
            link: Some(PathBuf::from(
                "/nix/store/0f9zq4xv1l7c2y8m3k5r6s7t8u9w0a1b-home-manager-files/.config/concierge/sandbox.json",
            )),
            read_only: Some(
                "home-manager links this file into the Nix store, so Concierge can't change it. \
                 Change the list in your home-manager configuration instead."
                    .to_owned(),
            ),
            ..readable
        },
        Scene::NetworkInvalid => NetworkSettings {
            problem: Some(format!(
                "{} isn't valid JSON: expected `,` or `}}` at line 7 column 5.",
                file.display()
            )),
            allow: Vec::new(),
            servers: Vec::new(),
            ..readable
        },
        _ => readable,
    }
}

fn grants() -> Vec<GrantStatus> {
    vec![
        GrantStatus {
            grant: Grant::BrowserControl,
            availability: GrantAvailability::Available,
        },
        GrantStatus {
            grant: Grant::ComputerUse,
            availability: GrantAvailability::Available,
        },
    ]
}

fn diagnostics() -> Diagnostics {
    let data = PathBuf::from("/home/me/.local/share/concierge");
    Diagnostics {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        pid: 4242,
        started: now_ms() - 26 * HOUR - 17 * 60 * 1000,
        socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
        log: LogSink::Journal {
            identifier: "concierge-daemon".to_owned(),
        },
        claude: ClaudeCheck {
            status: ClaudeStatus::Ready,
            program: Some(PathBuf::from("/home/me/.local/bin/claude")),
            version: Some("2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: Some(ClaudeAccount {
                method: AuthMethod::ClaudeAi,
                email: None,
                organization: None,
                subscription: Some("max".to_owned()),
            }),
            sign_in: None,
            restarting: false,
        },
        path: Some(
            "/home/me/.local/bin:/home/me/.nix-profile/bin:/run/current-system/sw/bin:/usr/bin"
                .to_owned(),
        ),
        sandbox: Support::Available {
            detail: Some("bwrap 0.11.0".to_owned()),
        },
        grants: vec![
            GrantStatus {
                grant: Grant::BrowserControl,
                availability: GrantAvailability::Available,
            },
            GrantStatus {
                grant: Grant::ComputerUse,
                availability: GrantAvailability::Unavailable {
                    reason: "This desktop has no RemoteDesktop portal.".to_owned(),
                },
            },
        ],
        storage: vec![
            StorageUsage {
                kind: StorageKind::Database,
                path: data.join("concierge.db"),
                bytes: Some(18_350_080),
            },
            StorageUsage {
                kind: StorageKind::Projects,
                path: data.join("projects"),
                bytes: Some(734_003_200),
            },
            StorageUsage {
                kind: StorageKind::Scratch,
                path: data.join("scratch"),
                bytes: None,
            },
        ],
    }
}

fn machine_id(n: u8) -> MachineId {
    format!("0190f0e2-6c1e-7b1a-9f00-00000000000{n}")
        .parse()
        .unwrap()
}

/// What the daemon would have said about the Account for `scene`.
fn account_id() -> AccountId {
    "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap()
}

fn account(scene: Scene) -> AccountsStatus {
    let server = "https://sync.example.com".to_owned();
    let email = "ada@example.com".to_owned();
    let now = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    let hour = i64::try_from(HOUR).unwrap_or(i64::MAX);
    match scene {
        Scene::AccountCodeSent | Scene::AccountSigningIn => AccountsStatus {
            signing_in: Some(PendingSignIn {
                server,
                email,
                new_account: true,
                expires_at: now + 10 * 60 * 1000,
            }),
            ..AccountsStatus::default()
        },
        Scene::AccountSignedIn | Scene::AccountSignOutFailed => AccountsStatus {
            accounts: vec![AccountEntry {
                account: account_id(),
                server,
                email,
                machines: vec![
                    AccountMachine {
                        id: machine_id(1),
                        name: "ada-laptop".to_owned(),
                        this: true,
                        signed_in: now - 48 * hour,
                        last_seen: now,
                    },
                    AccountMachine {
                        id: machine_id(2),
                        name: "ada-desktop".to_owned(),
                        this: false,
                        signed_in: now - 72 * hour,
                        last_seen: now - 3 * hour,
                    },
                ],
                problem: Some(
                    "sync.example.com didn't answer. The Machines below are from the last time it \
                 did."
                        .to_owned(),
                ),
                sync: None,
            }],
            ..AccountsStatus::default()
        },
        Scene::AccountsSeveral | Scene::AccountsNarrow | Scene::AccountSigningOut => {
            AccountsStatus {
                accounts: several_accounts(now, hour),
                ..AccountsStatus::default()
            }
        }
        _ => AccountsStatus {
            notice: matches!(scene, Scene::Account)
                .then(|| "ada-desktop signed this Machine out of its Account.".to_owned()),
            ..AccountsStatus::default()
        },
    }
}

/// A personal Account that syncs, with two Machines, and a work Account
/// whose only Machine is this one.
fn several_accounts(now: i64, hour: i64) -> Vec<AccountEntry> {
    let laptop = |signed_in: i64| AccountMachine {
        id: machine_id(1),
        name: "ada-laptop".to_owned(),
        this: true,
        signed_in,
        last_seen: now,
    };
    vec![
        AccountEntry {
            account: account_id(),
            server: "https://sync.home.example".to_owned(),
            email: "ada@home.example".to_owned(),
            machines: vec![
                laptop(now - 48 * hour),
                AccountMachine {
                    id: machine_id(2),
                    name: "ada-desktop".to_owned(),
                    this: false,
                    signed_in: now - 72 * hour,
                    last_seen: now - 3 * hour,
                },
            ],
            problem: None,
            sync: Some(SyncStatus {
                last_synced: Some(now - 2 * 60 * 1000),
                problem: None,
                unsent: 3,
            }),
        },
        AccountEntry {
            account: work_account_id(),
            server: "https://sync.lovelace-labs.example".to_owned(),
            email: "ada.lovelace@lovelace-labs.example".to_owned(),
            machines: vec![laptop(now - hour)],
            problem: None,
            sync: Some(SyncStatus {
                last_synced: Some(now - 30 * 1000),
                problem: None,
                unsent: 0,
            }),
        },
    ]
}

fn work_account_id() -> AccountId {
    "0190f0e2-6c1e-7b1a-9f00-0000000000a2".parse().unwrap()
}

/// Opens the dialog `scene` asks a question in, if it does.
fn open_dialogs(
    scene: Scene,
    cx: &mut gpui::HeadlessAppContext,
    app: &Entity<AppState>,
    settings: &Entity<SettingsView>,
    window: gpui::AnyWindowHandle,
) {
    if matches!(scene, Scene::AccountSigningOut) {
        open_signing_out(cx, app, settings, window);
    }
    if matches!(scene, Scene::StorageCleanup) {
        let model = cx.update(|cx| settings.read(cx).storage_model().cloned().unwrap());
        cx.update_window(window, |_, window, cx| {
            ask_cleanup(model, window, cx);
        })
        .unwrap();
    }
    if matches!(scene, Scene::Confirming) {
        let model = cx.update(|cx| settings.read(cx).defaults_model().cloned().unwrap());
        let change = DefaultsChange::Access(AccessLevel::FullAccess);
        cx.update_window(window, |_, window, cx| {
            let asked = confirmation(&defaults(), &change).unwrap();
            confirm_change(asked, model, change, window, cx);
        })
        .unwrap();
    }
}

/// Puts two Tasks and a Project in the work Account and asks before this
/// Machine, its last, signs out of it.
fn open_signing_out(
    cx: &mut gpui::HeadlessAppContext,
    app: &Entity<AppState>,
    settings: &Entity<SettingsView>,
    window: gpui::AnyWindowHandle,
) {
    let model = cx.update(|cx| settings.read(cx).account_model().cloned().unwrap());
    let entry = several_accounts(
        i64::try_from(now_ms()).unwrap_or(i64::MAX),
        i64::try_from(HOUR).unwrap_or(i64::MAX),
    )
    .remove(1);
    let work = AccountChoice::Account(work_account_id());
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            for (n, title) in [(7, "Quarterly report"), (8, "Hiring plan")] {
                let task = TaskInfo {
                    account: work,
                    ..super::task(n, title, TaskStatus::Idle, now_ms())
                };
                app.receive(ListFeed::Event(TaskListEvent::Changed(task)), cx);
            }
            let mut projects = super::projects();
            if let Some(project) = projects.first_mut() {
                project.account = work;
            }
            app.projects_loaded(projects, cx);
        });
    });
    let opened = app.clone();
    cx.update_window(window, |_, window, cx| {
        open_sign_out(opened, model, &entry, window, cx);
    })
    .unwrap();
}

/// Gives the Account model what the daemon would have said for `scene`.
fn show_account(scene: Scene, model: &Entity<AccountModel>, cx: &mut gpui::App) {
    if matches!(scene, Scene::AccountWaiting) {
        return;
    }
    model.update(cx, |model, cx| {
        model.loaded(account(scene), cx);
        if matches!(scene, Scene::AccountSigningIn) {
            model.set_code("428913".to_owned(), cx);
            model.sending(Action::SignIn, cx);
        }
        if matches!(scene, Scene::AccountSignOutFailed) {
            model.failed(
                Action::SignOutThisMachine(account_id()),
                "sync.example.com didn't answer, so it wasn't told this Machine signs out.",
                Some(FailureKind::SyncServer),
                cx,
            );
        }
        if matches!(scene, Scene::AccountRefused) {
            model.set_server("https://sync.example.com".to_owned(), cx);
            model.set_email("ada@example.org".to_owned(), cx);
            model.failed(
                Action::SendCode,
                "sync.example.com doesn't accept sign-ups from example.org.",
                None,
                cx,
            );
        }
    });
}

/// Gives the Storage model what the daemon would have said for `scene`.
fn show_storage(scene: Scene, model: &Entity<StorageModel>, cx: &mut gpui::App) {
    let now = now_ms();
    model.update(cx, |model, cx| match scene {
        Scene::StorageEmpty => model.loaded(storage::empty_report(), cx),
        Scene::StorageFailed => model.failed("The daemon stopped answering.", cx),
        Scene::StorageCleaned => {
            model.show_outcome(storage::cleanup_outcome(now), cx);
            model.toggle(task_id(3), cx);
        }
        _ => {
            model.loaded(storage::report(now), cx);
            model.toggle(task_id(2), cx);
        }
    });
}

/// Gives the Connectors model what the daemon would have said for `scene`.
fn show_connectors(scene: Scene, model: &Entity<ConnectorsModel>, cx: &mut gpui::App) {
    model.update(cx, |model, cx| {
        if matches!(scene, Scene::ConnectorsUnsupported) {
            let refused = ClientError::Daemon(Failure {
                kind: FailureKind::Unsupported,
                message: "this daemon doesn't know the request \"connectors\"".to_owned(),
            });
            model.load_refused(&refused, cx);
            return;
        }
        model.loaded_report(connectors::report(), cx);
        if matches!(scene, Scene::Connectors) {
            model.toggle("filesystem", cx);
        }
    });
}

/// Opens Settings on `scene`'s section, the way the user got there.
fn open_section(scene: Scene, app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    match scene {
        Scene::Network => {
            let refused = ["mcp.linear.app", "sentry.io"].map(str::to_owned).to_vec();
            app.open_network_settings(refused, cx);
        }
        Scene::ConnectorsPointed => {
            app.open_connectors_settings(vec!["plugin:hm:n8n-mcp".to_owned()], cx);
        }
        _ => app.show_settings_section(scene.section(), cx),
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        shortcuts::start(None, key_binding, cx);
        app.update(cx, |app, cx| {
            app.grants_checked(grants(), cx);
            app.set_hotkey(
                Hotkey::Bound {
                    triggers: vec![Trigger {
                        id: "quick-panel".to_owned(),
                        keys: "Ctrl+Alt+Space".to_owned(),
                    }],
                    configurable: true,
                },
                cx,
            );
            // Without a tray icon, Quit shows at the foot of About.
            if !matches!(scene, Scene::About) {
                app.set_tray(Tray::Shown, cx);
            }
            app.select(Some(task_id(1)), cx);
            open_section(scene, app, cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(scene.width()), px(scene.height())), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    // The first frame builds the pane; then it gets what the daemon would
    // have said.
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window.into()).unwrap();
    let settings: Entity<SettingsView> =
        cx.update(|cx| main.read(cx).settings_view().cloned().unwrap());
    cx.update(|cx| {
        let (defaults_model, network_model, diagnostics_model) = {
            let view = settings.read(cx);
            (
                view.defaults_model().cloned(),
                view.network_model().cloned(),
                view.diagnostics_model().cloned(),
            )
        };
        if let Some(model) = settings.read(cx).account_model().cloned() {
            show_account(scene, &model, cx);
        }
        if let Some(model) = settings.read(cx).storage_model().cloned() {
            show_storage(scene, &model, cx);
        }
        if let Some(model) = settings.read(cx).connectors_model().cloned() {
            show_connectors(scene, &model, cx);
        }
        if let Some(model) = network_model {
            model.update(cx, |model, cx| {
                model.loaded(network(scene), cx);
                if matches!(scene, Scene::Network) {
                    model.set_draft(HostList::Allow, "*.cloudfront.net".to_owned(), cx);
                }
            });
        }
        if let Some(model) = defaults_model {
            let shown = match scene {
                Scene::ModelGone => NewTaskDefaults {
                    model: Some("sonnet".to_owned()),
                    ..defaults()
                },
                _ => defaults(),
            };
            model.update(cx, |model, cx| model.loaded(shown, models(), cx));
        }
        if let Some(model) = diagnostics_model {
            model.update(cx, |model, cx| model.loaded(diagnostics(), cx));
        }
    });
    open_dialogs(scene, &mut cx, &app, &settings, window.into());
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_settings() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::General, "settings-screen-general"),
        (Scene::Hotkeys, "settings-screen-hotkeys"),
        (Scene::Defaults, "settings-screen-defaults"),
        (Scene::Confirming, "settings-screen-defaults-confirm"),
        (Scene::ModelGone, "settings-screen-defaults-model-gone"),
        (Scene::Account, "settings-screen-account"),
        (Scene::AccountRefused, "settings-screen-account-refused"),
        (Scene::AccountCodeSent, "settings-screen-account-code-sent"),
        (Scene::AccountSignedIn, "settings-screen-account-signed-in"),
        (Scene::AccountsSeveral, "settings-screen-accounts-several"),
        (Scene::AccountsNarrow, "settings-screen-accounts-narrow"),
        (
            Scene::AccountSigningOut,
            "settings-screen-accounts-signing-out",
        ),
        (
            Scene::AccountSigningIn,
            "settings-screen-account-signing-in",
        ),
        (Scene::AccountWaiting, "settings-screen-account-waiting"),
        (
            Scene::AccountSignOutFailed,
            "settings-screen-account-sign-out-failed",
        ),
        (Scene::Connectors, "settings-screen-connectors"),
        (
            Scene::ConnectorsPointed,
            "settings-screen-connectors-pointed",
        ),
        (
            Scene::ConnectorsUnsupported,
            "settings-screen-connectors-unsupported",
        ),
        (Scene::Network, "settings-screen-network"),
        (Scene::NetworkReadOnly, "settings-screen-network-read-only"),
        (Scene::NetworkInvalid, "settings-screen-network-invalid"),
        (Scene::Storage, "settings-screen-storage"),
        (Scene::StorageCleaned, "settings-screen-storage-cleaned"),
        (Scene::StorageCleanup, "settings-screen-storage-cleanup"),
        (Scene::StorageEmpty, "settings-screen-storage-empty"),
        (Scene::StorageFailed, "settings-screen-storage-failed"),
        (Scene::Diagnostics, "settings-screen-diagnostics"),
        (Scene::About, "settings-screen-about"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
