//! Phase 15's requests, answers, updates, failures and notices read back
//! as they were written through the shared enums, under their own flat
//! tags, which none of the shared enums' own variants has.
//!
//! The `tag` functions match without a wildcard, so a new variant doesn't
//! compile until it has an arm here; give it a sample in the list beside it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::PathBuf;

use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::{Resolved, Source};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::desktop_entry::TargetKind;
use ensemblr_core::forge::Forge;
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::paths::Places;
use ensemblr_core::root::{ManagedDir, RootInfo, RootProblem, RootSource, RootVerdict};
use ensemblr_core::setup::{
    Check, CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem, Role, SettingsPane,
    SetupReport,
};
use ensemblr_core::{
    Diagnostic, DiagnosticCode, Format, HarnessId, ProjectId, ProjectName, RepoPath, SessionId,
    Severity, WorkspaceId,
};
use ensemblr_protocol::settings::{
    AppFacts, CloneLine, ConfigDiagnostic, ConfigSnapshot, DiffLine, DiffLineKind, FileState,
    FilesIndex, ForgeOwner, ForgeOwnerKind, ForgeRepoInfo, ForgeTarget, ForgeVisibility, GhOwner,
    GhRepo, Hit, IoKind, LaunchEnv, LayerValue, MatchedOn, MergePreview, MergeToken, OpenTarget,
    OwnerBlock, OwnerKind, PaletteResults, PublishProblem, RemoteFolder, RepoFile, RepoKey,
    RepoKeyView, RepoSettingsView, SettingsFailure, SettingsNotice, SettingsRequest,
    SettingsResponse, SettingsUpdate,
};
use ensemblr_protocol::{Failure, Notice, ProjectInfo, Request, Response, Update};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

fn path() -> PathBuf {
    PathBuf::from("/home/you/Ensemblr/repos/notes")
}

fn project() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap()
}

fn workspace() -> WorkspaceId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()
}

fn root() -> RootInfo {
    RootInfo {
        path: PathBuf::from("/home/you/Ensemblr"),
        source: RootSource::Stored,
    }
}

fn places() -> Places {
    Places::under(&PathBuf::from("/tmp/ensemblr"))
}

fn snapshot() -> Box<ConfigSnapshot> {
    Box::new(ConfigSnapshot {
        revision: 7,
        path: PathBuf::from("/home/you/.config/ensemblr/config.json"),
        file: FileState::Unparseable {
            line: 12,
            column: 4,
        },
        last_good_at_ms: Some(1_761_000_000_000),
        values: vec![Resolved {
            id: SettingId::Theme,
            value: json!("dark"),
            source: Source::Managed,
            locked: true,
        }],
        diagnostics: vec![ConfigDiagnostic {
            setting: Some(SettingId::Theme),
            found: Some(json!("blue")),
            diagnostic: Diagnostic {
                severity: Severity::Warning,
                path: "$.app.appearance.theme".to_owned(),
                code: DiagnosticCode::BadFormat {
                    format: Format::DateTime,
                },
            },
        }],
        root: root(),
    })
}

fn report() -> SetupReport {
    SetupReport {
        ready: true,
        forge_ready: false,
        checks: vec![
            Check {
                id: CheckId::Harness(HarnessId::Codex),
                state: CheckState::Warning(CheckProblem::Harness {
                    problem: HarnessProblem::Untested {
                        version: "0.163.0".to_owned(),
                    },
                }),
                role: Role::OneOf,
                relevant: true,
                fixes: vec![
                    Fix::Copy {
                        command: "npm i -g @openai/codex".to_owned(),
                    },
                    Fix::ChooseExecutable {
                        harness: HarnessId::Codex,
                    },
                    Fix::OpenPane {
                        pane: SettingsPane::Harnesses,
                    },
                ],
                facts: vec![Fact::Version("0.163.0".to_owned()), Fact::Program(path())],
                checked_at_ms: Some(5),
            },
            Check {
                id: CheckId::Root,
                state: CheckState::Failed(CheckProblem::Root {
                    problem: RootProblem::UnmanagedContent { entries: 3 },
                }),
                role: Role::Needed,
                relevant: true,
                fixes: vec![Fix::ChooseRoot],
                facts: vec![Fact::Bytes(10), Fact::Count(2), Fact::Path(path())],
                checked_at_ms: None,
            },
        ],
        runs: Vec::new(),
    }
}

