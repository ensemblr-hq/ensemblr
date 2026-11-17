//! Searches, file lookups, per-message options and the check of the
//! installed `claude`.

use super::{FakeDaemon, MACHINE, task_id, within};
use concierge_client::{
    ClaudeCheck, ClaudeStatus, Client, ClientError, EntryId, FileMatch, Place, SearchHit,
    SetupCheck, SnippetPart,
};
use concierge_core::{Harness, MachineId, ThinkingLevel};
use concierge_protocol::{Request, Response};

#[tokio::test]
async fn a_search_returns_the_hits_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let hit = SearchHit {
        task: task_id(),
        entry: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 3,
        },
        at: 9,
        snippet: vec![SnippetPart::Match("invoice".to_owned())],
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let Request::Search { query, limit } = frame.request else {
            panic!("expected a search request, got {:?}", frame.request);
        };
        assert_eq!((query.as_str(), limit), ("invoice", 5));
        peer.respond(
            frame.id,
            Response::SearchResults {
                hits: vec![hit.clone()],
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.search("invoice", 5).await
    };

    let (_peer, hits) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(hits.unwrap(), vec![hit]);
}

#[tokio::test]
async fn find_files_returns_the_matches_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let found = FileMatch {
        path: "/home/me/Taxes/receipt.pdf".into(),
        place: Place::Folder,
        shown: "receipt.pdf".to_owned(),
        mention: "/home/me/Taxes/receipt.pdf".to_owned(),
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::FindFiles {
                task: task_id(),
                query: "rec".to_owned(),
                limit: 10,
            }
        );
        let files = vec![found.clone()];
        peer.respond(frame.id, Response::Files { files }).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.find_files(task_id(), "rec", 10).await
    };

    let (_peer, files) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(files.unwrap(), vec![found]);
}

#[tokio::test]
async fn a_harness_model_thinking_level_and_attachments_reach_the_daemon_as_asked() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut requests = Vec::new();
        for _ in 0..4 {
            let frame = peer.request().await;
            requests.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        (peer, requests)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.set_harness(task_id(), Harness::Codex).await.unwrap();
        client
            .set_model(task_id(), Some("opus".to_owned()))
            .await
            .unwrap();
        client
            .set_thinking_level(task_id(), Some(ThinkingLevel::Xhigh))
            .await
            .unwrap();
        client
            .send_message(task_id(), "File this", vec!["/home/me/a.pdf".into()])
            .await
            .unwrap();
    };

    let ((_peer, requests), ()) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        requests,
        [
            Request::SetHarness {
                task: task_id(),
                harness: Harness::Codex,
            },
            Request::SetModel {
                task: task_id(),
                model: Some("opus".to_owned()),
            },
            Request::SetThinkingLevel {
                task: task_id(),
                level: Some(ThinkingLevel::Xhigh),
            },
            Request::SendMessage {
                task: task_id(),
                text: "File this".to_owned(),
                attachments: vec!["/home/me/a.pdf".into()],
                without_unmapped: false,
            },
        ]
    );
}

#[tokio::test]
async fn a_setup_check_against_the_wrong_kind_of_answer_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::CheckSetup);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.check_setup().await
    };

    let (_peer, status) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(status, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn a_setup_check_returns_the_status_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::Setup {
                check: Box::new(SetupCheck {
                    claude: ClaudeCheck {
                        status: ClaudeStatus::LoggedOut,
                        program: Some("/usr/bin/claude".into()),
                        version: Some("2.1.296".to_owned()),
                        oldest_supported: "2.1.290".to_owned(),
                        outdated: false,
                        account: None,
                        sign_in: None,
                        fixes: concierge_client::Fixes::default(),
                        restarting: false,
                    },
                    harnesses: Vec::new(),
                }),
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.check_setup().await
    };

    let (_peer, check) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(check.unwrap().claude.status, ClaudeStatus::LoggedOut);
}
