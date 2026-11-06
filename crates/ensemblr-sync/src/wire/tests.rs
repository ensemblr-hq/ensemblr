//! How the wire types read and write as JSON.

use ensemblr_base::{EmailAddress, MachineId, SignInCode};
use serde_json::json;

use ensemblr_base::AccountId;
use ensemblr_event::BlobHash;
use uuid::Uuid;

use super::{
    App, AppSignIn, BlobList, CodeRequest, ErrorBody, ErrorKind, EventBatch, EventsStored,
    FindAccount, Held, MachineInfo, MachineRef, MachineToken, NewAccountKeys, PullRequest, Pulled,
    Push, Removed, RunRequest, RunRequestId, RunRequestInfo, RunRequested, RunRequests,
    ScopeRemovals, SealedKeyFor, ServerInfo, SharedEvent, SignInRequest, TurnClaim, TurnInfo,
    TurnRelease, TurnRenewal, Turns, UnknownApp, WireEvent, blob_path, machine_path,
    run_request_path, task_blob_path, turn_path, typing_path,
};

const MACHINE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";
const TASK: &str = "00000000-0000-0000-0000-000000000001";
const AUTOMATION: &str = "00000000-0000-0000-0000-000000000002";
const REQUEST: &str = "00000000-0000-0000-0000-000000000003";
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn machine() -> MachineId {
    MACHINE.parse().unwrap()
}

fn task() -> Uuid {
    TASK.parse().unwrap()
}

fn turn() -> TurnInfo {
    TurnInfo {
        task: task(),
        machine: machine(),
        machine_name: "workstation".to_owned(),
        since: 1_700_000_000_000,
        email: None,
    }
}

fn request() -> RunRequestInfo {
    RunRequestInfo {
        id: REQUEST.parse().unwrap(),
        automation: AUTOMATION.parse().unwrap(),
        requested_by: MachineRef {
            id: machine(),
            name: "laptop".to_owned(),
        },
        requested_at: 1_700_000_000_001,
    }
}

/// `value` as JSON must be `expected`, and read back as `value`.
fn pins<T>(value: &T, expected: &serde_json::Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(&json, expected);
    assert_eq!(&serde_json::from_value::<T>(json).unwrap(), value);
}

#[test]
fn a_sign_in_goes_on_the_wire_as_plain_strings() {
    let request = SignInRequest {
        email: EmailAddress::parse("ada@example.com").unwrap(),
        code: SignInCode::parse("012345").unwrap(),
        machine: MACHINE.parse().unwrap(),
        machine_name: "workstation".to_owned(),
        new_account_keys: None,
    };
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(
        value,
        json!({
            "email": "ada@example.com",
            "code": "012345",
            "machine": MACHINE,
            "machine_name": "workstation",
        })
    );
    let back: SignInRequest = serde_json::from_value(value).unwrap();
    assert_eq!(back, request);
}

#[test]
fn an_address_that_isnt_one_is_refused_when_read() {
    let error = serde_json::from_value::<CodeRequest>(json!({ "email": "ada" })).unwrap_err();
    assert!(
        error.to_string().contains("isn't an email address"),
        "{error}"
    );
}

#[test]
fn a_kind_or_push_from_a_newer_server_still_reads() {
    let body: ErrorBody =
        serde_json::from_value(json!({ "kind": "account_frozen", "message": "Frozen." })).unwrap();
    assert_eq!(body.kind, ErrorKind::Unknown);
    assert_eq!(body.retry_after_seconds, None);
    let push: Push = serde_json::from_value(json!({ "type": "account_frozen" })).unwrap();
    assert_eq!(push, Push::Unknown);
    let signed_out: Push = serde_json::from_value(json!({ "type": "signed_out" })).unwrap();
    assert_eq!(signed_out, Push::SignedOut);
    // What this version added reads, and what a still newer one adds
    // doesn't.
    let events: Push = serde_json::from_value(json!({ "type": "events" })).unwrap();
    assert_eq!(events, Push::Events);
    let clock: ErrorBody =
        serde_json::from_value(json!({ "kind": "clock_ahead", "message": "Late." })).unwrap();
    assert_eq!(clock.kind, ErrorKind::ClockAhead);
    let newer: Push = serde_json::from_value(json!({ "type": "quota_changed" })).unwrap();
    assert_eq!(newer, Push::Unknown);
}

