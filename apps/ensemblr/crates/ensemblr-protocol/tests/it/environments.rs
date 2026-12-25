//! Phase 19's wire tags (ADR 0193): bytes in place of paths, uploads, the
//! folder browser, the log tail, an Environment's own facts, Open in over
//! SSH, a Linear sign-in relayed through the app, and copying a sign-in.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::path::PathBuf;

use ensemblr_core::integrations::{InfisicalAccountId, SignInId};
use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use ensemblr_core::review::ContentHash;
use ensemblr_core::{CallbackId, EnvironmentId, SessionId, UploadId, WorkspaceId};
use ensemblr_protocol::settings::{OpenTarget, RemoteFolder, SettingsRequest};
use ensemblr_protocol::{
    AttachmentSource, BLOB_CHUNK_MAX, BlobChunk, BlobFailure, BlobHash, BlobPlace, BlobRequest,
    BlobStat, DaemonStatus, Failure, FileRef, FolderEntry, FolderEntryKind, FolderFailure,
    FolderListing, IntegrationsRequest, IntegrationsResponse, LinearRelay, ProjectInfo, Request,
    Response, SecretValue, SignInExport, SignInRef, UploadFailure, UploadRequest, UploadStarted,
};
use serde_json::{Value, json};

const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

fn round_trip<T>(value: &T) -> Value
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(&serde_json::from_value::<T>(json.clone()).unwrap(), value);
    json
}

fn workspace() -> WorkspaceId {
    ID.parse().unwrap()
}

fn hash() -> BlobHash {
    BlobHash("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".to_owned())
}

#[test]
fn every_place_on_the_disk_reads_back_under_its_kind() {
    let places = [
        (
            BlobPlace::Media {
                session: ID.parse::<SessionId>().unwrap(),
                path: PathBuf::from("/w/chart.png"),
            },
            "media",
        ),
        (
            BlobPlace::WorkspaceFile {
                worktree: None,
                workspace: workspace(),
                file: FileRef::Workspace {
                    path: ensemblr_core::RepoPath::parse("docs/a.png").unwrap(),
                },
            },
            "workspace_file",
        ),
        (
            BlobPlace::WorkspaceBlob {
                workspace: workspace(),
                hash: "da39a3ee5e6b4b0d3255bfef95601890afd80709"
                    .parse::<ContentHash>()
                    .unwrap(),
            },
            "workspace_blob",
        ),
        (
            BlobPlace::Avatar {
                owner: "octocat".to_owned(),
            },
            "avatar",
        ),
        (
            BlobPlace::LinearAsset {
                account: ID.parse().unwrap(),
                url: "https://uploads.linear.app/a.png".to_owned(),
            },
            "linear_asset",
        ),
        (
            BlobPlace::OpenInIcon {
                target: "code.desktop".to_owned(),
            },
            "open_in_icon",
        ),
    ];
    for (place, kind) in places {
        assert_eq!(round_trip(&place)["kind"], kind);
    }
}

#[test]
fn a_blob_request_is_tagged_blob_then_its_name() {
    let place = BlobPlace::Avatar {
        owner: "octocat".to_owned(),
    };
    let json = round_trip(&Request::Blob(BlobRequest::Stat {
        place: place.clone(),
    }));
    assert_eq!(
        json,
        json!({"type": "blob", "blob": "stat", "place": {"kind": "avatar", "owner": "octocat"}})
    );
    let json = round_trip(&Request::Blob(BlobRequest::Read {
        place,
        hash: hash(),
        offset: 8_388_608,
        len: BLOB_CHUNK_MAX,
    }));
    assert_eq!(json["blob"], "read");
    assert_eq!(json["len"], 8_388_608);
}

#[test]
fn bytes_go_as_base64_and_come_back_whole() {
    let chunk = BlobChunk::new(16, &[0, 1, 2, 253, 254, 255]);

    assert_eq!(
        round_trip(&Response::BlobChunk(chunk.clone()))["bytes"],
        "AAEC/f7/"
    );
    assert_eq!(chunk.decode(), Some(vec![0, 1, 2, 253, 254, 255]));
    let stat = BlobStat {
        hash: hash(),
        size: 6,
        media_type: Some("image/png".to_owned()),
    };
    assert_eq!(round_trip(&Response::BlobStat(stat))["type"], "blob_stat");
    assert_eq!(
        BlobChunk {
            offset: 0,
            bytes: "not base64!".to_owned()
        }
        .decode(),
        None
    );
}

#[test]
fn a_refused_read_says_why_in_a_code() {
    for (failure, problem) in [
        (BlobFailure::NotFound, "not_found"),
        (BlobFailure::OutsideReach, "outside_reach"),
        (BlobFailure::Changed, "changed"),
        (BlobFailure::TooLarge, "too_large"),
    ] {
        assert_eq!(
            round_trip(&Failure::Blob(failure)),
            json!({"code": "blob", "problem": problem})
        );
    }
}

