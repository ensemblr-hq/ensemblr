//! Phase 14, Builder A's helpers: a fake Infisical with a seeded project,
//! a fixture whose committed settings link it and name run scripts, the
//! integrations' requests through the daemon, and a capture of every log
//! line the daemon writes, which no secret may reach (the plan's test 21).
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ensemblr_client::Client;
use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::{InfisicalAccountId, LinearAccountId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_daemon::{Config, Daemon, IntegrationsConfig, StoreChoice};
use ensemblr_infisical::fake::{FakeInfisical, Project};
use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::{
    Failure, IntegrationsInfo, IntegrationsRequest, IntegrationsResponse, Request, Response,
    SecretValue, StartTerminal,
};

use crate::support::Fixture;
use crate::support::terminals::{eventually, start};

/// The fake's project.
pub(crate) const PROJECT: &str = "proj-web";

/// The Machine Identity the fake accepts first, and its client secret.
pub(crate) const CLIENT_ID: &str = "machine-one";
pub(crate) const CLIENT_SECRET: &str = "client-secret-one-0d2c";

/// The value the fake holds for `API_KEY` in `dev`.
pub(crate) const API_KEY: &str = "sk-live-api-key-7f3a91";

/// Every log line the daemon writes in this test process.
#[derive(Clone, Default)]
pub(crate) struct Logs(Arc<Mutex<Vec<u8>>>);

impl io::Write for Logs {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Logs {
    /// What was logged so far.
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    /// Fails the test if any of `secrets` was logged.
    pub(crate) fn assert_clean(&self, secrets: &[&str]) {
        let text = self.text();
        for secret in secrets {
            assert!(!text.contains(secret), "a log line holds a secret: {text}");
        }
    }
}

/// Captures every log line from here on, at every level: one capture per
/// test process, which nextest gives each test.
pub(crate) fn capture() -> Logs {
    static LOGS: OnceLock<Logs> = OnceLock::new();
    LOGS.get_or_init(|| {
        let logs = Logs::default();
        let writer = logs.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        logs
    })
    .clone()
}

/// Starts a daemon on `fixture` with `linear` as its Linear, cloud Kaneo and
/// secrets kept in memory, and connects a client that calls itself `name`.
pub(crate) async fn linear_daemon(
    fixture: &Fixture,
    linear: &FakeLinear,
    name: &str,
) -> (Daemon, Client) {
    let config = Config {
        integrations: IntegrationsConfig {
            kaneo: ensemblr_kaneo::Endpoints::cloud(),
            linear: Some(linear.endpoints()),
            secret_store: StoreChoice::Memory,
        },
        ..fixture.config()
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), name).await.unwrap();
    (daemon, client)
}

/// Signs `client` in to `organization` of the fake `linear`, playing the
/// browser, and returns the connected account.
pub(crate) async fn sign_in_linear(
    client: &Client,
    linear: &FakeLinear,
    organization: &str,
) -> LinearAccountId {
    linear.sign_in_to(organization);
    let started = client.linear_sign_in().await.unwrap();
    let (signed, browsed) = tokio::join!(
        client.await_linear_sign_in(started.attempt),
        linear.browse(&started.url)
    );
    assert_eq!(browsed, Ok(200));
    let account = signed.unwrap();
    assert_eq!(account.state, TrackerAccountState::Connected);
    account.id
}

/// A fake Infisical that knows [`CLIENT_ID`] and holds [`API_KEY`] in
/// [`PROJECT`]'s `dev` at `/`.
pub(crate) async fn infisical() -> FakeInfisical {
    let fake = FakeInfisical::start().await.unwrap();
    fake.identity(CLIENT_ID, CLIENT_SECRET);
    let project = Project {
        id: PROJECT.to_owned(),
        name: "Web".to_owned(),
        environments: vec!["dev".to_owned(), "prod".to_owned()],
    };
    fake.seed(
        project,
        "dev",
        "/",
        &[("API_KEY", API_KEY), ("REGION", "eu-west-2")],
    );
    fake
}

/// The committed `[infisical]` linking [`PROJECT`]'s `dev` at `site`.
pub(crate) fn link(site: &str) -> String {
    format!(
        "[infisical]\nproject_id = \"{PROJECT}\"\nenvironment = \"dev\"\nsite_url = \"{site}\"\n"
    )
}

/// Commits `more` (before `[scripts]`) and the default run script `dump`,
/// which writes `key=` and `API_KEY` (or `none`) to `out`, to the seed's
/// settings, and pushes them; the Project's checkout, where a Workspace's
/// `[infisical]` is read from (ADR 0175), gets the same file.
pub(crate) fn settings(fixture: &Fixture, more: &str, out: &Path) {
    fixture.write_settings(more);
    let path = fixture.seed.join(".ensemblr/settings.toml");
    let settings = fs::read_to_string(&path).unwrap();
    let run = format!(
        "[scripts.run.dump]\ncommand = \"echo key=${{API_KEY:-none}} > '{}'\"\ndefault = true\n",
        out.display()
    );
    fs::write(&path, format!("{settings}\n{run}")).unwrap();
    fixture.push_main("link Infisical");
    in_checkout(fixture, ".ensemblr/settings.toml");
}

/// Copies the seed's `file` into the Project's checkout.
pub(crate) fn in_checkout(fixture: &Fixture, file: &str) {
    let to = fixture.root.join(file);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::copy(fixture.seed.join(file), to).unwrap();
}

/// Answers a phase 14 request.
pub(crate) async fn integrations(
    daemon: &InProcess,
    request: IntegrationsRequest,
) -> Result<IntegrationsResponse, Failure> {
    match daemon.request(Request::Integrations(request)).await? {
        Response::Integrations(answer) => Ok(answer),
        Response::Done => Ok(IntegrationsResponse::Freshness {
            freshness: Vec::new(),
        }),
        other => panic!("an integrations request answered {other:?}"),
    }
}

/// Adds the Machine Identity `client_id` at `site`: its id.
pub(crate) async fn add_account(
    daemon: &InProcess,
    site: &str,
    client_id: &str,
    secret: &str,
    label: &str,
) -> InfisicalAccountId {
    let added = integrations(
        daemon,
        IntegrationsRequest::InfisicalAddAccount {
            label: Some(label.to_owned()),
            site_url: site.to_owned(),
            client_id: client_id.to_owned(),
            client_secret: SecretValue::new(secret.to_owned()),
        },
    )
    .await;
    let Ok(IntegrationsResponse::Info { info }) = added else {
        panic!("InfisicalAddAccount answered {added:?}");
    };
    account(&info, label)
}

/// The id of the Machine Identity labelled `label`.
pub(crate) fn account(info: &IntegrationsInfo, label: &str) -> InfisicalAccountId {
    info.infisical
        .iter()
        .find(|account| account.label == label)
        .expect("the Machine Identity")
        .id
}

/// Runs the run script `dump` in `workspace` and waits for what it wrote
/// to `out`.
pub(crate) async fn dumped(daemon: &InProcess, workspace: WorkspaceId, out: &PathBuf) -> String {
    let _gone = fs::remove_file(out);
    let run = StartTerminal::Run {
        script: None,
        restart: true,
    };
    start(daemon, workspace, run).await.unwrap();
    let mut text = String::new();
    eventually("the run script writes its file", || {
        text = fs::read_to_string(out).unwrap_or_default();
        std::future::ready(text.ends_with('\n'))
    })
    .await;
    text.trim_end().to_owned()
}
