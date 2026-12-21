//! Public request tests for local and relayed browser sign-in.
use super::*;

/// Starts a browser attempt against `fake`, returning its handle and browser URL.
async fn start(
    shared: &Arc<Shared>,
    fake: &FakeKaneo,
    relay: Option<ensemblr_protocol::KaneoRelay>,
) -> (SignInId, String) {
    match handle(
        shared,
        R::KaneoSignIn {
            address: fake.endpoints.web.clone(),
            api_address: None,
            relay,
        },
    )
    .await
    .unwrap()
    {
        Response::Integrations(IntegrationsResponse::SignInStarted { attempt, url }) => {
            (attempt, url)
        }
        other => panic!("unexpected {other:?}"),
    }
}

/// Drives the fake browser authorization at `url` through its loopback redirect.
async fn browse(url: String) {
    tokio::task::spawn_blocking(move || ureq::get(&url).call().unwrap())
        .await
        .unwrap();
}

/// Verifies browser success and both copied credential kinds retain identity and expiry.
#[tokio::test]
async fn browser_and_copy() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let (attempt, url) = start(shared, &fake, None).await;
    browse(url).await;
    let response = handle(shared, R::AwaitKaneoSignIn { attempt })
        .await
        .unwrap();
    let Response::Integrations(IntegrationsResponse::KaneoSignedIn { account }) = response else {
        panic!("missing account")
    };
    assert!(account.expires_at.is_some());
    for expected in [KaneoCredentialKind::Session, KaneoCredentialKind::ApiKey] {
        let id = if expected == KaneoCredentialKind::Session {
            account.id
        } else {
            connect(shared, &fake).await
        };
        let response = crate::integrations::handle(
            shared,
            R::ExportSignIn {
                what: ensemblr_protocol::SignInRef::Kaneo { account: id },
            },
        )
        .await
        .unwrap();
        let Response::Integrations(IntegrationsResponse::SignInExported(
            ensemblr_protocol::SignInExport::Kaneo {
                kind,
                expires_at,
                address,
                api_address,
                credential,
            },
        )) = response
        else {
            panic!("missing export")
        };
        assert_eq!(kind, expected);
        assert_eq!(expires_at.is_some(), kind == KaneoCredentialKind::Session);
        assert!(!format!("{credential:?}").contains(credential.expose()));
        handle(
            shared,
            R::KaneoConnect {
                address,
                api_address: Some(api_address),
                key: credential,
                kind,
                expires_at,
            },
        )
        .await
        .unwrap();
    }
    assert!(!logs.0.lock().unwrap().is_empty());
}

/// Verifies a remote attempt uses the local callback while exchange remains remote.
#[tokio::test]
async fn relayed_browser() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let local = Fixture::with_config(|_| {}).await;
    let remote = Fixture::with_config(|_| {}).await;
    let Response::Integrations(IntegrationsResponse::KaneoCallbackBound {
        callback,
        redirect_uri,
        state,
    }) = handle(&local.shared, R::BindKaneoCallback).await.unwrap()
    else {
        panic!("missing callback")
    };
    let (attempt, url) = start(
        &remote.shared,
        &fake,
        Some(ensemblr_protocol::KaneoRelay {
            redirect_uri,
            state: state.clone(),
        }),
    )
    .await;
    browse(url).await;
    let Response::Integrations(IntegrationsResponse::KaneoCallbackCaught { code }) =
        handle(&local.shared, R::AwaitKaneoCallback { callback })
            .await
            .unwrap()
    else {
        panic!("missing code")
    };
    assert!(matches!(
        handle(
            &remote.shared,
            R::FinishKaneoSignIn {
                attempt,
                code,
                state
            }
        )
        .await
        .unwrap(),
        Response::Integrations(IntegrationsResponse::KaneoSignedIn { .. })
    ));
    assert_eq!(
        accounts::all(&local.shared),
        Vec::<ensemblr_protocol::KaneoAccountInfo>::new()
    );
    assert!(!logs.0.lock().unwrap().is_empty());
}

/// Verifies cancellation of a waiting browser request releases its listener.
#[tokio::test]
async fn canceled_browser() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let (attempt, _) = start(&fixture.shared, &fake, None).await;
    let shared = Arc::clone(&fixture.shared);
    let waiting =
        tokio::spawn(async move { handle(&shared, R::AwaitKaneoSignIn { attempt }).await });
    tokio::task::yield_now().await;
    handle(&fixture.shared, R::CancelKaneoSignIn { attempt })
        .await
        .unwrap();
    assert!(waiting.await.unwrap().is_err());
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoSignInCanceled"));
}