#[test]
fn an_upload_runs_start_chunks_finish() {
    let upload: UploadId = ID.parse().unwrap();
    let requests = [
        (
            UploadRequest::Start {
                workspace: workspace(),
                name: "notes.pdf".to_owned(),
                size: 4_096,
            },
            "start",
        ),
        (
            UploadRequest::Chunk {
                upload,
                offset: 0,
                bytes: "AAEC".to_owned(),
            },
            "chunk",
        ),
        (
            UploadRequest::Finish {
                upload,
                hash: hash(),
            },
            "finish",
        ),
        (UploadRequest::Abort { upload }, "abort"),
    ];
    for (request, name) in requests {
        let json = round_trip(&Request::Upload(request));
        assert_eq!(
            (&json["type"], &json["op"]),
            (&json!("upload"), &json!(name))
        );
    }
    assert_eq!(
        round_trip(&Response::UploadStarted(UploadStarted {
            upload,
            chunk: BLOB_CHUNK_MAX
        }))["type"],
        "upload_started"
    );
}

#[test]
fn a_refused_upload_carries_its_numbers() {
    assert_eq!(
        round_trip(&Failure::Upload(UploadFailure::TooLarge {
            max: 52_428_800
        })),
        json!({"code": "upload", "problem": "too_large", "max": 52_428_800})
    );
    assert_eq!(
        round_trip(&Failure::Upload(UploadFailure::OutOfOrder { expected: 8 }))["expected"],
        8
    );
    for failure in [
        UploadFailure::Unknown,
        UploadFailure::HashMismatch,
        UploadFailure::Disk,
    ] {
        round_trip(&Failure::Upload(failure));
    }
}

#[test]
fn an_uploaded_file_attaches_by_its_upload() {
    let source = AttachmentSource::Uploaded {
        upload: ID.parse().unwrap(),
        name: "notes.pdf".to_owned(),
    };

    assert_eq!(
        round_trip(&source),
        json!({"from": "uploaded", "upload": ID, "name": "notes.pdf"})
    );
}

#[test]
fn browsing_a_folder_asks_for_a_path_or_the_home_folder() {
    let home = round_trip(&Request::ListFolder {
        path: None,
        files: false,
    });
    assert_eq!(home["type"], "list_folder");
    round_trip(&Request::ListFolder {
        path: Some("/srv".into()),
        files: true,
    });
    let listing = FolderListing {
        path: "/srv".into(),
        parent: Some("/".into()),
        entries: vec![
            FolderEntry {
                name: "repos".to_owned(),
                kind: FolderEntryKind::Folder,
                hidden: false,
            },
            FolderEntry {
                name: ".profile".to_owned(),
                kind: FolderEntryKind::Link,
                hidden: true,
            },
        ],
    };
    assert_eq!(round_trip(&Response::Folder(listing))["type"], "folder");
    for failure in [
        FolderFailure::NotFound,
        FolderFailure::NotAFolder,
        FolderFailure::Denied,
    ] {
        assert_eq!(round_trip(&Failure::Folder(failure))["code"], "folder");
    }
}

#[test]
fn the_log_tail_says_where_it_came_from() {
    assert_eq!(
        round_trip(&Request::LogTail { lines: 200 }),
        json!({"type": "log_tail", "lines": 200})
    );
    assert_eq!(
        round_trip(&Response::LogTail {
            lines: vec!["INFO started".to_owned()],
            journal: true,
        }),
        json!({"type": "log_tail", "lines": ["INFO started"], "journal": true})
    );
}

#[test]
fn the_status_carries_the_environments_own_facts() {
    let status = DaemonStatus {
        product: Product::development(),
        version: "0.1.0".to_owned(),
        pid: 42,
        places: Places::under(std::path::Path::new("/tmp/ensemblr")),
        environment: ID.parse::<EnvironmentId>().unwrap(),
        machine: "bach".to_owned(),
        home: "/home/bach".into(),
        addresses: vec!["10.24.24.6".parse().unwrap(), "fd00::6".parse().unwrap()],
    };

    let json = round_trip(&status);

    assert_eq!(json["environment"], ID);
    assert_eq!(json["addresses"], json!(["10.24.24.6", "fd00::6"]));
}

#[test]
fn a_project_from_before_origins_reads_without_one() {
    let project: ProjectInfo = serde_json::from_value(json!({
        "id": ID, "name": "notes", "remote": null, "path": "/r/notes", "cloned": true,
    }))
    .unwrap();

    assert_eq!((project.origin, project.origin_url), (None, None));
}

#[test]
fn an_open_target_from_before_ssh_reads_as_local_only() {
    let target: OpenTarget = serde_json::from_value(json!({
        "id": "code.desktop", "name": "Code", "kind": "editor", "icon": null,
    }))
    .unwrap();

    assert!(!target.ssh);
}