#[test]
fn each_kind_has_its_status() {
    assert_eq!(ErrorKind::RateLimited.status(), 429);
    assert_eq!(ErrorKind::MachineSignedIn.status(), 409);
    assert_eq!(ErrorKind::SignedOut.status(), 401);
}

#[test]
fn a_token_stays_out_of_debug_output() {
    let token = MachineToken::new("secret".to_owned());
    assert!(!format!("{token:?}").contains("secret"));
    assert_eq!(serde_json::to_value(&token).unwrap(), json!("secret"));
}

#[test]
fn the_servers_limit_on_a_file_is_optional() {
    let with: ServerInfo =
        serde_json::from_value(json!({ "api": 1, "version": "0.1.0", "max_file": 1024 })).unwrap();
    assert_eq!(with.max_file, Some(1024));
    let without: ServerInfo =
        serde_json::from_value(json!({ "api": 1, "version": "0.1.0" })).unwrap();
    assert_eq!(without.max_file, None);
    let json = serde_json::to_value(&without).unwrap();
    assert!(json.get("max_file").is_none(), "{json}");
}

#[test]
fn a_machine_has_its_own_path() {
    let machine: MachineId = MACHINE.parse().unwrap();
    assert_eq!(machine_path(machine), format!("/v1/machines/{MACHINE}"));
}

#[test]
fn each_new_kind_has_its_status() {
    assert_eq!(ErrorKind::ClockAhead.status(), 400);
    assert_eq!(ErrorKind::EventGap.status(), 409);
    assert_eq!(ErrorKind::EventConflict.status(), 409);
    assert_eq!(ErrorKind::TooLarge.status(), 413);
    assert_eq!(ErrorKind::EnvelopeTooLarge.status(), 413);
    assert_eq!(ErrorKind::AccountFull.status(), 507);
}

#[test]
fn the_pushes_about_turns_and_runs_go_on_the_wire_as_plain_strings() {
    pins(
        &Push::TurnStarted { turn: turn() },
        &json!({
            "type": "turn_started",
            "turn": {
                "task": TASK,
                "machine": MACHINE,
                "machine_name": "workstation",
                "since": 1_700_000_000_000_i64,
            },
        }),
    );
    pins(
        &Push::TurnEnded {
            task: task(),
            machine: machine(),
            cut_off: true,
        },
        &json!({ "type": "turn_ended", "task": TASK, "machine": MACHINE, "cut_off": true }),
    );
    pins(
        &Push::RunRequested { request: request() },
        &json!({
            "type": "run_requested",
            "request": {
                "id": REQUEST,
                "automation": AUTOMATION,
                "requested_by": { "id": MACHINE, "name": "laptop" },
                "requested_at": 1_700_000_000_001_i64,
            },
        }),
    );
}

fn envelope(sequence: u64) -> WireEvent {
    WireEvent {
        machine: machine(),
        sequence,
        hlc: 7,
        task: None,
        scope: None,
        key: "plain".to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: Vec::new(),
        blobs: Vec::new(),
        tombstone: false,
        moved_in: false,
        payload: "e30=".to_owned(),
    }
}

#[test]
fn an_event_goes_on_the_wire_as_an_envelope_and_an_opaque_payload() {
    let invited: AccountId = "00000000-0000-0000-0000-0000000000a1".parse().unwrap();
    let scope: Uuid = TASK.parse().unwrap();
    let event = WireEvent {
        task: Some(task()),
        scope: Some(scope),
        starts_task: true,
        invites: Some(invited),
        sealed: vec![SealedKeyFor {
            account: invited,
            epoch: 1,
            key: "c2VhbGVk".to_owned(),
        }],
        blobs: vec![ABC.parse().unwrap()],
        ..envelope(7)
    };

    pins(
        &EventBatch {
            events: vec![event],
        },
        &json!({
            "events": [{
                "machine": MACHINE,
                "sequence": 7,
                "hlc": 7,
                "task": TASK,
                "scope": TASK,
                "key": "plain",
                "starts_task": true,
                "invites": "00000000-0000-0000-0000-0000000000a1",
                "sealed": [{
                    "account": "00000000-0000-0000-0000-0000000000a1",
                    "epoch": 1,
                    "key": "c2VhbGVk",
                }],
                "blobs": [ABC],
                "payload": "e30=",
            }],
        }),
    );
    pins(&EventsStored { held: 7 }, &json!({ "held": 7 }));
}

