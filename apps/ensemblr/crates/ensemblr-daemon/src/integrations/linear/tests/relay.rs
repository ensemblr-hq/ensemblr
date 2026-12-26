//! A Linear sign-in relayed through the app (ADR 0193), played on one daemon
//! standing for both Environments: the app's own binds the callback, the
//! other starts its sign-in with that redirect and finishes it with the code
//! the callback caught.

use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest as R, IntegrationsResponse, LinearRelay,
    Response,
};

use super::{handle, org};
use crate::control::ops::workspace::tests::fixture::Fixture;

/// Different ports nothing holds now, for the callback ports of the daemon
/// signing in. Another test can take one before the daemon binds it, so
/// there are several: the daemon uses the first that's still free.
fn free_ports() -> Vec<u16> {
    let held: Vec<_> = (0..8)
        .map(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap())
        .collect();
    held.iter()
        .map(|listener| listener.local_addr().unwrap().port())
        .collect()
}

/// A fake Linear with one organization, and a daemon fixture that signs in
/// to it on one of [`free_ports`].
async fn world() -> (FakeLinear, Fixture) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(org("org-a", "Acme", "team-a", Vec::new()));
    let mut endpoints = fake.endpoints();
    endpoints.callback_ports = free_ports();
    let fixture = Fixture::with_config(|config| config.integrations.linear = Some(endpoints)).await;
    (fake, fixture)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relayed_sign_in_finishes_with_the_code_the_apps_callback_caught() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.sign_in_to("org-a");

    let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackBound {
        callback,
        redirect_uri,
        state,
    })) = handle(shared, R::BindLinearCallback).await
    else {
        panic!("no callback");
    };
    let relay = LinearRelay {
        redirect_uri,
        state: state.clone(),
    };
    let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { attempt, url })) =
        handle(shared, R::LinearSignIn { relay: Some(relay) }).await
    else {
        panic!("no sign-in");
    };
    let (caught, browsed) = tokio::join!(
        handle(shared, R::AwaitLinearCallback { callback }),
        fake.browse(&url)
    );
    assert_eq!(browsed, Ok(200));
    let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackCaught { code })) = caught
    else {
        panic!("{caught:?}");
    };

    let wrong = handle(
        shared,
        R::FinishLinearSignIn {
            attempt,
            code: ensemblr_protocol::SecretValue::new(code.expose().to_owned()),
            state: "not-the-state".to_owned(),
        },
    )
    .await;
    assert!(matches!(
        wrong,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearSignInDenied
        ))
    ));

    // A wrong state used the attempt up: it is not tried again.
    let again = handle(
        shared,
        R::FinishLinearSignIn {
            attempt,
            code,
            state,
        },
    )
    .await;
    assert!(matches!(
        again,
        Err(Failure::Integrations(
            IntegrationsFailure::UnknownSignIn { .. }
        ))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relayed_sign_in_with_the_right_state_keeps_the_account() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.sign_in_to("org-a");
    let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackBound {
        callback,
        redirect_uri,
        state,
    })) = handle(shared, R::BindLinearCallback).await
    else {
        panic!("no callback");
    };
    let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { attempt, url })) = handle(
        shared,
        R::LinearSignIn {
            relay: Some(LinearRelay {
                redirect_uri,
                state: state.clone(),
            }),
        },
    )
    .await
    else {
        panic!("no sign-in");
    };
    let (caught, _) = tokio::join!(
        handle(shared, R::AwaitLinearCallback { callback }),
        fake.browse(&url)
    );
    let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackCaught { code })) = caught
    else {
        panic!("{caught:?}");
    };

    let signed = handle(
        shared,
        R::FinishLinearSignIn {
            attempt,
            code,
            state,
        },
    )
    .await;

    let Ok(Response::Integrations(IntegrationsResponse::LinearSignedIn { account })) = signed
    else {
        panic!("{signed:?}");
    };
    assert_eq!(account.organization_name, "Acme");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_that_is_not_one_of_the_callback_ports_is_refused() {
    let (_fake, fixture) = world().await;
    let shared = &fixture.shared;

    for redirect_uri in [
        "http://127.0.0.1:1/callback".to_owned(),
        "https://evil.example/callback".to_owned(),
        "http://127.0.0.1:80/other".to_owned(),
    ] {
        let refused = handle(
            shared,
            R::LinearSignIn {
                relay: Some(LinearRelay {
                    redirect_uri,
                    state: "s".to_owned(),
                }),
            },
        )
        .await;
        assert!(
            matches!(refused, Err(Failure::InvalidRequest { .. })),
            "{refused:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_callback_that_is_canceled_frees_its_wait() {
    let (_fake, fixture) = world().await;
    let shared = &fixture.shared;
    let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackBound { callback, .. })) =
        handle(shared, R::BindLinearCallback).await
    else {
        panic!("no callback");
    };

    assert!(matches!(
        handle(shared, R::CancelLinearCallback { callback }).await,
        Ok(Response::Done)
    ));
    assert!(matches!(
        handle(shared, R::AwaitLinearCallback { callback }).await,
        Err(Failure::InvalidRequest { .. })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_canceled_relayed_sign_in_is_not_finished() {
    let (_fake, fixture) = world().await;
    let shared = &fixture.shared;
    let relay = LinearRelay {
        redirect_uri: format!(
            "http://127.0.0.1:{}/callback",
            shared
                .config
                .integrations
                .linear
                .as_ref()
                .unwrap()
                .callback_ports[0]
        ),
        state: "s".to_owned(),
    };
    let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { attempt, .. })) =
        handle(shared, R::LinearSignIn { relay: Some(relay) }).await
    else {
        panic!("no sign-in");
    };
    assert!(matches!(
        handle(shared, R::CancelLinearSignIn { attempt }).await,
        Ok(Response::Done)
    ));

    let finished = handle(
        shared,
        R::FinishLinearSignIn {
            attempt,
            code: ensemblr_protocol::SecretValue::new("code".to_owned()),
            state: "s".to_owned(),
        },
    )
    .await;

    assert!(
        matches!(
            finished,
            Err(Failure::Integrations(
                IntegrationsFailure::UnknownSignIn { .. }
            ))
        ),
        "{finished:?}"
    );
}

/// Each round can pick either ready side before the fix, so several rounds
/// make a fault that survives them all practically impossible.
#[tokio::test]
async fn a_canceled_sign_in_does_not_connect_with_a_ready_code() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.sign_in_to("org-a");
    for _ in 0..32 {
        let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { attempt, url })) =
            handle(shared, R::LinearSignIn { relay: None }).await
        else {
            panic!("no sign-in");
        };
        let mut waiting = std::pin::pin!(handle(shared, R::AwaitLinearSignIn { attempt }));
        assert!(poll_once(waiting.as_mut()).is_pending());
        assert_eq!(fake.browse(&url).await, Ok(200));
        assert!(matches!(
            handle(shared, R::CancelLinearSignIn { attempt }).await,
            Ok(Response::Done)
        ));
        let waited = waiting.await;
        assert!(
            matches!(
                waited,
                Err(Failure::Integrations(
                    IntegrationsFailure::LinearSignInCanceled
                ))
            ),
            "{waited:?}"
        );
    }
}