fn hit<T>(id: T, on: MatchedOn) -> Hit<T> {
    Hit {
        id,
        score: 90,
        positions: vec![0, 2],
        on,
    }
}

fn palette() -> PaletteResults {
    PaletteResults {
        seq: 4,
        workspaces: vec![hit(workspace(), MatchedOn::Branch)],
        projects: vec![hit(project(), MatchedOn::Name)],
        sessions: vec![hit(
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70"
                .parse::<SessionId>()
                .unwrap(),
            MatchedOn::Name,
        )],
        files: vec![hit("src/main.rs".to_owned(), MatchedOn::Path)],
        files_index: FilesIndex::Ready { count: 10_000 },
    }
}

fn repo_view() -> Box<RepoSettingsView> {
    Box::new(RepoSettingsView {
        project: project(),
        workspace: Some(workspace()),
        path: path(),
        file: RepoFile::Parsed,
        keys: vec![RepoKeyView {
            key: RepoKey::Prompt(PromptKey::CodeReview),
            effective: Some(LayerValue {
                provenance: Provenance::Personal,
                value: json!("be brief"),
            }),
            layers: vec![],
        }],
        scripts: ensemblr_core::settings::Scripts::default(),
        infisical: None,
        pickup: PickupSettings::default(),
        diagnostics: vec![],
        stranded: true,
    })
}

/// The wire tag of a `SettingsRequest`, written by hand so a new variant fails to compile here.
const fn request_tag(request: &SettingsRequest) -> &'static str {
    match request {
        SettingsRequest::SubscribeConfig => "subscribe_config",
        SettingsRequest::PatchConfig { .. } => "patch_config",
        SettingsRequest::ListForgeOwners { .. } => "list_forge_owners",
        SettingsRequest::ListForgeRepositories { .. } => "list_forge_repositories",
        SettingsRequest::ForgeAvatar { .. } => "forge_avatar",
        SettingsRequest::ForgeProjectAvatar { .. } => "forge_project_avatar",
        SettingsRequest::FinishOnboarding => "finish_onboarding",
        SettingsRequest::CheckRoot { .. } => "check_root",
        SettingsRequest::SetRoot { .. } => "set_root",
        SettingsRequest::SubscribeSetup => "subscribe_setup",
        SettingsRequest::RecheckSetup { .. } => "recheck_setup",
        SettingsRequest::StartFix { .. } => "start_fix",
        SettingsRequest::StopFix { .. } => "stop_fix",
        SettingsRequest::DiagnosticsBundle { .. } => "diagnostics_bundle",
        rest => request_tag_rest(rest),
    }
}

