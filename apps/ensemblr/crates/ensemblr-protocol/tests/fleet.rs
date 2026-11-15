//! Phase 19 part D's wire tags (ADR 0195): the Fleet's requests, answers and
//! refusals, and the tunnel socket's two lines, read back as they were
//! written under the tags the clients and daemons of this version agree on.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::net::{IpAddr, SocketAddr};

use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::HostnameProblem;
use ensemblr_protocol::{
    Failure, FleetFailure, FleetList, FleetMember, FleetRequest, FleetResponse, FleetView, Listen,
    ListenSetting, MachineKey, Removal, Request, Response, TUNNEL_LINE_MAX, TUNNEL_MAGIC,
    TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line, tunnel_line,
};
use serde_json::{Value, json};

const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

fn round_trip<T>(value: &T) -> Value
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).unwrap();
    let back: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(&back, value);
    json
}

fn key(byte: u8) -> MachineKey {
    MachineKey([byte; 32])
}

fn member() -> FleetMember {
    FleetMember {
        key: key(1),
        environment: ID.parse::<EnvironmentId>().unwrap(),
        name: "ravel".to_owned(),
        added_by: key(2),
        revision: 3,
        addresses: vec!["192.168.1.20".parse::<IpAddr>().unwrap()],
        hostnames: vec!["ravel.local".to_owned()],
        port: 7363,
    }
}

fn list() -> FleetList {
    let mut list = FleetList::default();
    list.members.insert(key(1), member());
    list.removed.insert(
        key(9),
        Removal {
            key: key(9),
            removed_by: key(2),
        },
    );
    list
}

fn view() -> FleetView {
    FleetView {
        me: Some(member()),
        list: list(),
        listening: vec!["[::]:7363".parse::<SocketAddr>().unwrap()],
        setting: ListenSetting {
            mode: Listen::Addresses(vec!["10.0.0.4".parse().unwrap()]),
            port: Some(9000),
        },
        listen_problem: Some("address in use".to_owned()),
    }
}

#[test]
fn every_fleet_request_reads_back_under_its_op() {
    let requests = [
        (FleetRequest::View, "view"),
        (FleetRequest::Join, "join"),
        (FleetRequest::Merge { list: list() }, "merge"),
        (FleetRequest::Remove { key: key(9) }, "remove"),
        (
            FleetRequest::SetListen {
                setting: ListenSetting::default(),
            },
            "set_listen",
        ),
        (
            FleetRequest::SetHostnames {
                hostnames: vec!["ravel.local".to_owned()],
            },
            "set_hostnames",
        ),
    ];
    for (request, op) in requests {
        assert_eq!(round_trip(&request)["op"], op);
        let framed = round_trip(&Request::Fleet(request));
        assert_eq!(framed["type"], "fleet");
        assert_eq!(framed["op"], op);
    }
}

#[test]
fn a_key_is_hex_on_the_wire() {
    let json = round_trip(&FleetRequest::Remove { key: key(0xab) });

    assert_eq!(json["key"], "ab".repeat(32));
}

#[test]
fn every_fleet_answer_reads_back_under_its_name() {
    let joined = round_trip(&FleetResponse::Joined(member()));
    assert_eq!(joined["answer"], "joined");
    assert_eq!(joined["name"], "ravel");

    let seen = round_trip(&FleetResponse::View(view()));
    assert_eq!(seen["answer"], "view");
    assert_eq!(seen["listen_problem"], "address in use");

    let framed = round_trip(&Response::Fleet(FleetResponse::View(view())));
    assert_eq!(framed["type"], "fleet");
    assert_eq!(framed["answer"], "view");
}

#[test]
fn a_view_before_the_machine_joins_has_no_entry() {
    let view = FleetView {
        me: None,
        list: FleetList::default(),
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };

    assert_eq!(round_trip(&view)["me"], Value::Null);
}

#[test]
fn every_fleet_refusal_reads_back_under_its_problem() {
    let failures = [
        (FleetFailure::NotJoined, "not_joined"),
        (
            FleetFailure::Keyring {
                reason: "locked".to_owned(),
            },
            "keyring",
        ),
        (
            FleetFailure::BadHostname {
                host: "a b".to_owned(),
                reason: HostnameProblem::NotAHostname,
            },
            "bad_hostname",
        ),
        (
            FleetFailure::UnknownMember { key: key(5) },
            "unknown_member",
        ),
    ];
    for (failure, problem) in failures {
        assert_eq!(round_trip(&failure)["problem"], problem);
        let framed = round_trip(&Failure::Fleet(failure));
        assert_eq!(framed["code"], "fleet");
        assert_eq!(framed["problem"], problem);
    }
}

#[test]
fn the_tunnel_request_names_the_member_and_where_to_try() {
    let request = TunnelRequest::new(
        key(1),
        vec!["192.168.1.20:7363".parse().unwrap()],
        vec![("ravel.local".to_owned(), 7363)],
    );

    let json = round_trip(&request);

    assert_eq!(json["tunnel"], TUNNEL_MAGIC);
    assert_eq!(json["addresses"], json!(["192.168.1.20:7363"]));
    assert_eq!(json["hostnames"], json!([["ravel.local", 7363]]));
    assert!(request.is_tunnel());
}

#[test]
fn a_line_of_another_tunnel_version_is_not_this_one() {
    let mut request = TunnelRequest::new(key(1), Vec::new(), Vec::new());
    request.tunnel = "ensemblr-tunnel/2".to_owned();

    assert!(!request.is_tunnel());
}

#[test]
fn every_tunnel_answer_reads_back_under_its_name() {
    let open = round_trip(&TunnelAnswer::Open {
        via: "192.168.1.20:7363".to_owned(),
    });
    assert_eq!(open["answer"], "open");

    let failures = [
        (TunnelFailure::NotJoined, "not_joined"),
        (
            TunnelFailure::Unreachable {
                tried: vec!["192.168.1.20:7363".to_owned()],
            },
            "unreachable",
        ),
        (TunnelFailure::NotAdmitted, "not_admitted"),
        (
            TunnelFailure::FleetVersion { ours: 1, theirs: 2 },
            "fleet_version",
        ),
        (TunnelFailure::Timeout, "timeout"),
    ];
    for (failure, problem) in failures {
        let json = round_trip(&TunnelAnswer::Failed {
            failure: failure.clone(),
        });
        assert_eq!(json["answer"], "failed");
        assert_eq!(json["failure"]["problem"], problem);
        round_trip(&failure);
    }
}

#[test]
fn a_tunnel_line_is_one_line_of_json_and_reads_back() {
    let answer = TunnelAnswer::Failed {
        failure: TunnelFailure::NotAdmitted,
    };

    let line = tunnel_line(&answer).unwrap();

    assert_eq!(
        line.iter().position(|&byte| byte == b'\n'),
        Some(line.len() - 1)
    );
    assert!(line.len() < TUNNEL_LINE_MAX);
    assert_eq!(parse_tunnel_line::<TunnelAnswer>(&line).unwrap(), answer);
    assert_eq!(
        parse_tunnel_line::<TunnelAnswer>(&line[..line.len() - 1]).unwrap(),
        answer
    );
}

#[test]
fn a_line_that_isnt_json_of_the_type_is_refused() {
    assert!(parse_tunnel_line::<TunnelRequest>(b"GET / HTTP/1.1\r\n").is_err());
    assert!(parse_tunnel_line::<TunnelRequest>(b"{}\n").is_err());
}