#[test]
fn an_event_with_nothing_but_its_ids_reads_and_writes_without_the_rest() {
    let wire: WireEvent = serde_json::from_value(json!({
        "machine": MACHINE, "sequence": 1, "hlc": 7, "key": "plain", "payload": "e30=",
    }))
    .unwrap();

    assert_eq!(wire, envelope(1));
    let json = serde_json::to_value(&wire).unwrap();
    for absent in [
        "task",
        "scope",
        "starts_task",
        "invites",
        "removes",
        "sealed",
        "blobs",
        "tombstone",
    ] {
        assert!(json.get(absent).is_none(), "{absent} in {json}");
    }
}

#[test]
fn a_tombstone_says_so_beside_an_empty_payload() {
    let event = WireEvent {
        tombstone: true,
        payload: String::new(),
        ..envelope(2)
    };

    pins(
        &event,
        &json!({
            "machine": MACHINE, "sequence": 2, "hlc": 7, "key": "plain",
            "tombstone": true, "payload": "",
        }),
    );
}

#[test]
fn an_event_without_a_key_is_refused() {
    let read = serde_json::from_value::<WireEvent>(
        json!({ "machine": MACHINE, "sequence": 1, "hlc": 7, "payload": "" }),
    );

    assert!(read.is_err());
}

#[test]
fn an_account_keeps_its_keys_with_the_server_for_its_other_machines() {
    pins(
        &NewAccountKeys {
            wrapped_key: "d3JhcHBlZA==".to_owned(),
            public_key: "cHVibGlj".to_owned(),
        },
        &json!({ "wrapped_key": "d3JhcHBlZA==", "public_key": "cHVibGlj" }),
    );
    let scope: Uuid = TASK.parse().unwrap();
    pins(
        &ScopeRemovals {
            scopes: vec![scope],
        },
        &json!({ "scopes": [TASK] }),
    );
}

#[test]
fn a_pull_says_what_the_machine_holds_and_the_answer_says_whether_to_ask_again() {
    pins(
        &PullRequest {
            holds: vec![Held {
                machine: machine(),
                sequence: 12,
            }],
            shared_applied: None,
            removed_after: None,
        },
        &json!({ "holds": [{ "machine": MACHINE, "sequence": 12 }] }),
    );
    pins(
        &Pulled {
            events: Vec::new(),
            more: true,
            yours: 9,
            shared: Vec::new(),
            shared_through: None,
            removed: Vec::new(),
            removals: Vec::new(),
            removed_through: None,
        },
        &json!({ "events": [], "more": true, "yours": 9 }),
    );
}

#[test]
fn a_removal_says_how_far_it_reaches_once_the_thing_came_back_and_a_copy_says_it_moved_in() {
    let scope = task();
    pins(
        &Pulled {
            events: vec![WireEvent {
                moved_in: true,
                ..envelope(41)
            }],
            more: false,
            yours: 0,
            shared: Vec::new(),
            shared_through: None,
            removed: vec![scope, scope],
            removals: vec![
                Removed {
                    scope,
                    through: Some(vec![Held {
                        machine: machine(),
                        sequence: 3,
                    }]),
                },
                Removed {
                    scope,
                    through: None,
                },
            ],
            removed_through: Some(5),
        },
        &json!({
            "events": [{
                "machine": MACHINE,
                "sequence": 41,
                "hlc": 7,
                "key": "plain",
                "moved_in": true,
                "payload": "e30="
            }],
            "more": false,
            "yours": 0,
            "removed": [TASK, TASK],
            "removals": [
                { "scope": TASK, "through": [{ "machine": MACHINE, "sequence": 3 }] },
                { "scope": TASK }
            ],
            "removed_through": 5,
        }),
    );
}