/// The tags of the `SettingsRequest` variants `request_tag` leaves to this one.
const fn request_tag_rest(request: &SettingsRequest) -> &'static str {
    match request {
        SettingsRequest::SubscribeConfig
        | SettingsRequest::PatchConfig { .. }
        | SettingsRequest::ListForgeOwners { .. }
        | SettingsRequest::ListForgeRepositories { .. }
        | SettingsRequest::ForgeAvatar { .. }
        | SettingsRequest::ForgeProjectAvatar { .. }
        | SettingsRequest::FinishOnboarding
        | SettingsRequest::CheckRoot { .. }
        | SettingsRequest::SetRoot { .. }
        | SettingsRequest::SubscribeSetup
        | SettingsRequest::RecheckSetup { .. }
        | SettingsRequest::StartFix { .. }
        | SettingsRequest::StopFix { .. }
        | SettingsRequest::DiagnosticsBundle { .. } => request_tag(request),
        SettingsRequest::CompactStore => "compact_store",
        SettingsRequest::PaletteSearch { .. } => "palette_search",
        SettingsRequest::ListOpenTargets { .. } => "list_open_targets",
        SettingsRequest::OpenIn { .. } => "open_in",
        SettingsRequest::OpenRemote { .. } => "open_remote",
        SettingsRequest::ListGhOwners => "list_gh_owners",
        SettingsRequest::ListGhRepositories { .. } => "list_gh_repositories",
        SettingsRequest::CreateProject { .. } => "create_project",
        SettingsRequest::GhAvatar { .. } => "gh_avatar",
        SettingsRequest::ReadRepoSettings { .. } => "read_repo_settings",
        SettingsRequest::PreviewSettingsMerge { .. } => "preview_settings_merge",
        SettingsRequest::PublishSettingsMerge { .. } => "publish_settings_merge",
        SettingsRequest::RestoreRootSettings { .. } => "restore_root_settings",
    }
}

/// The wire tag of a `SettingsResponse`, written by hand so a new variant fails to compile here.
const fn response_tag(response: &SettingsResponse) -> &'static str {
    match response {
        SettingsResponse::ConfigSubscribed { .. } => "config_subscribed",
        SettingsResponse::ConfigPatched { .. } => "config_patched",
        SettingsResponse::ForgeOwners { .. } => "forge_owners",
        SettingsResponse::ForgeRepositories { .. } => "forge_repositories",
        SettingsResponse::RootVerdict { .. } => "root_verdict",
        SettingsResponse::RootChanged { .. } => "root_changed",
        SettingsResponse::SetupSubscribed { .. } => "setup_subscribed",
        SettingsResponse::Bundle { .. } => "bundle",
        SettingsResponse::Compacted { .. } => "compacted",
        SettingsResponse::PaletteResults { .. } => "palette_results",
        SettingsResponse::OpenTargets { .. } => "open_targets",
        SettingsResponse::GhOwners { .. } => "gh_owners",
        SettingsResponse::GhRepositories { .. } => "gh_repositories",
        SettingsResponse::GhAvatar { .. } => "gh_avatar",
        SettingsResponse::ProjectCreated { .. } => "project_created",
        SettingsResponse::RepoSettings { .. } => "repo_settings",
        SettingsResponse::SettingsMergePreview { .. } => "settings_merge_preview",
        SettingsResponse::SettingsPublished { .. } => "settings_published",
        SettingsResponse::SettingsRestored { .. } => "settings_restored",
    }
}

const fn update_tag(update: &SettingsUpdate) -> &'static str {
    match update {
        SettingsUpdate::ConfigChanged { .. } => "config_changed",
        SettingsUpdate::SetupChanged { .. } => "setup_changed",
        SettingsUpdate::CloneProgress { .. } => "clone_progress",
    }
}

/// The wire tag of a `SettingsFailure`, written by hand so a new variant fails to compile here.
const fn failure_tag(failure: &SettingsFailure) -> &'static str {
    match failure {
        SettingsFailure::SettingLocked { .. } => "setting_locked",
        SettingsFailure::InvalidSetting { .. } => "invalid_setting",
        SettingsFailure::SettingNotWritable { .. } => "setting_not_writable",
        SettingsFailure::ConfigChangedOnDisk => "config_changed_on_disk",
        SettingsFailure::WriteFailed { .. } => "write_failed",
        SettingsFailure::RootRefused { .. } => "root_refused",
        SettingsFailure::RootFromEnvironment => "root_from_environment",
        SettingsFailure::UnknownOpenTarget { .. } => "unknown_open_target",
        SettingsFailure::LaunchFailed { .. } => "launch_failed",
        SettingsFailure::PreviewStale => "preview_stale",
        SettingsFailure::MergeConflicted { .. } => "merge_conflicted",
        SettingsFailure::RootSettingsStagedOrConflicted => "root_settings_staged_or_conflicted",
        SettingsFailure::PublishFailed { .. } => "publish_failed",
    }
}