/// Verifies the browser deadline with paused Tokio time and no real five-minute wait.
#[tokio::test]
async fn timed_out_browser() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let (attempt, _) = start(&fixture.shared, &fake, None).await;
    tokio::time::pause();
    tokio::time::advance(std::time::Duration::from_secs(301)).await;
    assert!(
        handle(&fixture.shared, R::AwaitKaneoSignIn { attempt })
            .await
            .is_err()
    );
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoSignInTimedOut"));
}

/// Verifies a browser denial is refused without installing an account.
#[tokio::test]
async fn denied_browser() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let (attempt, url) = start(&fixture.shared, &fake, None).await;
    let pairs: HashMap<_, _> = url::Url::parse(&url)
        .unwrap()
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    browse(format!(
        "{}?state={}&error=access_denied",
        pairs["redirect_uri"], pairs["state"]
    ))
    .await;
    assert!(
        handle(&fixture.shared, R::AwaitKaneoSignIn { attempt })
            .await
            .is_err()
    );
    assert_eq!(
        accounts::all(&fixture.shared),
        Vec::<ensemblr_protocol::KaneoAccountInfo>::new()
    );
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoSignInDenied"));
}

/// Captures tracing output in memory for credential disclosure checks.
#[derive(Clone, Default)]
struct Logs(Arc<std::sync::Mutex<Vec<u8>>>);
impl std::io::Write for Logs {
    /// Appends `bytes` to the captured log and returns their count.
    /// # Errors
    /// Returns no errors for the in-memory destination.
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    /// Completes an in-memory write.
    /// # Errors
    /// Returns no errors for the in-memory destination.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Drop for Logs {
    /// Checks captured logs contain no fixture credential on release.
    fn drop(&mut self) {
        let bytes = self.0.lock().unwrap();
        let logs = String::from_utf8_lossy(&bytes);
        for forbidden in ["fake-session", "fixture-value", "fake-code"] {
            assert!(
                !logs.contains(forbidden),
                "credential leaked into captured logs"
            );
        }
    }
}
/// Returns a tracing guard capturing this test's sign-in and copy logs.
fn capture() -> (tracing::subscriber::DefaultGuard, Logs) {
    let logs = Logs::default();
    let writer = logs.clone();
    let guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .without_time()
            .with_writer(move || writer.clone())
            .finish(),
    );
    (guard, logs)
}

/// Verifies an exhausted callback port set refuses before contacting the instance.
#[tokio::test]
async fn ports_busy() {
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    *crate::state::lock(&fixture.shared.integrations.kaneo.callback_ports) = Some(vec![]);
    assert!(
        handle(
            &fixture.shared,
            R::KaneoSignIn {
                address: fake.endpoints.web.clone(),
                api_address: None,
                relay: None
            }
        )
        .await
        .is_err()
    );
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoPortsBusy"));
}

/// Verifies an acknowledged cancellation wins when the browser code is also ready.
#[tokio::test]
async fn cancellation_wins_over_a_ready_browser_code() {
    use std::future::Future as _;
    let (_logs, logs) = capture();
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    for _ in 0..32 {
        let (attempt, url) = start(&fixture.shared, &fake, None).await;
        let waiting = handle(&fixture.shared, R::AwaitKaneoSignIn { attempt });
        tokio::pin!(waiting);
        assert!(
            waiting
                .as_mut()
                .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
                .is_pending()
        );
        browse(url).await;
        assert!(matches!(
            handle(&fixture.shared, R::CancelKaneoSignIn { attempt })
                .await
                .unwrap(),
            Response::Done
        ));
        assert!(waiting.await.is_err());
        assert_eq!(
            accounts::all(&fixture.shared),
            Vec::<ensemblr_protocol::KaneoAccountInfo>::new()
        );
    }
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoSignInCanceled"));
}

/// Verifies an acknowledged relay cancellation wins when its callback code is also ready.
#[tokio::test]
async fn cancellation_wins_over_a_ready_relay_code() {
    use std::future::Future as _;
    let (_logs, logs) = capture();
    let fixture = Fixture::with_config(|_| {}).await;
    for _ in 0..32 {
        let Response::Integrations(IntegrationsResponse::KaneoCallbackBound {
            callback,
            redirect_uri,
            state,
        }) = handle(&fixture.shared, R::BindKaneoCallback).await.unwrap()
        else {
            panic!("missing callback")
        };
        let waiting = handle(&fixture.shared, R::AwaitKaneoCallback { callback });
        tokio::pin!(waiting);
        assert!(
            waiting
                .as_mut()
                .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
                .is_pending()
        );
        browse(format!("{redirect_uri}?state={state}&code=fake-code")).await;
        assert!(matches!(
            handle(&fixture.shared, R::CancelKaneoCallback { callback })
                .await
                .unwrap(),
            Response::Done
        ));
        assert!(waiting.await.is_err());
    }
    assert!(String::from_utf8_lossy(&logs.0.lock().unwrap()).contains("KaneoSignInCanceled"));
}
