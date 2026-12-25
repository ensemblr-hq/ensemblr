//! The client against the fake: login, projects, secrets, the v3 fallback,
//! refusals and the deadline.
#![cfg(feature = "fake")]

use std::time::{Duration, Instant};

use ensemblr_infisical::fake::{FakeInfisical, Project};
use ensemblr_infisical::{Client, Error, Scope};

const DEADLINE: Duration = Duration::from_secs(60);

async fn seeded() -> FakeInfisical {
    let fake = FakeInfisical::start()
        .await
        .unwrap_or_else(|error| panic!("fake Infisical starts: {error}"));
    fake.identity("id-1", "secret-1");
    let project = Project {
        id: "proj-1".to_owned(),
        name: "Web".to_owned(),
        environments: vec!["dev".to_owned(), "prod".to_owned()],
    };
    fake.seed(project, "dev", "/", &[("API_KEY", "dev-value")]);
    fake
}

fn scope() -> Scope {
    Scope {
        project_id: "proj-1".to_owned(),
        environment: "dev".to_owned(),
        path: "/".to_owned(),
        recursive: false,
    }
}

/// Runs `work` on the blocking pool, as the daemon does.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| panic!("blocking Infisical test task joins: {error}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_identity_logs_in_and_reads_projects_and_secrets() {
    let fake = seeded().await;
    let url = fake.url();
    let (projects, secrets) = blocking(move || {
        let client = Client::new(&url, DEADLINE).unwrap();
        let token = client.login("id-1", "secret-1").unwrap();
        (
            client.projects(&token).unwrap(),
            client.secrets(&token, &scope()).unwrap(),
        )
    })
    .await;

    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "Web");
    let slugs: Vec<&str> = projects[0]
        .environments
        .iter()
        .map(|env| env.slug.as_str())
        .collect();
    assert_eq!(slugs, ["dev", "prod"]);
    assert_eq!(secrets.values.len(), 1);
    assert_eq!(secrets.values[0].0, "API_KEY");
    assert_eq!(secrets.values[0].1.as_str(), Some("dev-value"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_instance_answers_through_v3_after_v4_404s() {
    let fake = seeded().await;
    fake.legacy();
    let url = fake.url();
    let secrets = blocking(move || {
        let client = Client::new(&url, DEADLINE).unwrap();
        let token = client.login("id-1", "secret-1").unwrap();
        client.secrets(&token, &scope()).unwrap()
    })
    .await;

    assert_eq!(secrets.values[0].1.as_str(), Some("dev-value"));
    assert_eq!(
        fake.requests()[1..],
        ["GET /api/v4/secrets", "GET /api/v3/secrets/raw"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_folder_imports_comes_back_from_v4_and_from_an_older_instance() {
    for legacy in [false, true] {
        let fake = seeded().await;
        fake.import(
            "proj-1",
            "dev",
            "/",
            &[("SHARED", "imported"), ("API_KEY", "x")],
        );
        if legacy {
            // v3 leaves imports out unless asked.
            fake.legacy();
        }
        let url = fake.url();
        let secrets = blocking(move || {
            let client = Client::new(&url, DEADLINE).unwrap();
            let token = client.login("id-1", "secret-1").unwrap();
            client.secrets(&token, &scope()).unwrap()
        })
        .await;

        let values: Vec<(&str, &str)> = secrets
            .values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap()))
            .collect();
        assert_eq!(
            values,
            [("API_KEY", "dev-value"), ("SHARED", "imported")],
            "legacy: {legacy}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_instance_lists_its_projects_through_the_workspace_route() {
    let fake = seeded().await;
    fake.legacy();
    let url = fake.url();
    let projects = blocking(move || {
        let client = Client::new(&url, DEADLINE).unwrap();
        let token = client.login("id-1", "secret-1").unwrap();
        client.projects(&token).unwrap()
    })
    .await;

    let names: Vec<&str> = projects
        .iter()
        .map(|project| project.name.as_str())
        .collect();
    assert_eq!(names, ["Web"]);
    assert_eq!(
        fake.requests()[1..],
        ["GET /api/v1/projects", "GET /api/v1/workspace"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn projects_that_hold_no_secrets_are_left_out() {
    let fake = seeded().await;
    let other = |id: &str| Project {
        id: id.to_owned(),
        name: id.to_owned(),
        environments: Vec::new(),
    };
    fake.other_kind(other("keys"), "kms");
    fake.other_kind(other("certs"), "cert-manager");
    let url = fake.url();
    let projects = blocking(move || {
        let client = Client::new(&url, DEADLINE).unwrap();
        let token = client.login("id-1", "secret-1").unwrap();
        client.projects(&token).unwrap()
    })
    .await;

    let ids: Vec<&str> = projects.iter().map(|project| project.id.as_str()).collect();
    assert_eq!(ids, ["proj-1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_identity_and_an_expired_token_are_unauthorized() {
    let fake = seeded().await;
    let url = fake.url();
    let refused = {
        let url = url.clone();
        blocking(move || {
            Client::new(&url, DEADLINE)
                .unwrap()
                .login("id-1", "wrong")
                .unwrap_err()
        })
        .await
    };
    assert_eq!(refused, Error::Unauthorized);

    let client = Client::new(&url, DEADLINE).unwrap();
    let (client, token) = blocking(move || {
        let token = client.login("id-1", "secret-1").unwrap();
        (client, token)
    })
    .await;
    fake.expire_tokens();
    let expired = blocking(move || client.secrets(&token, &scope()).unwrap_err()).await;
    assert_eq!(expired, Error::Unauthorized);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stalled_body_and_a_down_instance_are_unreachable_in_time() {
    let fake = seeded().await;
    let url = fake.url();
    let client = Client::new(&url, Duration::from_millis(700)).unwrap();
    let (client, token) = blocking(move || {
        let token = client.login("id-1", "secret-1").unwrap();
        (client, token)
    })
    .await;
    fake.stall_body();
    let started = Instant::now();
    let (client, token, stalled) = blocking(move || {
        let stalled = client.secrets(&token, &scope()).unwrap_err();
        (client, token, stalled)
    })
    .await;
    assert_eq!(stalled, Error::Unreachable);
    assert!(started.elapsed() < Duration::from_secs(5));

    fake.down();
    let down = blocking(move || client.secrets(&token, &scope()).unwrap_err()).await;
    assert_eq!(down, Error::Unreachable);
}

#[test]
fn no_error_or_token_shows_a_secret() {
    let token = ensemblr_infisical::AccessToken::new(
        ensemblr_secrets::Secret::from("tok-abcdef".to_owned()),
        Duration::from_secs(60),
    );
    assert!(!format!("{token:?}").contains("tok-abcdef"));
    assert!(!format!("{:?}", Error::Unauthorized).contains("tok"));
}
