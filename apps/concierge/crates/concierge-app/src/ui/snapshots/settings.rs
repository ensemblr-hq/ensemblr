//! Settings in the Main window, open over a Task, on each of its sections
//! (General with whatever opens this machine at login),
//! the question Defaults asks before every new Task starts at Full access,
//! Defaults with a default model Claude Code no longer offers, and Network
//! with hosts a Task refused, with a file it can't change, and with one it
//! can't read; Storage with live and deleted Tasks, with two of them picked,
//! asking before it deletes them, after a cleanup, asking before one, on a
//! fresh install, and when the daemon can't measure;
//! Connectors with one expanded, with one a Task's notice pointed out, and
//! from a daemon that doesn't know them yet; Account signed out after
//! another Machine signed this one out, with a server that refused the
//! address, with a code on its way, signed in to two Machines, and when the server
//! couldn't be told this Machine signs out; Accounts with two Accounts, each
//! with its key's fingerprint, and the Default Account, at full width and at
//! the Main window's least width, and asking before this Machine, the last
//! of an Account's, signs out of it; the code step of an Account that exists
//! with its Recovery key typed; a new Account's Recovery key shown once, at
//! full width and at the least width, and a new Recovery key that replaced
//! the old one with its box ticked; and an Account this Machine has no key
//! for after a wrong Recovery key at sign-in, with the refusal of another,
//! at full width and at the least width; an Account another Machine signed
//! this one out of, at full width and at the least width; and two Accounts
//! at 1440 wide and at the Main window's least size, 760 by 520.

mod account;

use super::open_main_window;
use ensemblr_base::SpeechModelId;
use std::path::{Path, PathBuf};

use concierge_client::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, ClientError, Diagnostics, Failure,
    FailureKind, Fixes, GrantAvailability, GrantStatus, HarnessCheck, HarnessStatus, InstallWay,
    LogSink, MediaSettings, ModelOption, NetworkSettings, NewTaskDefaults, ServerException,
    SetupCheck, SignInCode, SignInMethod, SignInProgress, StorageKind, StorageUsage, Support,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
use gpui::{Entity, px, size};
use gpui_component::ThemeMode;

use super::{connectors, headless_app, storage, task_id};
use crate::model::defaults::{DefaultsChange, confirmation};
use crate::model::network::HostList;
use crate::model::selection::SettingsSection;
use crate::model::status::{Hotkey, Tray, Trigger};
use crate::state::app::AppState;
use crate::state::connectors::ConnectorsModel;
use crate::state::now_ms;
use crate::state::shortcuts;
use crate::state::storage::StorageModel;
use crate::state::value::Setting as _;
use crate::ui::main_window::key_binding;
use crate::ui::settings::{SettingsView, ask_cleanup, ask_delete_selected, confirm_change};
use account::{open_signing_out, show_account};