const fn notice_tag(notice: &SettingsNotice) -> &'static str {
    match notice {
        SettingsNotice::PublishSkipped { .. } => "publish_skipped",
        SettingsNotice::UnregisteredClonesFound { .. } => "unregistered_clones_found",
    }
}

/// Writes every sample through `wrap`, checks its `field` is its own flat
/// tag, and reads it back through the shared enum: a tag one of the shared
/// enum's own variants had would read back as that variant, or not at all.
fn check_all<I, O>(samples: Vec<I>, field: &str, tag: fn(&I) -> &'static str, wrap: fn(I) -> O)
where
    O: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let mut tags = BTreeSet::new();
    for sample in samples {
        let name = tag(&sample);
        assert!(tags.insert(name), "two samples of {name}");
        let outer = wrap(sample);
        let json = serde_json::to_value(&outer).unwrap();
        assert_eq!(json[field], name, "{json}");
        let read: O = serde_json::from_value(json).unwrap();
        assert_eq!(read, outer);
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one entry per request, listed so a new one cannot be forgotten"
)]
fn every_settings_request_reads_back_through_the_shared_enum() {
    let samples = vec![
        SettingsRequest::SubscribeConfig,
        SettingsRequest::PatchConfig {
            changes: vec![
                ConfigChange {
                    id: SettingId::SendShortcut,
                    value: Some(json!("mod+enter")),
                },
                ConfigChange {
                    id: SettingId::ReduceMotion,
                    value: None,
                },
            ],
        },
        SettingsRequest::FinishOnboarding,
        SettingsRequest::CheckRoot { path: path() },
        SettingsRequest::SetRoot { path: path() },
        SettingsRequest::SubscribeSetup,
        SettingsRequest::RecheckSetup {
            only: Some(vec![CheckId::GhSignedIn, CheckId::Harness(HarnessId::Pi)]),
        },
        SettingsRequest::DiagnosticsBundle {
            app: AppFacts {
                version: "0.1.0".to_owned(),
                display: Some("wayland".to_owned()),
                chrome: "linux-csd".to_owned(),
                scale_percent: 125,
                window_width: 1280,
                window_height: 800,
                reduce_motion: false,
                increase_contrast: true,
                palette: "tritanopia".to_owned(),
            },
        },
        SettingsRequest::StartFix {
            program: ensemblr_core::setup::Program::Gh,
            kind: ensemblr_core::setup::FixKind::SignIn,
            way: ensemblr_core::setup::Way::Vendor,
        },
        SettingsRequest::StopFix {
            program: ensemblr_core::setup::Program::Git,
        },
        SettingsRequest::CompactStore,
        SettingsRequest::PaletteSearch {
            seq: 4,
            query: "mainrs".to_owned(),
            workspace: Some(workspace()),
            limit: 8,
        },
        SettingsRequest::ListOpenTargets { rescan: true },
        SettingsRequest::OpenIn {
            workspace: workspace(),
            path: Some(RepoPath::parse("src/main.rs").unwrap()),
            target: "dev.zed.Zed.desktop".to_owned(),
            launch: LaunchEnv {
                activation_token: Some("token".to_owned()),
                display: vec![("WAYLAND_DISPLAY".to_owned(), "wayland-0".to_owned())],
            },
        },
        SettingsRequest::OpenRemote {
            target: "dev.zed.Zed.desktop".to_owned(),
            remote: RemoteFolder {
                host: "bach.local".to_owned(),
                user: Some("psoldunov".to_owned()),
                port: Some(2222),
                path: "/home/psoldunov/Ensemblr/workspaces/demo".to_owned(),
            },
            launch: LaunchEnv::default(),
        },
        SettingsRequest::ListGhOwners,
        SettingsRequest::ListGhRepositories {
            owner: Some("theswisscheese".to_owned()),
        },
        SettingsRequest::CreateProject {
            name: "notes".to_owned(),
            parent: Some(path()),
            owner: Some("group/sub".to_owned()),
            forge: Some(ForgeTarget {
                forge: Forge::Gitlab,
                host: "git.example.test".to_owned(),
            }),
        },
        SettingsRequest::ListForgeOwners {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
        },
        SettingsRequest::ListForgeRepositories {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            owner: Some("group/sub".to_owned()),
        },
        SettingsRequest::ForgeAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            owner: "group".to_owned(),
        },
        SettingsRequest::ForgeProjectAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "group/sub/project".to_owned(),
        },
        SettingsRequest::GhAvatar {
            owner: "theswisscheese".to_owned(),
        },
        SettingsRequest::ReadRepoSettings {
            project: project(),
            workspace: Some(workspace()),
        },
        SettingsRequest::PreviewSettingsMerge {
            project: project(),
            workspace: workspace(),
        },
        SettingsRequest::PublishSettingsMerge {
            token: MergeToken("abc".to_owned()),
        },
        SettingsRequest::RestoreRootSettings { project: project() },
    ];
    check_all(samples, "type", request_tag, Request::Settings);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one entry per response, listed so a new one cannot be forgotten"
)]
fn every_settings_response_reads_back_through_the_shared_enum() {
    let info = ProjectInfo {
        id: project(),
        name: ProjectName::new("notes").unwrap(),
        remote: None,
        path: path(),
        cloned: true,
        origin: None,
        origin_url: None,
        forge: None,
    };
    let samples = vec![
        SettingsResponse::ConfigSubscribed {
            snapshot: snapshot(),
        },
        SettingsResponse::ConfigPatched { revision: 8 },
        SettingsResponse::RootVerdict {
            verdict: RootVerdict::Shared {
                dirs: vec![ManagedDir::Repos],
            },
        },
        SettingsResponse::RootChanged {
            root: root(),
            places: places(),
            notices: vec![Notice::Settings(SettingsNotice::UnregisteredClonesFound {
                count: 2,
            })],
        },
        SettingsResponse::SetupSubscribed { report: report() },
        SettingsResponse::Bundle {
            text: "ensemblr diagnostics".to_owned(),
            saved: path(),
        },
        SettingsResponse::Compacted {
            before: 10,
            after: 4,
        },
        SettingsResponse::PaletteResults { results: palette() },
        SettingsResponse::OpenTargets {
            targets: vec![OpenTarget {
                id: "code.desktop".to_owned(),
                name: "Visual Studio Code".to_owned(),
                kind: TargetKind::Editor,
                icon: Some(path()),
                ssh: true,
            }],
            primary: Some("code.desktop".to_owned()),
        },
        SettingsResponse::ForgeOwners {
            owners: vec![ForgeOwner {
                path: "group/sub".to_owned(),
                name: "Sub".to_owned(),
                kind: ForgeOwnerKind::Group,
                blocked: None,
            }],
            last: Some("group/sub".to_owned()),
        },
        SettingsResponse::ForgeRepositories {
            repositories: vec![ForgeRepoInfo {
                path: "group/sub/project".to_owned(),
                description: None,
                visibility: ForgeVisibility::Internal,
                updated_at: Some("2026-12-11T10:00:00Z".to_owned()),
            }],
        },
        SettingsResponse::GhOwners {
            owners: vec![GhOwner {
                login: "theswisscheese".to_owned(),
                kind: OwnerKind::Organization,
                blocked: Some(OwnerBlock::OwnersOnly),
            }],
            last: None,
        },
        SettingsResponse::GhRepositories {
            repositories: vec![GhRepo {
                name_with_owner: "ensemblr-hq/ensemblr".to_owned(),
                description: None,
                private: true,
                updated_at: Some("2026-10-24T12:00:00Z".to_owned()),
            }],
        },
        SettingsResponse::GhAvatar { path: Some(path()) },
        SettingsResponse::ProjectCreated {
            project: info,
            notices: vec![Notice::Settings(SettingsNotice::PublishSkipped {
                reason: PublishProblem::GhSignedOut,
            })],
        },
        SettingsResponse::RepoSettings { view: repo_view() },
        SettingsResponse::SettingsMergePreview {
            preview: MergePreview::Clean {
                token: MergeToken("abc".to_owned()),
                diff: vec![DiffLine {
                    kind: DiffLineKind::Added,
                    text: "setup = \"just setup\"".to_owned(),
                }],
            },
        },
        SettingsResponse::SettingsPublished { snapshot: path() },
        SettingsResponse::SettingsRestored { snapshot: path() },
    ];
    check_all(samples, "type", response_tag, Response::Settings);
}