#[test]
fn a_pull_carries_the_events_of_shared_tasks_with_their_account_and_a_cursor_to_send_back() {
    let account: AccountId = "00000000-0000-0000-0000-0000000000a1".parse().unwrap();
    let event = WireEvent {
        task: Some(task()),
        ..envelope(40)
    };
    pins(
        &PullRequest {
            holds: Vec::new(),
            shared_applied: Some(812),
            removed_after: None,
        },
        &json!({ "holds": [], "shared_applied": 812 }),
    );
    pins(
        &Pulled {
            events: Vec::new(),
            more: false,
            yours: 0,
            shared: vec![SharedEvent {
                event,
                account,
                email: EmailAddress::parse("bo@example.com").unwrap(),
            }],
            shared_through: Some(900),
            removed: Vec::new(),
            removals: Vec::new(),
            removed_through: None,
        },
        &json!({
            "events": [],
            "more": false,
            "yours": 0,
            "shared": [{
                "event": {
                    "machine": MACHINE,
                    "sequence": 40,
                    "hlc": 7,
                    "task": TASK,
                    "key": "plain",
                    "payload": "e30="
                },
                "account": "00000000-0000-0000-0000-0000000000a1",
                "email": "bo@example.com"
            }],
            "shared_through": 900
        }),
    );
}

#[test]
fn a_turn_in_a_shared_task_names_whose_it_is_and_one_without_reads_as_nobodys() {
    let mut shared = turn();
    shared.email = Some(EmailAddress::parse("bo@example.com").unwrap());
    let json = serde_json::to_value(&shared).unwrap();
    assert_eq!(json["email"], "bo@example.com");
    assert_eq!(serde_json::from_value::<TurnInfo>(json).unwrap(), shared);
    let without = serde_json::to_value(turn()).unwrap();
    assert!(without.get("email").is_none());
}

#[test]
fn typing_is_pushed_with_the_task_the_person_and_their_machine() {
    let push = Push::Typing {
        task: task(),
        email: EmailAddress::parse("bo@example.com").unwrap(),
        machine: machine(),
        typing: true,
    };
    pins(
        &push,
        &json!({
            "type": "typing",
            "task": TASK,
            "email": "bo@example.com",
            "machine": MACHINE,
            "typing": true
        }),
    );
    assert_eq!(typing_path(task()), format!("/v1/typing/{TASK}"));
    pins(
        &FindAccount {
            email: EmailAddress::parse("bo@example.com").unwrap(),
        },
        &json!({ "email": "bo@example.com" }),
    );
}

#[test]
fn blobs_go_by_their_hex_hash() {
    let hash: BlobHash = ABC.parse().unwrap();

    assert_eq!(blob_path(&hash), format!("/v1/blobs/{ABC}"));
    assert_eq!(
        task_blob_path(&hash, task()),
        format!("/v1/blobs/{ABC}?task={TASK}")
    );
    pins(
        &BlobList { hashes: vec![hash] },
        &json!({ "hashes": [ABC] }),
    );
    assert!(serde_json::from_value::<BlobList>(json!({ "hashes": ["abc"] })).is_err());
}

#[test]
fn turns_and_run_requests_have_their_own_paths() {
    assert_eq!(turn_path(task()), format!("/v1/turns/{TASK}"));
    let id: RunRequestId = REQUEST.parse().unwrap();
    assert_eq!(run_request_path(id), format!("/v1/runs/{REQUEST}"));
    assert_eq!(id.to_string(), REQUEST);
    assert!("nope".parse::<RunRequestId>().is_err());
}

#[test]
fn a_turn_claim_is_granted_or_taken() {
    pins(
        &TurnClaim::Granted {
            lease: 7,
            lease_seconds: 90,
            cut_off: None,
        },
        &json!({ "result": "granted", "lease": 7, "lease_seconds": 90 }),
    );
    pins(&TurnClaim::Lost, &json!({ "result": "lost" }));
    pins(&TurnRenewal { lease: 7 }, &json!({ "lease": 7 }));
    pins(&TurnRelease { lease: 7 }, &json!({ "lease": 7 }));
    pins(
        &TurnClaim::Granted {
            lease: 8,
            lease_seconds: 90,
            cut_off: Some(MachineRef {
                id: machine(),
                name: "laptop".to_owned(),
            }),
        },
        &json!({
            "result": "granted",
            "lease": 8,
            "lease_seconds": 90,
            "cut_off": { "id": MACHINE, "name": "laptop" },
        }),
    );
    pins(
        &TurnClaim::Taken { holder: turn() },
        &json!({
            "result": "taken",
            "holder": {
                "task": TASK,
                "machine": MACHINE,
                "machine_name": "workstation",
                "since": 1_700_000_000_000_i64,
            },
        }),
    );
    pins(
        &Turns {
            turns: vec![turn()],
        },
        &json!({
            "turns": [{
                "task": TASK,
                "machine": MACHINE,
                "machine_name": "workstation",
                "since": 1_700_000_000_000_i64,
            }],
        }),
    );
}