/// What the window shows.
#[derive(Clone, Copy)]
pub(super) enum Scene {
    /// General, where Settings' switch decides.
    General,
    /// General, where a Nix configuration decides (ADR 0143).
    GeneralNix,
    /// General with the speech model row, set up on every platform so it
    /// renders on macOS too.
    GeneralDictation,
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
    /// The code step of an Account that exists, with its Recovery key
    /// typed.
    AccountSignInWithKey,
    /// A new Account's Recovery key, shown once.
    AccountRecoveryKey,
    /// The same at the Main window's least width.
    AccountRecoveryKeyNarrow,
    /// A new Recovery key that replaced the old one, its box ticked.
    AccountNewRecoveryKey,
    /// Two Accounts, the work one without its key after a wrong Recovery
    /// key at sign-in, and another refused on its card.
    AccountLocked,
    /// The same at the Main window's least width.
    AccountLockedNarrow,
    /// Two Accounts, another Machine having signed this one out of the
    /// work one, whose removal was refused for changes it would lose.
    AccountSignedOutElsewhere,
    /// The same at the Main window's least width.
    AccountSignedOutElsewhereNarrow,
    /// Two Accounts with their fingerprints at 1440 wide.
    AccountsWide,
    /// The same at the Main window's least size, 760 by 520: the pane
    /// scrolls.
    AccountsShort,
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
    /// Storage with a live and a deleted Task picked to delete together.
    StorageSelected,
    /// Storage asking before it deletes the picked Tasks.
    StorageDeleteTasks,
    /// Storage after "Clean up deleted Tasks", which left one file.
    StorageCleaned,
    /// Storage asking before it cleans up deleted Tasks.
    StorageCleanup,
    /// Storage on a fresh install, with nothing but the database.
    StorageEmpty,
    /// Storage when the daemon couldn't measure.
    StorageFailed,
    Diagnostics,
    /// Diagnostics with Claude Code to install and Codex to sign in to.
    DiagnosticsFixes,
    /// Diagnostics with a Muse Code too old to run, which offers its update.
    DiagnosticsMuseTooOld,
    /// Diagnostics with a signed-out Codex from Homebrew too old to run, which
    /// offers its update.
    DiagnosticsCodexTooOld,
    /// Every Harness is installed, so the Harness row and Muse Code's
    /// Contributor mode show.
    DefaultsEveryHarness,
    About,
}

impl Scene {
    /// Returns the Settings section this scene shows.
    const fn section(self) -> SettingsSection {
        match self {
            Self::General | Self::GeneralNix | Self::GeneralDictation => SettingsSection::General,
            Self::Hotkeys => SettingsSection::Hotkeys,
            Self::Defaults | Self::DefaultsEveryHarness | Self::Confirming | Self::ModelGone => {
                SettingsSection::Defaults
            }
            Self::Account
            | Self::AccountRefused
            | Self::AccountCodeSent
            | Self::AccountSignedIn
            | Self::AccountsSeveral
            | Self::AccountsNarrow
            | Self::AccountSigningOut
            | Self::AccountSignOutFailed
            | Self::AccountSigningIn
            | Self::AccountWaiting
            | Self::AccountSignInWithKey
            | Self::AccountRecoveryKey
            | Self::AccountRecoveryKeyNarrow
            | Self::AccountNewRecoveryKey
            | Self::AccountLocked
            | Self::AccountLockedNarrow
            | Self::AccountSignedOutElsewhere
            | Self::AccountSignedOutElsewhereNarrow
            | Self::AccountsWide
            | Self::AccountsShort => SettingsSection::Account,
            Self::Connectors | Self::ConnectorsPointed | Self::ConnectorsUnsupported => {
                SettingsSection::Connectors
            }
            Self::Network | Self::NetworkReadOnly | Self::NetworkInvalid => {
                SettingsSection::Network
            }
            Self::Storage
            | Self::StorageSelected
            | Self::StorageDeleteTasks
            | Self::StorageCleaned
            | Self::StorageCleanup
            | Self::StorageEmpty
            | Self::StorageFailed => SettingsSection::Storage,
            Self::Diagnostics
            | Self::DiagnosticsFixes
            | Self::DiagnosticsMuseTooOld
            | Self::DiagnosticsCodexTooOld => SettingsSection::Diagnostics,
            Self::About => SettingsSection::About,
        }
    }

    /// How wide the window is: the Main window's least width for the narrow
    /// scene, else a usual one.
    const fn width(self) -> f32 {
        match self {
            Self::AccountsNarrow
            | Self::AccountsShort
            | Self::AccountRecoveryKeyNarrow
            | Self::AccountLockedNarrow
            | Self::AccountSignedOutElsewhereNarrow => crate::app::MIN_SIZE.0,
            Self::AccountsWide => 1440.,
            _ => 1280.,
        }
    }

