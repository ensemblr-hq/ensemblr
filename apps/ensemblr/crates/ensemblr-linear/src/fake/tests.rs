//! The client against the fake: a whole sign-in, the refresh's rotation
//! and replay, GraphQL by operation, and uploads behind the token.

use std::time::Duration;

use serde_json::json;

use super::{CLIENT_ID, Failure, FakeLinear, Issue, Organization, Team};
use crate::callback::Callback;
use crate::model::{IssueDetail, Viewer};
use crate::oauth::{authorize_url, exchange, refresh};
use crate::pkce::Pkce;
use crate::{LinearError, Token, assets, client, queries};

fn acme() -> Organization {
    Organization {
        id: "org-acme".to_owned(),
        name: "Acme".to_owned(),
        url_key: "acme".to_owned(),
        viewer: ("user-ada".to_owned(), "Ada".to_owned()),
        teams: vec![Team {
            id: "team-eng".to_owned(),
            key: "ENG".to_owned(),
            name: "Engineering".to_owned(),
        }],
        issues: vec![Issue {
            id: "issue-1".to_owned(),
            identifier: "ENG-1".to_owned(),
            team_id: "team-eng".to_owned(),
            title: "First".to_owned(),
            state_type: "unstarted".to_owned(),
            state_name: None,
            project: None,
            priority: 2,
            updated_at: "2026-10-01T00:00:00.000Z".to_owned(),
        }],
    }
}

async fn signed_in(fake: &FakeLinear) -> crate::oauth::Tokens {
    let endpoints = fake.endpoints();
    let pkce = Pkce::new().unwrap();
    let callback = Callback::bind(&[0], "s".repeat(32), Duration::from_secs(30)).unwrap();
    let redirect = callback.redirect_uri();
    let url = authorize_url(
        &endpoints,
        CLIENT_ID,
        &redirect,
        &pkce.challenge,
        &"s".repeat(32),
    );
    assert_eq!(fake.browse(&url).await, Ok(200));
    let code = callback.code().await.unwrap();
    exchange(&endpoints, CLIENT_ID, &code, &redirect, &pkce.verifier)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_sign_in_through_the_fake_gives_tokens_that_read_the_viewer() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(acme());
    let tokens = signed_in(&fake).await;
    let viewer: Viewer = client::run(
        &fake.endpoints(),
        &tokens.access,
        queries::VIEWER,
        json!({}),
    )
    .await
    .unwrap();
    assert_eq!(viewer.organization.url_key, "acme");
    assert_eq!(viewer.viewer.name, "Ada");
    let detail: IssueDetail = client::run(
        &fake.endpoints(),
        &tokens.access,
        queries::ISSUE_DETAIL,
        json!({"id": "ENG-1"}),
    )
    .await
    .unwrap();
    assert_eq!(detail.issue.unwrap().state.name, "Todo");
    let missing = client::run::<IssueDetail>(
        &fake.endpoints(),
        &tokens.access,
        queries::ISSUE_DETAIL,
        json!({"id": "ENG-9"}),
    )
    .await;
    assert_eq!(missing, Err(LinearError::NotFound));
}

#[tokio::test]
async fn a_code_with_the_wrong_verifier_or_used_twice_is_refused() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(acme());
    let endpoints = fake.endpoints();
    let pkce = Pkce::new().unwrap();
    let callback = Callback::bind(&[0], "t".repeat(32), Duration::from_secs(30)).unwrap();
    let redirect = callback.redirect_uri();
    let url = authorize_url(
        &endpoints,
        CLIENT_ID,
        &redirect,
        &pkce.challenge,
        &"t".repeat(32),
    );
    fake.browse(&url).await.unwrap();
    let code = callback.code().await.unwrap();
    let wrong = exchange(&endpoints, CLIENT_ID, &code, &redirect, "another-verifier").await;
    assert_eq!(wrong.unwrap_err(), LinearError::InvalidGrant);
    exchange(&endpoints, CLIENT_ID, &code, &redirect, &pkce.verifier)
        .await
        .unwrap();
    assert_eq!(
        exchange(&endpoints, CLIENT_ID, &code, &redirect, &pkce.verifier,)
            .await
            .unwrap_err(),
        LinearError::InvalidGrant
    );
}

#[tokio::test]
async fn a_refresh_rotates_replays_for_thirty_minutes_then_is_refused() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(acme());
    let endpoints = fake.endpoints();
    let tokens = signed_in(&fake).await;
    let old = tokens.refresh.unwrap();
    let first = refresh(&endpoints, CLIENT_ID, &old).await.unwrap();
    assert_ne!(first.refresh.as_ref(), Some(&old));
    let replayed = refresh(&endpoints, CLIENT_ID, &old).await.unwrap();
    assert_eq!(replayed.access, first.access);
    assert_eq!(fake.refreshes(), 1);
    fake.advance(Duration::from_mins(31));
    assert_eq!(
        refresh(&endpoints, CLIENT_ID, &old).await.unwrap_err(),
        LinearError::InvalidGrant
    );
    let fresh = refresh(&endpoints, CLIENT_ID, first.refresh.as_ref().unwrap())
        .await
        .unwrap();
    fake.fail("org-acme", Failure::Auth);
    assert_eq!(
        refresh(&endpoints, CLIENT_ID, fresh.refresh.as_ref().unwrap())
            .await
            .unwrap_err(),
        LinearError::InvalidGrant
    );
}

#[tokio::test]
async fn the_knobs_fail_graphql_and_uploads_need_a_live_token() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(acme());
    let endpoints = fake.endpoints();
    let tokens = signed_in(&fake).await;
    fake.fail("org-acme", Failure::RateLimited { reset_at_ms: 1_234 });
    let limited =
        client::run::<Viewer>(&endpoints, &tokens.access, queries::VIEWER, json!({})).await;
    assert_eq!(
        limited.unwrap_err(),
        LinearError::RateLimited {
            reset_at_ms: Some(1_234)
        }
    );
    fake.fail("org-acme", Failure::Http500);
    let down = client::run::<Viewer>(&endpoints, &tokens.access, queries::VIEWER, json!({})).await;
    assert_eq!(down.unwrap_err(), LinearError::Http { status: 500 });
    fake.heal("org-acme");

    fake.upload("acme/shot.png", b"png".to_vec());
    let address = format!("http://{}/uploads/acme/shot.png?signature=s", fake.address);
    let image = assets::fetch(&endpoints, &tokens.access, &address)
        .await
        .unwrap();
    assert_eq!(image, b"png");
    let stranger = Token::new("nobody".to_owned());
    assert_eq!(
        assets::fetch(&endpoints, &stranger, &address).await,
        Err(LinearError::Authentication)
    );
    assert_eq!(
        assets::fetch(&endpoints, &tokens.access, "https://example.com/x.png").await,
        Err(LinearError::Forbidden)
    );
    let uploads: Vec<_> = fake
        .requests()
        .into_iter()
        .filter(|request| request.path.starts_with("/uploads/"))
        .collect();
    assert_eq!(uploads.len(), 2, "the stranger's host was never asked");
    assert!(
        uploads
            .iter()
            .all(|request| !request.path.contains("signature"))
    );
}