#[test]
fn run_requests_go_on_the_wire_as_plain_strings() {
    let automation: Uuid = AUTOMATION.parse().unwrap();
    pins(
        &RunRequest {
            automation,
            home: machine(),
        },
        &json!({ "automation": AUTOMATION, "home": MACHINE }),
    );
    pins(
        &RunRequested {
            id: REQUEST.parse().unwrap(),
        },
        &json!({ "id": REQUEST }),
    );
    pins(
        &RunRequests {
            requests: vec![request()],
        },
        &json!({
            "requests": [{
                "id": REQUEST,
                "automation": AUTOMATION,
                "requested_by": { "id": MACHINE, "name": "laptop" },
                "requested_at": 1_700_000_000_001_i64,
            }],
        }),
    );
}

fn sign_in() -> SignInRequest {
    SignInRequest {
        email: EmailAddress::parse("ada@example.com").unwrap(),
        code: SignInCode::parse("012345").unwrap(),
        machine: MACHINE.parse().unwrap(),
        machine_name: "workstation".to_owned(),
        new_account_keys: None,
    }
}

#[test]
fn a_concierge_sign_in_is_the_bytes_a_concierge_from_before_sends() {
    let before = r#"{"email":"ada@example.com","code":"012345","machine":"67e55044-10b1-426f-9247-bb680e5fe0c8","machine_name":"workstation"}"#;
    assert_eq!(serde_json::to_string(&sign_in()).unwrap(), before);
    let concierge = AppSignIn {
        request: sign_in(),
        app: App::Concierge,
    };
    assert_eq!(serde_json::to_string(&concierge).unwrap(), before);
    assert_eq!(
        serde_json::from_str::<AppSignIn>(before).unwrap(),
        concierge
    );
}

#[test]
fn an_ensemblr_sign_in_says_so_and_an_unknown_app_is_refused() {
    let ensemblr = AppSignIn {
        request: sign_in(),
        app: App::Ensemblr,
    };
    let json = serde_json::to_value(&ensemblr).unwrap();
    assert_eq!(json["app"], "ensemblr");
    assert_eq!(serde_json::from_value::<AppSignIn>(json).unwrap(), ensemblr);
    let mut zed = serde_json::to_value(sign_in()).unwrap();
    zed["app"] = json!("zed");
    assert!(serde_json::from_value::<AppSignIn>(zed).is_err());
    assert_eq!("ensemblr".parse::<App>(), Ok(App::Ensemblr));
    assert_eq!("zed".parse::<App>(), Err(UnknownApp("zed".to_owned())));
    for app in App::ALL {
        assert_eq!(app.as_str().parse::<App>(), Ok(app));
        assert_eq!(serde_json::to_value(app).unwrap(), json!(app.as_str()));
    }
}

#[test]
fn a_concierge_machine_and_a_server_that_names_no_apps_write_what_they_did_before() {
    let machine = MachineInfo {
        id: machine(),
        name: "workstation".to_owned(),
        signed_in: 1,
        last_seen: 2,
        app: App::Concierge,
    };
    assert_eq!(
        serde_json::to_string(&machine).unwrap(),
        r#"{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"workstation","signed_in":1,"last_seen":2}"#
    );
    pins(
        &MachineInfo {
            app: App::Ensemblr,
            ..machine
        },
        &json!({
            "id": MACHINE, "name": "workstation", "signed_in": 1, "last_seen": 2,
            "app": "ensemblr",
        }),
    );
    let old = ServerInfo {
        api: 1,
        version: "0.1.0".to_owned(),
        max_file: Some(1024),
        apps: Vec::new(),
        takes_back: false,
    };
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        r#"{"api":1,"version":"0.1.0","max_file":1024}"#
    );
    pins(
        &ServerInfo {
            apps: App::ALL.to_vec(),
            takes_back: true,
            ..old
        },
        &json!({
            "api": 1, "version": "0.1.0", "max_file": 1024,
            "apps": ["concierge", "ensemblr"], "takes_back": true,
        }),
    );
}