    /// How tall the window is: tall enough for the pane, so nothing is cut
    /// off by the scroll area.
    const fn height(self) -> f32 {
        if let Some(height) = self.account_height() {
            return height;
        }
        match self {
            Self::Hotkeys => 1180.,
            Self::Diagnostics
            | Self::DiagnosticsFixes
            | Self::DiagnosticsMuseTooOld
            | Self::DiagnosticsCodexTooOld
            | Self::Network => 1880.,
            Self::Defaults | Self::DefaultsEveryHarness | Self::Confirming | Self::ModelGone => {
                1680.
            }
            Self::General | Self::GeneralNix => 400.,
            Self::GeneralDictation => 750.,
            Self::NetworkReadOnly => 1240.,
            Self::NetworkInvalid | Self::StorageEmpty => 760.,
            Self::Storage | Self::StorageSelected => 1400.,
            Self::StorageCleaned => 1440.,
            Self::StorageCleanup
            | Self::StorageDeleteTasks
            | Self::Connectors
            | Self::ConnectorsPointed => 1100.,
            Self::StorageFailed | Self::ConnectorsUnsupported => 480.,
            Self::About => 860.,
            _ => 1280.,
        }
    }

    /// [`Self::height`] for the Account pane's scenes.
    const fn account_height(self) -> Option<f32> {
        Some(match self {
            Self::Account | Self::AccountRefused => 560.,
            // The least height the Main window has.
            Self::AccountCodeSent | Self::AccountSigningIn | Self::AccountsShort => {
                crate::app::MIN_SIZE.1
            }
            Self::AccountWaiting => 400.,
            Self::AccountSignedIn => 800.,
            Self::AccountSignOutFailed => 880.,
            Self::AccountsSeveral | Self::AccountSigningOut => 1160.,
            Self::AccountsNarrow => 1480.,
            Self::AccountSignInWithKey => 600.,
            Self::AccountRecoveryKey | Self::AccountNewRecoveryKey => 820.,
            Self::AccountRecoveryKeyNarrow => 1080.,
            Self::AccountLocked => 1260.,
            Self::AccountSignedOutElsewhere => 1120.,
            Self::AccountSignedOutElsewhereNarrow => 1660.,
            Self::AccountsWide => 1200.,
            Self::AccountLockedNarrow => 1640.,
            _ => return None,
        })
    }
}

const HOUR: u64 = 60 * 60 * 1000;

/// Returns the new-Task defaults the Settings scenes show.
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
        muse_contributor_mode: concierge_client::MuseContributorMode::default(),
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

/// What Diagnostics says in `scene`: Claude Code isn't installed, and Codex
/// and Muse Code are signed out in the one that offers fixes. Pi works there:
/// with no Harness ready, the Setup screen would show instead. Muse Code is
/// older than Concierge can run in the scene of that name.
fn diagnostics_for(scene: Scene) -> Diagnostics {
    let mut shown = diagnostics();
    if matches!(scene, Scene::DiagnosticsFixes) {
        shown.claude.status = ClaudeStatus::Missing;
        shown.claude.program = None;
        shown.claude.version = None;
        shown.claude.account = None;
        for check in &mut shown.harnesses {
            if check.harness == Harness::Pi {
                check.status = HarnessStatus::Ready;
                check.program = Some(PathBuf::from("/home/me/.local/bin/pi"));
                check.version = Some("1.3.0".to_owned());
            } else {
                check.status = HarnessStatus::LoggedOut;
            }
        }
    }
    if matches!(scene, Scene::DiagnosticsMuseTooOld) {
        for check in &mut shown.harnesses {
            if check.harness == Harness::Muse {
                check.version = Some("1.4.0".to_owned());
                check.outdated = true;
                check.fixes.install_ways = vec![InstallWay::Vendor, InstallWay::Homebrew];
            }
        }
    }
    if matches!(scene, Scene::DiagnosticsCodexTooOld) {
        for check in &mut shown.harnesses {
            if check.harness == Harness::Codex {
                check.status = HarnessStatus::LoggedOut;
                check.program = Some(PathBuf::from("/opt/homebrew/bin/codex"));
                check.version = Some("0.165.0".to_owned());
                check.oldest_supported = "0.166.0".to_owned();
                check.outdated = true;
                check.fixes.install_ways = vec![InstallWay::Homebrew, InstallWay::Vendor];
            }
        }
    }
    shown
}