/// Each round can pick either ready side before the fix, as above.
#[tokio::test]
async fn a_canceled_callback_does_not_hand_over_a_ready_code() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.sign_in_to("org-a");
    for _ in 0..32 {
        let Ok(Response::Integrations(IntegrationsResponse::LinearCallbackBound {
            callback,
            redirect_uri,
            state,
        })) = handle(shared, R::BindLinearCallback).await
        else {
            panic!("no callback");
        };
        let relay = LinearRelay {
            redirect_uri,
            state,
        };
        let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { url, .. })) =
            handle(shared, R::LinearSignIn { relay: Some(relay) }).await
        else {
            panic!("no sign-in");
        };
        let mut waiting = std::pin::pin!(handle(shared, R::AwaitLinearCallback { callback }));
        assert!(poll_once(waiting.as_mut()).is_pending());
        assert_eq!(fake.browse(&url).await, Ok(200));
        assert!(matches!(
            handle(shared, R::CancelLinearCallback { callback }).await,
            Ok(Response::Done)
        ));
        let waited = waiting.await;
        assert!(
            matches!(
                waited,
                Err(Failure::Integrations(
                    IntegrationsFailure::LinearSignInCanceled
                ))
            ),
            "{waited:?}"
        );
    }
}

/// Polls `future` once, so it starts what it waits for.
fn poll_once<F: Future>(future: std::pin::Pin<&mut F>) -> std::task::Poll<F::Output> {
    future.poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
}
