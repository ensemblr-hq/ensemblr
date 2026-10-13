//! Rate limits on sign-ins, on IPv6 clients and on the whole server.

use serde_json::{Value, json};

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

#[test]
fn too_many_sign_ins_for_one_address_are_rate_limited() {
    let server = TestServer::start();
    for n in 0..10 {
        let tried = sign_in_from(&server, ADA, &format!("198.51.100.{n}"));
        assert_eq!(tried.kind(), "code_expired", "{tried:?}");
    }
    let limited = sign_in_from(&server, ADA, "198.51.100.200");
    assert_eq!(limited.status, 429, "{limited:?}");
    assert_eq!(limited.kind(), "rate_limited");
    assert!(limited.retry_after.is_some());
    let other = sign_in_from(&server, "bob@example.com", "198.51.100.200");
    assert_eq!(other.kind(), "code_expired", "{other:?}");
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