/// The Setup check behind the fixes Diagnostics offers: Claude Code can be
/// installed, with Homebrew too, Codex's sign-in waits for the browser and Muse
/// Code's for its code.
fn fixes_check() -> SetupCheck {
    let diagnostics = diagnostics_for(Scene::DiagnosticsFixes);
    let mut claude = diagnostics.claude;
    claude.fixes = Fixes {
        install_ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
        install: None,
    };
    let mut harnesses = diagnostics.harnesses;
    let waiting = |method, line: &str, code| {
        Some(SignInProgress::Waiting {
            method,
            lines: vec![line.to_owned()],
            code,
        })
    };
    for check in &mut harnesses {
        check.sign_in = match check.harness {
            Harness::Codex => waiting(
                SignInMethod::Browser,
                "Starting local login server on http://localhost:1455.",
                None,
            ),
            Harness::Muse => waiting(
                SignInMethod::DeviceCode,
                "Waiting for approval.",
                Some(SignInCode {
                    code: "WXYZ-1234".to_owned(),
                    url: "https://auth.meta.com/device".to_owned(),
                }),
            ),
            Harness::ClaudeCode | Harness::Pi => None,
        };
    }
    SetupCheck { claude, harnesses }
}

/// Returns the made-up daemon Diagnostics the Settings scenes show.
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
            fixes: Fixes::default(),
            restarting: false,
        },
        harnesses: vec![
            HarnessCheck {
                harness: Harness::Codex,
                status: HarnessStatus::Ready,
                program: Some(PathBuf::from("/home/me/.nix-profile/bin/codex")),
                version: Some("0.163.0".to_owned()),
                oldest_supported: "0.163.0".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
            HarnessCheck {
                harness: Harness::Pi,
                status: HarnessStatus::Missing,
                program: None,
                version: None,
                oldest_supported: "1.3.0".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
            HarnessCheck {
                harness: Harness::Muse,
                status: HarnessStatus::Ready,
                program: Some(PathBuf::from("/home/me/.local/bin/muse")),
                version: Some("1.5.5".to_owned()),
                oldest_supported: "1.5.5".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
        ],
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
    if matches!(scene, Scene::StorageDeleteTasks) {
        let model = cx.update(|cx| settings.read(cx).storage_model().cloned().unwrap());
        cx.update_window(window, |_, window, cx| {
            ask_delete_selected(model, window, cx);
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

/// Gives the Storage model what the daemon would have said for `scene`.
fn show_storage(scene: Scene, model: &Entity<StorageModel>, cx: &mut gpui::App) {
    let now = now_ms();
    model.update(cx, |model, cx| match scene {
        Scene::StorageEmpty => model.loaded(storage::empty_report(), cx),
        Scene::StorageFailed => {
            model.failed("Concierge's background service isn't responding.", cx);
        }
        Scene::StorageCleaned => {
            model.show_outcome(storage::cleanup_outcome(now), cx);
            model.toggle(task_id(3), cx);
        }
        Scene::StorageSelected | Scene::StorageDeleteTasks => {
            model.loaded(storage::report(now), cx);
            model.set_selected(task_id(1), true, cx);
            model.set_selected(task_id(2), true, cx);
        }
        _ => {
            model.loaded(storage::report(now), cx);
            model.toggle(task_id(2), cx);
        }
    });
}

/// Gives the Network pane in `settings`, once it was built, what the daemon
/// would have said for `scene`, through `cx`.
fn show_network(scene: Scene, settings: &Entity<SettingsView>, cx: &mut gpui::App) {
    if let Some(media) = settings.read(cx).media_model(cx) {
        media.update(cx, |media, cx| {
            media.value().seed(MediaSettings {
                load_from_web: true,
            });
            cx.notify();
        });
    }
    if let Some(model) = settings.read(cx).network_model().cloned() {
        model.update(cx, |model, cx| {
            model.loaded(network(scene), cx);
            if matches!(scene, Scene::Network) {
                model.set_draft(HostList::Allow, "*.cloudfront.net".to_owned(), cx);
            }
        });
    }
}

/// Gives the Connectors model what the daemon would have said for `scene`.
fn show_connectors(scene: Scene, model: &Entity<ConnectorsModel>, cx: &mut gpui::App) {
    model.update(cx, |model, cx| {
        if matches!(scene, Scene::ConnectorsUnsupported) {
            let refused = ClientError::Daemon(Failure {
                sign_in: None,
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

/// The global shortcuts bound on this computer's keys, as the platform the
/// scene is drawn on shows them.
fn bound_hotkeys() -> Hotkey {
    let mac = cfg!(target_os = "macos");
    Hotkey::Bound {
        triggers: [
            ("quick-panel", "⌃⌥Space", "Ctrl+Alt+Space"),
            ("share-selection", "⌃⌥S", "Ctrl+Alt+S"),
        ]
        .map(|(id, on_mac, on_linux)| Trigger {
            id: id.to_owned(),
            keys: if mac { on_mac } else { on_linux }.to_owned(),
        })
        .to_vec(),
        configurable: !mac,
    }
}

/// Fills `app` with what the system and the daemon would have said before
/// Settings opens on `scene`. `cx` redraws.
fn fill_app(scene: Scene, app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    app.set_hotkey(bound_hotkeys(), cx);
    app.select(Some(task_id(1)), cx);
    if matches!(scene, Scene::About) {
        app.daemon_version_checked(env!("CARGO_PKG_VERSION").to_owned(), cx);
    } else {
        app.set_tray(Tray::Shown, cx);
    }
    if matches!(scene, Scene::DiagnosticsFixes) {
        app.setup_checked(Ok(fixes_check()), cx);
    }
    if matches!(
        scene,
        Scene::DiagnosticsMuseTooOld | Scene::DiagnosticsCodexTooOld
    ) {
        let Diagnostics {
            claude, harnesses, ..
        } = diagnostics_for(scene);
        app.setup_checked(Ok(SetupCheck { claude, harnesses }), cx);
    }
}

/// Opens Settings on `scene`'s section, the way the user got there.
fn open_section(scene: Scene, app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    match scene {
        Scene::Network => {
            let refused = ["mcp.linear.app", "sentry.io"].map(str::to_owned).to_vec();
            app.open_network_settings(refused, cx);
        }
        Scene::ConnectorsPointed => {
            app.open_connectors_settings(vec!["plugin:office:n8n-mcp".to_owned()], cx);
        }
        _ => app.show_settings_section(scene.section(), cx),
    }
}

/// Writes `scene` in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    open(scene, mode).shoot(path);
}

/// Opens Settings on `scene`, with what the daemon would have said and the
/// dialog the scene asks in, if any.
///
/// Returns the window. Without a tray icon, Quit shows at the foot of About.
/// The first frame builds the pane, which then gets what the daemon would have
/// said.
///
/// `mode` sets the Settings theme.
pub(super) fn open(scene: Scene, mode: ThemeMode) -> super::surfaces::Opened {
    use crate::model::open_at_login::{DecidedBy, OFF, OpenAtLogin};
    let login = match scene {
        Scene::GeneralNix => OpenAtLogin {
            on: true,
            decided_by: DecidedBy::Nix,
        },
        _ => OFF,
    };
    crate::open_at_login::scene::SHOWN.set(Some(login));
    let (mut cx, app, runtime) = headless_app();
    cx.update(|cx| {
        install_dictation(scene, cx);
        shortcuts::start(None, key_binding, cx);
        app.update(cx, |app, cx| {
            app.grants_checked(grants(), cx);
            fill_app(scene, app, cx);
            open_section(scene, app, cx);
        });
    });
    let (main, window) = open_main_window(
        &mut cx,
        &app,
        size(px(scene.width()), px(scene.height())),
        mode,
    );
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window).unwrap();
    let settings: Entity<SettingsView> =
        cx.update(|cx| main.read(cx).settings_view().cloned().unwrap());
    cx.update(|cx| {
        let (defaults_model, diagnostics_model) = {
            let view = settings.read(cx);
            (
                view.defaults_model().cloned(),
                view.diagnostics_model().cloned(),
            )
        };
        if let Some(model) = settings.read(cx).account_model().cloned() {
            show_account(scene, &model, cx);
        }
        if let Some(model) = settings.read(cx).storage_model().cloned() {
            show_storage(scene, &model, cx);
        }
        let connectors = settings.read(cx).connectors_model().clone();
        show_connectors(scene, &connectors, cx);
        show_network(scene, &settings, cx);
        if let Some(model) = defaults_model {
            let shown = match scene {
                Scene::ModelGone => NewTaskDefaults {
                    model: Some("sonnet".to_owned()),
                    ..defaults()
                },
                _ => defaults(),
            };
            model.update(cx, |model, cx| {
                model.loaded(shown, models(), cx);
                if matches!(scene, Scene::DefaultsEveryHarness) {
                    model.harnesses_loaded(Harness::ALL.to_vec(), cx);
                }
            });
        }
        if let Some(model) = diagnostics_model {
            model.update(cx, |model, cx| model.loaded(diagnostics_for(scene), cx));
        }
    });
    open_dialogs(scene, &mut cx, &app, &settings, window);
    super::surfaces::Opened::new(cx, app, main, window, runtime)
}

/// Sets dictation up in `cx` for `scene` where it shows the speech model's
/// row.
fn install_dictation(scene: Scene, cx: &mut gpui::App) {
    if matches!(scene, Scene::GeneralDictation) {
        let speech_models = std::env::temp_dir().join("concierge-snapshot-models");
        crate::state::dictation::install(&speech_models, cx);
    }
}

/// What the speech model row is doing in a shot.
#[derive(Clone, Copy)]
enum PickerState {
    Rest,
    Hover,
    Focus,
    Open,
}

/// Every state of the speech model row, with each model picked.
const DICTATION_SHOTS: [((SpeechModelId, PickerState), &str); 8] = {
    use PickerState::{Focus, Hover, Open, Rest};
    use SpeechModelId::{CohereTranscribe2Nano as Cohere, WhisperBaseEn as Whisper};
    [
        ((Cohere, Rest), "settings-screen-general-dictation"),
        ((Cohere, Hover), "settings-screen-general-dictation-hover"),
        ((Cohere, Focus), "settings-screen-general-dictation-focus"),
        ((Cohere, Open), "settings-screen-general-dictation-open"),
        ((Whisper, Rest), "settings-screen-general-dictation-whisper"),
        (
            (Whisper, Hover),
            "settings-screen-general-dictation-whisper-hover",
        ),
        (
            (Whisper, Focus),
            "settings-screen-general-dictation-whisper-focus",
        ),
        (
            (Whisper, Open),
            "settings-screen-general-dictation-whisper-open",
        ),
    ]
};

/// Writes General with `model` picked and the row in `state`, in `mode`'s
/// theme, to `path`. In a developer build the picker is the second tab stop
/// from the end, before the title bar's sidebar button.
fn render_dictation((model, state): (SpeechModelId, PickerState), mode: ThemeMode, path: &Path) {
    const PICKER: &str = "settings-dictation-model";
    let mut opened = open(Scene::GeneralDictation, mode);
    opened.cx.update(|cx| {
        if let Some(dictation) = crate::state::dictation::dictation(cx) {
            dictation.update(cx, |dictation, cx| dictation.pick(model, cx));
        }
    });
    opened.cx.run_until_parked();
    let _drawn = opened.cx.capture_screenshot(opened.window).unwrap();
    match state {
        PickerState::Rest => {}
        PickerState::Hover => opened.hover_probed(PICKER),
        PickerState::Open => opened.click_probed(PICKER),
        PickerState::Focus => {
            for _ in 0..2 {
                opened
                    .cx
                    .update_window(opened.window, |_, window, cx| {
                        window.dispatch_keystroke(gpui::Keystroke::parse("shift-tab").unwrap(), cx);
                    })
                    .unwrap();
                opened.cx.run_until_parked();
                let _drawn = opened.cx.capture_screenshot(opened.window).unwrap();
            }
        }
    }
    opened.shoot(path);
}

/// Renders General with the speech model row, a renderer of its own so
/// `CONCIERGE_SCENES=settings-dictation` draws it alone.
pub(super) fn render_settings_dictation() {
    super::render_scenes(&DICTATION_SHOTS, render_dictation);
}

/// Renders the Settings scenes to snapshot images. Takes nothing and
/// returns nothing.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_settings() {
    super::render_scenes(
        &[
            (Scene::General, "settings-screen-general"),
            (Scene::GeneralNix, "settings-screen-general-nix"),
            (Scene::Hotkeys, "settings-screen-hotkeys"),
            (Scene::Defaults, "settings-screen-defaults"),
            (
                Scene::DefaultsEveryHarness,
                "settings-screen-defaults-every-harness",
            ),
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
                Scene::AccountSignInWithKey,
                "settings-screen-account-sign-in-with-key",
            ),
            (
                Scene::AccountRecoveryKey,
                "settings-screen-account-recovery-key",
            ),
            (
                Scene::AccountRecoveryKeyNarrow,
                "settings-screen-account-recovery-key-narrow",
            ),
            (
                Scene::AccountNewRecoveryKey,
                "settings-screen-account-new-recovery-key",
            ),
            (Scene::AccountLocked, "settings-screen-account-locked"),
            (
                Scene::AccountLockedNarrow,
                "settings-screen-account-locked-narrow",
            ),
            (
                Scene::AccountSignOutFailed,
                "settings-screen-account-sign-out-failed",
            ),
            (
                Scene::AccountSignedOutElsewhere,
                "settings-screen-account-signed-out-elsewhere",
            ),
            (
                Scene::AccountSignedOutElsewhereNarrow,
                "settings-screen-account-signed-out-elsewhere-narrow",
            ),
            (Scene::AccountsWide, "settings-screen-accounts-wide"),
            (Scene::AccountsShort, "settings-screen-accounts-short"),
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
            (Scene::StorageSelected, "settings-screen-storage-selected"),
            (
                Scene::StorageDeleteTasks,
                "settings-screen-storage-delete-tasks",
            ),
            (Scene::StorageCleaned, "settings-screen-storage-cleaned"),
            (Scene::StorageCleanup, "settings-screen-storage-cleanup"),
            (Scene::StorageEmpty, "settings-screen-storage-empty"),
            (Scene::StorageFailed, "settings-screen-storage-failed"),
            (Scene::Diagnostics, "settings-screen-diagnostics"),
            (Scene::DiagnosticsFixes, "settings-screen-diagnostics-fixes"),
            (
                Scene::DiagnosticsMuseTooOld,
                "settings-screen-diagnostics-muse-too-old",
            ),
            (
                Scene::DiagnosticsCodexTooOld,
                "settings-screen-diagnostics-codex-too-old",
            ),
            (Scene::About, "settings-screen-about"),
        ],
        render,
    );
}
