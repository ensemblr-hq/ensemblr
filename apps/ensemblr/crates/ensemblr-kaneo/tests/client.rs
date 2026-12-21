#![cfg(feature = "fake")]
use ensemblr_kaneo::{
    Credential, KaneoError, Token, client,
    fake::{Failure, FakeKaneo},
    oauth, spec,
};
use serde_json::{Value, json};
use std::time::Duration;

/// Verifies rest credentials spec and rate limit.
#[tokio::test]
async fn rest_credentials_spec_and_rate_limit() {
    let fake = FakeKaneo::start().await.unwrap();
    fake.sign_in_to(json!({"id":"u"}));
    for c in [
        Credential::ApiKey(Token::new("secret-value".into())),
        Credential::Session(Token::new("secret-value".into())),
    ] {
        let a = client::get::<Value>(&fake.endpoints, &c, "/user/me", None)
            .await
            .unwrap();
        assert_eq!(a.data["id"], "u");
        assert!(a.quota.remaining.is_some());
    }
    let c = Credential::ApiKey(Token::new("secret-value".into()));
    let a = client::get::<Value>(&fake.endpoints, &c, "/openapi", None)
        .await
        .unwrap();
    spec::check(&a.data).unwrap();
    fake.drop_operation("GET", "/user/me");
    let a = client::get::<Value>(&fake.endpoints, &c, "/openapi", None)
        .await
        .unwrap();
    assert!(matches!(
        spec::check(&a.data),
        Err(KaneoError::SpecMismatch { .. })
    ));
    fake.fail(Failure::Unauthorized);
    assert!(matches!(
        client::get::<Value>(&fake.endpoints, &c, "/user/me", None).await,
        Err(KaneoError::Unauthorized)
    ));
    fake.heal();
    fake.fail(Failure::RateLimited);
    assert!(matches!(
        client::get::<Value>(&fake.endpoints, &c, "/user/me", None).await,
        Err(KaneoError::RateLimited {
            retry_after: Some(_)
        })
    ));
    fake.heal();
    fake.advance(Duration::from_secs(60));
    for _ in 0..100 {
        client::get::<Value>(&fake.endpoints, &c, "/user/me", None)
            .await
            .unwrap();
    }
    assert!(matches!(
        client::get::<Value>(&fake.endpoints, &c, "/user/me", None).await,
        Err(KaneoError::RateLimited { .. })
    ));
    assert!(!format!("{:?}", fake.requests()).contains("secret-value"));
}
/// Verifies oauth registration exchange callback and denial.
#[tokio::test]
async fn oauth_registration_exchange_callback_and_denial() {
    let fake = FakeKaneo::start().await.unwrap();
    let pair = ensemblr_kaneo::pkce::Pkce::new().unwrap();
    let callback = oauth::callback("state".into(), Duration::from_secs(10)).unwrap();
    let redirect = callback.redirect_uri();
    let registration = oauth::register(&fake.endpoints, &redirect).await.unwrap();
    let url = oauth::authorize_url(
        &fake.endpoints,
        &registration.client_id,
        &redirect,
        &pair.challenge,
        "state",
    );
    let back = fake.browse(&url).unwrap();
    tokio::task::spawn_blocking(move || {
        ureq::get(&back).call().unwrap();
    })
    .await
    .unwrap();
    let code = callback.code().await.unwrap();
    let session = oauth::exchange(
        &fake.endpoints,
        &registration.client_id,
        &code,
        &redirect,
        &pair.verifier,
    )
    .await
    .unwrap();
    assert_eq!(session.expires_in, 2_592_000);
    assert!(!format!("{session:?}").contains("fake-session"));
    let denied = oauth::callback("state".into(), Duration::from_secs(10)).unwrap();
    let back = format!("{}?state=state&error=access_denied", denied.redirect_uri());
    tokio::task::spawn_blocking(move || {
        ureq::get(&back).call().unwrap();
    })
    .await
    .unwrap();
    assert_eq!(
        denied.code().await.unwrap_err(),
        ensemblr_kaneo::callback::CallbackError::Denied
    );
}
/// Verifies callback timeout and cancel.
#[tokio::test(start_paused = true)]
async fn callback_timeout_and_cancel() {
    let callback = oauth::callback("state".into(), Duration::from_secs(10)).unwrap();
    tokio::time::advance(Duration::from_secs(11)).await;
    assert_eq!(
        callback.code().await.unwrap_err(),
        ensemblr_kaneo::callback::CallbackError::TimedOut
    );
    let callback = oauth::callback("state".into(), Duration::from_secs(10)).unwrap();
    let port = callback.port();
    drop(callback);
    tokio::task::yield_now().await;
    assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_ok());
}
/// Verifies native trust is explicit.
#[test]
fn native_trust_is_explicit() {
    assert!(matches!(
        client::config().tls_config().root_certs(),
        ureq::tls::RootCerts::Specific(_)
    ));
}
/// Verifies untrusted tls certificate is refused.
#[tokio::test]
async fn untrusted_tls_certificate_is_refused() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let cert = rustls::pki_types::CertificateDer::from(
            include_bytes!("fixtures/untrusted.der").to_vec(),
        );
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(
            include_bytes!("fixtures/test-key.der").to_vec(),
        );
        let config = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![cert], key.into())
            .unwrap();
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut connection = rustls::ServerConnection::new(std::sync::Arc::new(config)).unwrap();
        assert!(connection.complete_io(&mut socket).is_err());
    });
    let endpoints = ensemblr_kaneo::Endpoints::new(&format!("https://{address}"), None).unwrap();
    let result = client::request::<Value>(&endpoints, None, "GET", "/user/me", None).await;
    assert!(matches!(result, Err(KaneoError::Transport)));
    server.join().unwrap();
}
/// Verifies board pagination deferred description and ticket collision.
#[tokio::test]
async fn board_pagination_deferred_description_and_ticket_collision() {
    let fake = FakeKaneo::start().await.unwrap();
    let c = Credential::ApiKey(Token::new("key".into()));
    fake.set(
        "/column/p",
        json!([{"id":"col","slug":"to-do","name":"Todo","isFinal":false}]),
    );
    for (id, org) in [("a", "first"), ("b", "second")] {
        fake.set(&format!("/task/{id}"),json!({"id":id,"ticketId":"KAN-1","workspaceSlug":org,"projectId":"p","title":"Issue","status":"to-do","priority":"medium","description":"x".repeat(65*1024),"createdAt":"2026-01-01T00:00:00Z"}));
    }
    let page = client::get::<ensemblr_kaneo::model::BoardPage>(
        &fake.endpoints,
        &c,
        "/task/tasks/p?page=1&limit=1",
        None,
    )
    .await
    .unwrap()
    .data;
    assert_eq!(page.pagination.total_pages, 2.0);
    assert_eq!(page.data.columns[0].tasks.len(), 1);
    assert_eq!(
        page.data.columns[0].tasks[0].description_deferred,
        Some(true)
    );
    let second = client::get::<Value>(&fake.endpoints, &c, "/task/tasks/p?page=2&limit=1", None)
        .await
        .unwrap()
        .data;
    assert_eq!(second["data"]["columns"][0]["tasks"][0]["id"], "b");
    assert!(matches!(
        client::get::<Value>(&fake.endpoints, &c, "/task/by-ticket-id/KAN-1", None).await,
        Err(KaneoError::Http { status: 409 })
    ));
    let found = client::get::<Value>(
        &fake.endpoints,
        &c,
        "/task/by-ticket-id/KAN-1?workspaceSlug=second",
        None,
    )
    .await
    .unwrap()
    .data;
    assert_eq!(found["id"], "b");
}
