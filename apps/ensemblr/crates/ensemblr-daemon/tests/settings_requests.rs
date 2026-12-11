//! Every phase 15 request reaches the module that owns it and gets an
//! answer: a refusal it can name rather than a dropped request. The
//! subscriptions are the connection's, so here they are `unsupported`.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_core::setup::CheckId;
use ensemblr_protocol::settings::{AppFacts, LaunchEnv, MergeToken, SettingsRequest};
use ensemblr_protocol::{Failure, Request};
use support::{Fixture, add_project};

#[tokio::test]
async fn every_settings_request_is_answered() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let workspace = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f"
        .parse()
        .expect("a workspace id");
    // A folder of its own under the fixture's, which nothing else uses.
    let path = fixture.temp.path().join("elsewhere");
    let requests = [
        SettingsRequest::PatchConfig { changes: vec![] },
        SettingsRequest::FinishOnboarding,
        SettingsRequest::CheckRoot { path: path.clone() },
        SettingsRequest::SetRoot { path: path.clone() },
        SettingsRequest::RecheckSetup {
            only: Some(vec![CheckId::Git]),
        },
        SettingsRequest::DiagnosticsBundle {
            app: AppFacts {
                version: "0.1.0".to_owned(),
                display: None,
                chrome: "linux-csd".to_owned(),
                scale_percent: 100,
                window_width: 1280,
                window_height: 800,
                reduce_motion: false,
                increase_contrast: false,
                palette: "default".to_owned(),
            },
        },
        SettingsRequest::CompactStore,
        SettingsRequest::PaletteSearch {
            seq: 1,
            query: "x".to_owned(),
            workspace: None,
            limit: 5,
        },
        SettingsRequest::ListOpenTargets { rescan: false },
        SettingsRequest::OpenIn {
            workspace,
            path: None,
            target: "none.desktop".to_owned(),
            launch: LaunchEnv::default(),
        },
        SettingsRequest::ListGhOwners,
        SettingsRequest::ListGhRepositories { owner: None },
        SettingsRequest::CreateProject {
            name: "notes".to_owned(),
            parent: Some(path),
            owner: None,
            forge: None,
        },
        // Refused before it could reach the network.
        SettingsRequest::GhAvatar {
            owner: "../not-a-login".to_owned(),
        },
        SettingsRequest::ReadRepoSettings {
            project,
            workspace: None,
        },
        SettingsRequest::PreviewSettingsMerge { project, workspace },
        SettingsRequest::PublishSettingsMerge {
            token: MergeToken("stale".to_owned()),
        },
        SettingsRequest::RestoreRootSettings { project },
    ];
    for request in requests {
        // Any answer will do: the request reached its owner and came back.
        let _answered = daemon.request(Request::Settings(request)).await;
    }
    for subscription in [
        SettingsRequest::SubscribeConfig,
        SettingsRequest::SubscribeSetup,
    ] {
        assert_eq!(
            daemon.request(Request::Settings(subscription)).await,
            Err(Failure::Unsupported)
        );
    }
    daemon.close();
}
