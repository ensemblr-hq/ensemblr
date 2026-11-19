//! Rate limits on sign-ins, on IPv6 clients and on the whole server.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

use ensemblr_sync::wire::ErrorKind;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::support::{Answer, TestServer, machine};

const ADA: &str = "ada@example.com";

fn sign_in_from(server: &TestServer, email: &str, ip: &str) -> Answer {
    server.post_from(
        "/v1/sign-in",
        &json!({
            "email": email,
            "code": "123456",
            "machine": machine(1).to_string(),
            "machine_name": "workstation",
        }),
        Some(ip),
    )
}

fn code_from(server: &TestServer, email: &str, ip: &str) -> Answer {
    server.post_from("/v1/codes", &json!({ "email": email }), Some(ip))
}

/// Mails `email` a code asked for from `ip` and tries `tries` wrong codes
/// at it from `ip`.
fn wrong_tries_from(server: &TestServer, email: &str, ip: &str, tries: usize) -> Vec<String> {
    let sent = code_from(server, email, ip);
    assert_eq!(sent.status, 200, "{sent:?}");
    let code = server.code_for(email);
    let wrong = if code == "000000" { "111111" } else { "000000" };
    (0..tries)
        .map(|_| {
            let answer = server.post_from(
                "/v1/sign-in",
                &json!({
                    "email": email,
                    "code": wrong,
                    "machine": machine(1).to_string(),
                    "machine_name": "workstation",
                }),
                Some(ip),
            );
            answer.kind().to_owned()
        })
        .collect()
}

#[test]
fn too_many_wrong_codes_for_one_address_from_one_network_are_rate_limited() {
    let server = TestServer::start();
    for _ in 0..2 {
        let tried = wrong_tries_from(&server, ADA, "198.51.100.1", 5);
        assert!(tried.iter().all(|kind| kind == "wrong_code"), "{tried:?}");
    }
    let limited = sign_in_from(&server, ADA, "198.51.100.1");
    assert_eq!(limited.status, 429, "{limited:?}");
    assert_eq!(limited.kind(), "rate_limited");
    assert!(limited.retry_after.is_some());
    let other = sign_in_from(&server, "bob@example.com", "198.51.100.1");
    assert_eq!(other.kind(), "code_expired", "{other:?}");
}