#[test]
fn opening_a_remote_folder_names_the_host_and_the_path() {
    let request = SettingsRequest::OpenRemote {
        target: "code.desktop".to_owned(),
        remote: RemoteFolder {
            host: "bach.local".to_owned(),
            user: None,
            port: None,
            path: "/home/u/w".to_owned(),
        },
        launch: ensemblr_protocol::settings::LaunchEnv::default(),
    };

    let json = round_trip(&Request::Settings(request));

    assert_eq!(json["type"], "open_remote");
    assert_eq!(json["remote"]["host"], "bach.local");
}

#[test]
fn a_relayed_linear_sign_in_carries_the_apps_callback() {
    let relayed = IntegrationsRequest::LinearSignIn {
        relay: Some(LinearRelay {
            redirect_uri: "http://127.0.0.1:41783/callback".to_owned(),
            state: "abc".to_owned(),
        }),
    };
    let json = round_trip(&Request::Integrations(relayed));
    assert_eq!(json["integrations"], "linear_sign_in");
    assert_eq!(
        json["relay"]["redirect_uri"],
        "http://127.0.0.1:41783/callback"
    );
}

#[test]
fn a_sign_in_without_a_relay_reads_as_it_did_before() {
    let request: Request =
        serde_json::from_value(json!({"type": "integrations", "integrations": "linear_sign_in"}))
            .unwrap();

    assert_eq!(
        request,
        Request::Integrations(IntegrationsRequest::LinearSignIn { relay: None })
    );
}

#[test]
fn the_callback_and_the_finish_of_a_relayed_sign_in_read_back() {
    let callback: CallbackId = ID.parse().unwrap();
    let requests = [
        IntegrationsRequest::FinishLinearSignIn {
            attempt: ID.parse::<SignInId>().unwrap(),
            code: SecretValue::new("code".to_owned()),
            state: "abc".to_owned(),
        },
        IntegrationsRequest::BindLinearCallback,
        IntegrationsRequest::AwaitLinearCallback { callback },
        IntegrationsRequest::CancelLinearCallback { callback },
    ];
    for request in requests {
        round_trip(&Request::Integrations(request));
    }
    let bound = IntegrationsResponse::LinearCallbackBound {
        callback,
        redirect_uri: "http://127.0.0.1:41783/callback".to_owned(),
        state: "abc".to_owned(),
    };
    assert_eq!(
        round_trip(&Response::Integrations(bound))["integrations"],
        "linear_callback_bound"
    );
    let caught = IntegrationsResponse::LinearCallbackCaught {
        code: SecretValue::new("code".to_owned()),
    };
    assert_eq!(round_trip(&Response::Integrations(caught))["code"], "code");
}

#[test]
fn copying_a_sign_in_exports_it_then_imports_it() {
    let account: InfisicalAccountId = ID.parse().unwrap();
    let glab = SignInRef::Glab {
        host: "git.example.test".to_owned(),
    };
    for what in [SignInRef::Infisical { account }, SignInRef::Gh, glab] {
        let json = round_trip(&Request::Integrations(IntegrationsRequest::ExportSignIn {
            what,
        }));
        assert_eq!(json["integrations"], "export_sign_in");
    }
    round_trip(&Request::Integrations(IntegrationsRequest::ImportGhToken {
        token: SecretValue::new("gho_x".to_owned()),
    }));
    let json = round_trip(&Request::Integrations(
        IntegrationsRequest::ImportGlabToken {
            host: "gitlab.com".to_owned(),
            token: SecretValue::new("glpat-x".to_owned()),
        },
    ));
    assert_eq!(json["host"], "gitlab.com");
    let infisical = IntegrationsResponse::SignInExported(SignInExport::Infisical {
        label: "work".to_owned(),
        site_url: "https://app.infisical.com".to_owned(),
        client_id: "id".to_owned(),
        client_secret: SecretValue::new("secret".to_owned()),
    });
    let json = round_trip(&Response::Integrations(infisical));
    assert_eq!(json["integrations"], "sign_in_exported");
    assert_eq!(json["provider"], "infisical");
    assert_eq!(json["client_secret"], "secret");
    let gh = IntegrationsResponse::SignInExported(SignInExport::Gh {
        token: SecretValue::new("gho_x".to_owned()),
        from_environment: false,
    });
    let json = round_trip(&Response::Integrations(gh));
    assert_eq!(json["token"], "gho_x");
    assert!(json.get("from_environment").is_none(), "{json}");
    let glab = IntegrationsResponse::SignInExported(SignInExport::Glab {
        host: "gitlab.com".to_owned(),
        token: SecretValue::new("glpat-x".to_owned()),
        from_environment: true,
        oauth: true,
    });
    let json = round_trip(&Response::Integrations(glab));
    assert_eq!(
        (json["provider"].as_str(), json["oauth"].as_bool()),
        (Some("glab"), Some(true))
    );
}