#[test]
fn every_settings_update_reads_back_through_the_shared_enum() {
    let samples = vec![
        SettingsUpdate::ConfigChanged {
            snapshot: snapshot(),
        },
        SettingsUpdate::SetupChanged { report: report() },
        SettingsUpdate::CloneProgress {
            line: CloneLine {
                text: "Receiving objects:  45% (450/1000)".to_owned(),
                open: true,
                problem: false,
            },
        },
    ];
    check_all(samples, "type", update_tag, Update::Settings);
}

#[test]
fn every_settings_failure_reads_back_through_the_shared_enum() {
    let samples = vec![
        SettingsFailure::SettingLocked {
            id: SettingId::Theme,
        },
        SettingsFailure::InvalidSetting {
            id: SettingId::TerminalFontSize,
            problem: Box::new(DiagnosticCode::OutOfRange {
                min: 8.into(),
                max: 24.into(),
            }),
        },
        SettingsFailure::SettingNotWritable {
            id: SettingId::QueueConcurrency,
        },
        SettingsFailure::ConfigChangedOnDisk,
        SettingsFailure::WriteFailed {
            path: path(),
            kind: IoKind::NoSpace,
        },
        SettingsFailure::RootRefused {
            problem: RootProblem::Forbidden,
        },
        SettingsFailure::RootFromEnvironment,
        SettingsFailure::UnknownOpenTarget {
            id: "gone.desktop".to_owned(),
        },
        SettingsFailure::LaunchFailed { status: Some(127) },
        SettingsFailure::PreviewStale,
        SettingsFailure::MergeConflicted { count: 2 },
        SettingsFailure::RootSettingsStagedOrConflicted,
        SettingsFailure::PublishFailed {
            status: None,
            forge: Forge::Gitlab,
        },
    ];
    check_all(samples, "code", failure_tag, Failure::Settings);
}

