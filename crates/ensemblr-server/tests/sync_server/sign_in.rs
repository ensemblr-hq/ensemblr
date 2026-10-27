//! Codes, sign-ups and sign-ins.

use std::time::Duration;

use serde_json::json;

use crate::support::{TestServer, machine};

const ADA: &str = "ada@example.com";

#[test]
fn signing_up_with_the_mailed_code_makes_the_account() {
    let server = TestServer::start();
    let sent = server.request_code("Ada@Example.com");
    assert_eq!(sent.status, 200, "{sent:?}");
    assert_eq!(
        sent.body,
        json!({ "new_account": true, "expires_in_seconds": 600 })
    );
    let mails = server.mailer.sent();
    assert_eq!(mails.len(), 1);
    assert_eq!(mails[0].to.as_str(), ADA);
    assert!(mails[0].text().contains("https://sync.example.com"));

    let signed_in = server.try_sign_in(ADA, &server.code_for(ADA), machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
    assert_eq!(signed_in.body["account"]["email"], ADA);
    let token = signed_in.body["token"].as_str().unwrap();
    assert_eq!(server.machine_ids(token), [machine(1).to_string()]);

    let again = server.request_code(ADA);
    assert_eq!(again.body["new_account"], false);
}

#[test]
fn the_server_says_what_it_is() {
    let server = TestServer::start();
    let info = server.get("/v1/server", None);
    assert_eq!(info.status, 200);
    assert_eq!(info.body["api"], 1);
    assert_eq!(info.body["version"], env!("CARGO_PKG_VERSION"));
    // It keeps each app's Machines apart (phase 16).
    assert_eq!(info.body["apps"], json!(["concierge", "ensemblr"]));
}

#[test]
fn an_address_outside_the_allowed_domains_is_refused() {
    let server = TestServer::start_with(|config| {
        config.accounts.allowed_domains = vec!["Example.com".to_owned()];
    });
    for email in ["ada@example.org", "ada@mail.example.com"] {
        let refused = server.request_code(email);
        assert_eq!(refused.status, 403, "{refused:?}");
        assert_eq!(refused.kind(), "domain_not_allowed");
        let sign_in = server.try_sign_in(email, "123456", machine(1));
        assert_eq!(sign_in.kind(), "domain_not_allowed");
    }
    assert_eq!(server.mailer.sent().len(), 0);
    assert_eq!(server.request_code(ADA).status, 200);
}

#[test]
fn closed_sign_ups_refuse_new_accounts_but_not_existing_ones() {
    let mut server = TestServer::start();
    server.sign_in(ADA, machine(1));
    server.restart_with(|config| config.accounts.sign_ups = false);

    let refused = server.request_code("bob@example.com");
    assert_eq!(refused.status, 403, "{refused:?}");
    assert_eq!(refused.kind(), "sign_ups_closed");
    let sign_in = server.try_sign_in("bob@example.com", "123456", machine(2));
    assert_eq!(sign_in.kind(), "sign_ups_closed");

    let sent = server.request_code(ADA);
    assert_eq!(sent.body["new_account"], false);
    let token = server.sign_in(ADA, machine(3));
    assert_eq!(server.machine_ids(&token).len(), 2);
}

#[test]
fn a_wrong_code_then_the_right_one_signs_in() {
    let server = TestServer::start();
    server.request_code(ADA);
    let code = server.code_for(ADA);
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let refused = server.try_sign_in(ADA, wrong, machine(1));
    assert_eq!(refused.status, 400, "{refused:?}");
    assert_eq!(refused.kind(), "wrong_code");
    let signed_in = server.try_sign_in(ADA, &code, machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
    let used_again = server.try_sign_in(ADA, &code, machine(2));
    assert_eq!(used_again.kind(), "code_expired", "a code works once");
}

#[test]
fn an_expired_code_is_refused() {
    let server = TestServer::start();
    server.request_code(ADA);
    let code = server.code_for(ADA);
    server.clock.advance(Duration::from_mins(10));
    let refused = server.try_sign_in(ADA, &code, machine(1));
    assert_eq!(refused.status, 400, "{refused:?}");
    assert_eq!(refused.kind(), "code_expired");
}

#[test]
fn a_new_code_replaces_the_one_before() {
    let server = TestServer::start();
    server.request_code(ADA);
    let first = server.code_for(ADA);
    server.request_code(ADA);
    let second = server.code_for(ADA);
    if first != second {
        assert_eq!(
            server.try_sign_in(ADA, &first, machine(1)).kind(),
            "wrong_code"
        );
    }
    assert_eq!(server.try_sign_in(ADA, &second, machine(1)).status, 200);
}

#[test]
fn five_wrong_tries_burn_the_code() {
    let server = TestServer::start();
    server.request_code(ADA);
    let code = server.code_for(ADA);
    let wrong = if code == "000000" { "000001" } else { "000000" };
    for _ in 0..5 {
        assert_eq!(
            server.try_sign_in(ADA, wrong, machine(1)).kind(),
            "wrong_code"
        );
    }
    let burned = server.try_sign_in(ADA, &code, machine(1));
    assert_eq!(burned.kind(), "code_expired", "{burned:?}");
}

#[test]
fn too_many_codes_for_one_address_are_rate_limited() {
    let server = TestServer::start();
    for _ in 0..5 {
        assert_eq!(server.request_code(ADA).status, 200);
    }
    let limited = server.request_code(ADA);
    assert_eq!(limited.status, 429, "{limited:?}");
    assert_eq!(limited.kind(), "rate_limited");
    let seconds = limited.body["retry_after_seconds"].as_u64().unwrap();
    assert!((1..=15 * 60).contains(&seconds), "{seconds}");
    assert_eq!(limited.retry_after, Some(seconds.to_string()));
    assert_eq!(server.mailer.sent().len(), 5);
}

#[test]
fn too_many_codes_from_one_ip_are_rate_limited() {
    let server = TestServer::start();
    for n in 0..20 {
        let email = format!("person{n}@example.com");
        let sent = server.post_from(
            "/v1/codes",
            &json!({ "email": email }),
            Some("198.51.100.7"),
        );
        assert_eq!(sent.status, 200, "{sent:?}");
    }
    let limited = server.post_from(
        "/v1/codes",
        &json!({ "email": "another@example.com" }),
        Some("198.51.100.7"),
    );
    assert_eq!(limited.status, 429, "{limited:?}");
    assert!(limited.retry_after.is_some());
    let elsewhere = server.post_from(
        "/v1/codes",
        &json!({ "email": "another@example.com" }),
        Some("203.0.113.5"),
    );
    assert_eq!(elsewhere.status, 200, "{elsewhere:?}");
}

#[test]
fn a_machine_id_already_signed_in_is_refused() {
    let server = TestServer::start();
    server.sign_in(ADA, machine(1));
    for email in [ADA, "bob@example.com"] {
        server.request_code(email);
        let refused = server.try_sign_in(email, &server.code_for(email), machine(1));
        assert_eq!(refused.status, 409, "{refused:?}");
        assert_eq!(refused.kind(), "machine_signed_in");
    }
}

#[test]
fn a_failed_send_answers_mail_failed() {
    let server = TestServer::start();
    server.mailer.set_failing(true);
    let failed = server.request_code(ADA);
    assert_eq!(failed.status, 502, "{failed:?}");
    assert_eq!(failed.kind(), "mail_failed");
    assert_eq!(server.mailer.sent().len(), 0);
    server.mailer.set_failing(false);
    assert_eq!(server.request_code(ADA).status, 200);
}

#[test]
fn a_malformed_request_is_invalid_and_says_why() {
    let server = TestServer::start();
    let not_json = server.post_text("/v1/codes", "{");
    assert_eq!(not_json.status, 400, "{not_json:?}");
    assert_eq!(not_json.kind(), "invalid_request");
    let not_an_address = server.post("/v1/codes", &json!({ "email": "ada" }));
    assert_eq!(not_an_address.kind(), "invalid_request");
    let message = not_an_address.body["message"].as_str().unwrap();
    assert!(message.contains("isn't an email address"), "{message}");

    server.request_code(ADA);
    let blank_name = server.post(
        "/v1/sign-in",
        &json!({
            "email": ADA,
            "code": server.code_for(ADA),
            "machine": machine(1).to_string(),
            "machine_name": "  ",
        }),
    );
    assert_eq!(blank_name.status, 400, "{blank_name:?}");
    assert_eq!(blank_name.kind(), "invalid_request");

    let too_big = server.post_text("/v1/codes", &" ".repeat(65 * 1024));
    assert_eq!(
        (too_big.status, too_big.kind()),
        (413, "too_large"),
        "{too_big:?}"
    );
}

#[test]
fn a_failed_send_leaves_no_code_waiting() {
    let server = TestServer::start();
    server.request_code(ADA);
    let earlier = server.code_for(ADA);
    server.mailer.set_failing(true);
    assert_eq!(server.request_code(ADA).kind(), "mail_failed");
    server.mailer.set_failing(false);
    let refused = server.try_sign_in(ADA, &earlier, machine(1));
    assert_eq!(refused.kind(), "code_expired", "{refused:?}");
}

#[test]
fn a_restart_retires_the_codes_waiting() {
    let mut server = TestServer::start();
    server.request_code(ADA);
    let code = server.code_for(ADA);
    server.restart_with(|_| {});
    let refused = server.try_sign_in(ADA, &code, machine(1));
    assert_eq!(refused.kind(), "wrong_code", "{refused:?}");
    server.request_code(ADA);
    let signed_in = server.try_sign_in(ADA, &server.code_for(ADA), machine(1));
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
}

#[test]
fn an_unknown_path_is_not_found() {
    let server = TestServer::start();
    let missing = server.get("/v2/server", None);
    assert_eq!(missing.status, 404);
    assert_eq!(missing.kind(), "not_found");
    let wrong_method = server.get("/v1/codes", None);
    assert_eq!(wrong_method.kind(), "not_found");
}