#[test]
fn tries_with_no_code_waiting_never_hold_an_address() {
    let server = TestServer::start();
    for n in 0..20 {
        let tried = sign_in_from(&server, ADA, &format!("198.51.100.{n}"));
        assert_eq!(tried.kind(), "code_expired", "{tried:?}");
    }
    assert_eq!(code_from(&server, ADA, "203.0.113.9").status, 200);
    let right = server.code_for(ADA);
    let signed_in = server.try_sign_in(ADA, &right, machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

#[test]
fn bad_sign_ins_from_one_network_dont_stop_another_signing_in() {
    let server = TestServer::start();
    // The attacker burns two codes' worth of tries from IP A.
    for _ in 0..2 {
        let tried = wrong_tries_from(&server, ADA, "198.51.100.1", 5);
        assert!(tried.iter().all(|kind| kind == "wrong_code"), "{tried:?}");
    }
    assert_eq!(
        sign_in_from(&server, ADA, "198.51.100.1").status,
        429,
        "IP A is held"
    );
    // The owner, from IP B, asks for a code and uses it.
    assert_eq!(code_from(&server, ADA, "203.0.113.9").status, 200);
    let right = server.code_for(ADA);
    let signed_in = server.post_from(
        "/v1/sign-in",
        &json!({
            "email": ADA,
            "code": right,
            "machine": machine(2).to_string(),
            "machine_name": "laptop",
        }),
        Some("203.0.113.9"),
    );
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

#[test]
fn code_requests_from_one_network_dont_stop_another_getting_a_code() {
    let server = TestServer::start();
    for _ in 0..5 {
        assert_eq!(code_from(&server, ADA, "198.51.100.1").status, 200);
    }
    let held = code_from(&server, ADA, "198.51.100.1");
    assert_eq!(held.status, 429, "{held:?}");
    let sent = code_from(&server, ADA, "203.0.113.9");
    assert_eq!(sent.status, 200, "{sent:?}");
    let right = server.code_for(ADA);
    let signed_in = server.try_sign_in(ADA, &right, machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

#[test]
fn wrong_codes_from_many_networks_still_stop_at_the_addresses_own_ceiling() {
    let server = TestServer::start();
    // 100 wrong codes, each network keeping under its own 30 a day.
    for n in 0..20 {
        let tried = wrong_tries_from(&server, ADA, &format!("198.51.100.{n}"), 5);
        assert!(tried.iter().all(|kind| kind == "wrong_code"), "{tried:?}");
        server.clock.advance(Duration::from_mins(16));
    }
    assert_eq!(code_from(&server, ADA, "203.0.113.9").status, 200);
    let right = server.code_for(ADA);
    let held = server.try_sign_in(ADA, &right, machine(1));
    assert_eq!(held.status, 429, "{held:?}");
}

#[test]
fn too_many_sign_ins_from_one_ip_are_rate_limited() {
    let server = TestServer::start();
    let tried: Vec<String> = (0..30)
        .map(|n| sign_in_from(&server, &format!("person{n}@example.com"), "198.51.100.7"))
        .map(|answer| answer.kind().to_owned())
        .collect();
    assert!(tried.iter().all(|kind| kind == "code_expired"), "{tried:?}");
    let statuses = [
        sign_in_from(&server, "another@example.com", "198.51.100.7").status,
        sign_in_from(&server, "another@example.com", "203.0.113.5").status,
    ];
    assert_eq!(statuses, [429, 400], "the same address from another IP");
}

#[test]
fn an_ipv6_client_counts_as_its_64() {
    let server = TestServer::start();
    for n in 0..20 {
        let sent = code_from(
            &server,
            &format!("person{n}@example.com"),
            &format!("2001:db8:1:2::{n:x}"),
        );
        assert_eq!(sent.status, 200, "{sent:?}");
    }
    let limited = code_from(&server, "another@example.com", "2001:db8:1:2:ffff::1");
    assert_eq!(limited.status, 429, "{limited:?}");
    let next_network = code_from(&server, "another@example.com", "2001:db8:1:3::1");
    assert_eq!(next_network.status, 200, "{next_network:?}");
}

#[test]
fn the_whole_server_mails_at_most_200_codes_an_hour() {
    let server = TestServer::start();
    for n in 0..200 {
        let ip = format!("198.51.100.{}", n / 20);
        let sent = code_from(&server, &format!("person{n}@example.com"), &ip);
        assert_eq!(sent.status, 200, "{n}: {sent:?}");
    }
    let limited = code_from(&server, "another@example.com", "203.0.113.5");
    assert_eq!(limited.status, 429, "{limited:?}");
    assert_eq!(limited.kind(), "rate_limited");
    assert!(limited.body["retry_after_seconds"].as_u64().unwrap_or(0) > 0);
    assert_eq!(server.mailer.sent().len(), 200);
}

#[test]
fn the_servers_cap_is_configurable_and_its_refusals_dont_count_against_the_client() {
    let server = TestServer::start_with(|config| config.mail.max_codes_per_hour = 1);
    assert_eq!(code_from(&server, ADA, "198.51.100.7").status, 200);
    // Bob's per-address window holds 5 and would refuse the sixth for 15
    // minutes, had the cap's refusals counted against it. The clock stands
    // still, so each refusal names the cap's full hour.
    for _ in 0..8 {
        let refused = code_from(&server, "bob@example.com", "198.51.100.7");
        assert_eq!(refused.status, 429, "{refused:?}");
        assert_eq!(refused.body["retry_after_seconds"], 60 * 60, "{refused:?}");
    }
    assert_eq!(server.mailer.sent().len(), 1);
}

#[test]
fn a_refused_address_doesnt_fill_the_servers_cap() {
    let server = TestServer::start_with(|config| {
        config.accounts.allowed_domains = vec!["example.com".to_owned()];
    });
    for n in 0..210 {
        let ip = format!("198.51.100.{}", n / 20);
        let refused = code_from(&server, &format!("person{n}@example.org"), &ip);
        assert_eq!(refused.kind(), "domain_not_allowed", "{n}: {refused:?}");
    }
    let sent = code_from(&server, ADA, "203.0.113.5");
    assert_eq!(sent.status, 200, "{sent:?}");
    assert_eq!(sent.body["new_account"], Value::Bool(true));
}

#[test]
fn thirty_wrong_codes_for_one_address_in_a_day_hold_it_until_the_day_is_over() {
    let server = TestServer::start();
    // Six codes, five wrong tries each: the 15-minute windows empty between
    // them, so only the day's window fills.
    for _ in 0..6 {
        assert_eq!(server.request_code(ADA).status, 200);
        let wrong = if server.code_for(ADA) == "000000" {
            "111111"
        } else {
            "000000"
        };
        for _ in 0..5 {
            let tried = server.try_sign_in(ADA, wrong, machine(1));
            assert_eq!(tried.kind(), "wrong_code", "{tried:?}");
        }
        server.clock.advance(Duration::from_mins(16));
    }
    assert_eq!(server.request_code(ADA).status, 200);
    let right = server.code_for(ADA);
    let held = server.try_sign_in(ADA, &right, machine(1));
    assert_eq!(held.status, 429, "even the right code waits: {held:?}");
    assert!(held.retry_after.is_some());
    // Bob's address has its own day.
    assert_eq!(server.request_code("bob@example.com").status, 200);
    let bob = server.try_sign_in("bob@example.com", "000000", machine(2));
    assert_ne!(bob.status, 429, "{bob:?}");

    server.clock.advance(Duration::from_hours(24));
    assert_eq!(server.request_code(ADA).status, 200);
    let signed_in = server.try_sign_in(ADA, &server.code_for(ADA), machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

#[test]
fn a_right_code_or_an_expired_one_isnt_a_wrong_code() {
    let server = TestServer::start();
    // Forty sign-ins over the day, none of them a wrong code.
    for n in 0..40 {
        let tried = server.try_sign_in(ADA, "000000", machine(1));
        assert_eq!(tried.kind(), "code_expired", "{n}: {tried:?}");
        if n % 9 == 8 {
            server.clock.advance(Duration::from_mins(16));
        }
    }
    assert_eq!(server.request_code(ADA).status, 200);
    let signed_in = server.try_sign_in(ADA, &server.code_for(ADA), machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

/// The status of one request, sent as if a reverse proxy on loopback
/// forwarded it from `ip`, signed in with `token`. `testing.rs` has no GET
/// or PUT that names an IP, so this speaks HTTP itself.
#[expect(
    clippy::unwrap_used,
    reason = "a request that can't be sent should fail the test"
)]
fn status_of(
    server: &TestServer,
    (method, path): (&str, &str),
    token: &str,
    ip: &str,
    body: &str,
) -> u16 {
    let mut stream = TcpStream::connect(server.address()).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\
         X-Forwarded-For: {ip}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.split(' ').nth(1).unwrap().parse().unwrap()
}

#[test]
fn the_sixty_first_key_lookup_from_one_ip_is_rate_limited_and_another_ip_still_gets_through() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let path = format!("/v1/accounts/{}/key", Uuid::from_u128(9));
    for n in 0..60 {
        let status = status_of(&server, ("GET", &path), &token, "198.51.100.1", "");
        assert_eq!(status, 404, "lookup {n}");
    }
    assert_eq!(
        status_of(&server, ("GET", &path), &token, "198.51.100.1", ""),
        429
    );
    assert_eq!(
        status_of(&server, ("GET", &path), &token, "203.0.113.5", ""),
        404
    );
}

#[test]
fn finding_an_account_shares_the_code_window_of_its_ip() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let find = |ip| {
        status_of(
            &server,
            ("POST", "/v1/accounts/find"),
            &token,
            ip,
            r#"{"email":"bob@example.com"}"#,
        )
    };
    assert_eq!(find("198.51.100.1"), 404, "before any code was asked for");
    // The find above took one of the window's 20; 19 codes use the rest.
    for n in 0..19 {
        let sent = code_from(&server, &format!("person{n}@example.com"), "198.51.100.1");
        assert_eq!(sent.status, 200, "{sent:?}");
    }
    assert_eq!(find("198.51.100.1"), 429);
    assert_eq!(find("203.0.113.5"), 404, "another IP has its own window");
}

#[test]
fn the_eleventh_key_change_from_one_machine_is_rate_limited() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let other = server.sign_in(ADA, machine(2));
    let wrapped = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode([7u8; 60])
    };
    let body = format!(r#"{{"wrapped_key":"{wrapped}"}}"#);
    let change = |token: &str| {
        status_of(
            &server,
            ("PUT", "/v1/account/key"),
            token,
            "198.51.100.1",
            &body,
        )
    };
    for n in 0..10 {
        assert_eq!(change(&token), 204, "change {n}");
    }
    assert_eq!(change(&token), 429);
    assert_eq!(change(&other), 204, "another Machine has its own window");
}

#[test]
fn task_removals_from_two_machines_of_one_account_share_one_limit() {
    let server = TestServer::start();
    let (first, second) = (
        server.machine_token(ADA, machine(1)),
        server.machine_token(ADA, machine(2)),
    );
    for n in 0..600u128 {
        let token = if n % 2 == 0 { &first } else { &second };
        server
            .run(server.client().remove_task(token, Uuid::from_u128(n + 1)))
            .unwrap();
    }
    let refused = server
        .run(server.client().remove_task(&second, Uuid::from_u128(601)))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::RateLimited), "{refused}");
}

#[test]
fn removing_a_task_the_account_removed_already_costs_nothing_against_the_limit() {
    let server = TestServer::start();
    let token = server.machine_token(ADA, machine(1));
    let remove = |n: u128| server.run(server.client().remove_task(&token, Uuid::from_u128(n)));
    for n in 1..=600u128 {
        remove(n).unwrap();
    }
    // A move asking again from its first Task gets through the ones it did.
    for n in 1..=600u128 {
        remove(n).unwrap();
    }
    let refused = remove(601).unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::RateLimited), "{refused}");
}

#[test]
fn turn_claims_from_two_machines_of_one_account_share_one_limit() {
    let server = TestServer::start();
    let (first, second) = (
        server.machine_token(ADA, machine(1)),
        server.machine_token(ADA, machine(2)),
    );
    for n in 0..600u128 {
        let token = if n % 2 == 0 { &first } else { &second };
        server
            .run(server.client().claim_turn(token, Uuid::from_u128(n + 1)))
            .unwrap();
    }
    let refused = server
        .run(server.client().claim_turn(&second, Uuid::from_u128(601)))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::RateLimited), "{refused}");
}