#[test]
fn every_settings_notice_reads_back_through_the_shared_enum() {
    let samples = vec![
        SettingsNotice::PublishSkipped {
            reason: PublishProblem::OwnerRefused,
        },
        SettingsNotice::UnregisteredClonesFound { count: 1 },
    ];
    check_all(samples, "code", notice_tag, Notice::Settings);
}

#[test]
fn a_clone_without_a_destination_still_reads() {
    let read: Request = serde_json::from_value(json!({
        "type": "clone_project",
        "repository": "ensemblr-hq/ensemblr",
    }))
    .unwrap();
    assert_eq!(
        read,
        Request::CloneProject {
            repository: "ensemblr-hq/ensemblr".to_owned(),
            destination: None,
        }
    );
}

#[test]
fn a_create_project_written_before_gitlab_publishes_to_github() {
    let mut json = serde_json::to_value(Request::Settings(SettingsRequest::CreateProject {
        name: "notes".to_owned(),
        parent: None,
        owner: Some("octocat".to_owned()),
        forge: None,
    }))
    .unwrap();
    assert!(json.get("forge").is_none(), "{json}");
    json.as_object_mut().unwrap().remove("forge");
    let Request::Settings(SettingsRequest::CreateProject { forge, owner, .. }) =
        serde_json::from_value(json).unwrap()
    else {
        panic!("not a create_project");
    };
    assert_eq!((forge, owner.as_deref()), (None, Some("octocat")));
}
