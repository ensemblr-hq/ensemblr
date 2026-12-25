//! What the members of a Fleet share, between daemons (phase 32, ADR 0259).
//! Every daemon listens on loopback at port 0 with its secrets in memory, and
//! Infisical and Kaneo are fakes. Nothing here reads the user's keyring,
//! folders or network.

mod linear;
mod whole_fleet;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::fleet::sync::{ItemKey, Stamp};
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_core::integrations::SecretScope;
use ensemblr_core::paths::Places;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_infisical::fake::FakeInfisical;
use ensemblr_kaneo::fake::FakeKaneo;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Failure, FleetItem, FleetRequest, ItemValue, NewWorkspace, Outcome,
    PROTOCOL_VERSION, Request, RequestId, SecretRow, SecretRowReach, SecretValue, ServerFrame,
    SourceRequest,
};
use ensemblr_secrets::{Store, StoreError};
use tempfile::TempDir;
use tokio::net::UnixStream;
use tokio::time::sleep;

use super::{forget, held, leftovers, me};
use crate::config::Config;
use crate::daemon::Daemon;
use crate::fleet::{gossip, requests, share_soon};
use crate::integrations::local::keys;
use crate::integrations::secrets::rows;
use crate::shared::Shared;
use crate::state::lock;

const CLIENT_ID: &str = "machine-one";
const CLIENT_SECRET: &str = "client-secret-one-0d2c";
const KANEO_KEY: &str = "kaneo-api-key-91b4e";
const ROW_VALUE: &str = "live-row-value-7f3a91";
const ORIGIN: &str = "git@github.com:acme/web.git";

/// A Machine: a daemon of its own and a client of its socket.
struct Node {
    daemon: Daemon,
    client: Client,
    places: Places,
    _top: TempDir,
}

impl Node {
    /// A daemon that hasn't joined, listening on loopback once it does.
    async fn start() -> Self {
        Self::configured(|_| {}).await
    }

    /// Starts a daemon after `configure` adjusts its isolated configuration.
    async fn configured(configure: impl FnOnce(&mut Config)) -> Self {
        let top = tempfile::tempdir().unwrap();
        let places = Places::under(&top.path().join("dirs"));
        let mut config = Config {
            harnesses: false,
            ..Config::new(places.clone()).without_file_watching()
        };
        configure(&mut config);
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "fleet-items-test")
            .await
            .unwrap();
        let node = Self {
            daemon,
            client,
            places,
            _top: top,
        };
        node.listen(Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]))
            .await;
        node
    }

    /// Sets where it listens.
    async fn listen(&self, mode: Listen) {
        let port = (mode != Listen::Off).then_some(0);
        self.client
            .fleet_set_listen(ListenSetting { mode, port })
            .await
            .unwrap();
    }

    /// Its daemon's state.
    fn shared(&self) -> &Arc<Shared> {
        self.daemon.shared()
    }

    /// Its Fleet key.
    fn key(&self) -> MachineKey {
        me(self.shared()).unwrap()
    }

    /// Sets the Secret row `name` of `scope` as a client does.
    async fn set(&self, scope: SecretScope, name: &str, value: &str) {
        self.client
            .set_secret_row(
                scope,
                name.to_owned(),
                SecretValue::new(value.to_owned()),
                None,
            )
            .await
            .unwrap();
    }

    /// The rows it lists for `scope`, by name.
    async fn rows(&self, scope: SecretScope) -> BTreeMap<String, SecretRow> {
        let rows = self.client.secret_rows(scope).await.unwrap();
        rows.into_iter()
            .map(|row| (row.name.clone(), row))
            .collect()
    }

    /// The value a process of `project` gets for `name`.
    async fn value(&self, project: Option<ProjectId>, name: &str) -> Option<String> {
        let shared = self.shared();
        let places = match project {
            Some(project) => rows::names_for_project(shared, project),
            None => rows::names_for_project(shared, ProjectId::from_uuid(uuid::Uuid::nil())),
        };
        let (place, _) = places.into_iter().find(|(_, held)| held == name)?;
        let value = shared
            .integrations
            .keyring
            .get(&place.key(name))
            .await
            .ok()??;
        value.as_str().map(str::to_owned)
    }

    /// Opens a new checkout as a Project, with `origin` when given one.
    async fn project(&self, origin: Option<&str>) -> (ProjectId, PathBuf) {
        let root = self.places.data_dir.join(uuid::Uuid::now_v7().to_string());
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "--quiet", "--initial-branch", "main"]);
        git(
            &root,
            &["commit", "--quiet", "--allow-empty", "-m", "start"],
        );
        if let Some(origin) = origin {
            git(&root, &["remote", "add", "origin", origin]);
        }
        (self.client.add_project(&root).await.unwrap().id, root)
    }

    /// Connects the fake Infisical's Machine Identity.
    async fn add_infisical(&self, fake: &FakeInfisical) {
        self.client
            .add_infisical_account(
                Some("Work".to_owned()),
                fake.url(),
                CLIENT_ID.to_owned(),
                SecretValue::new(CLIENT_SECRET.to_owned()),
            )
            .await
            .unwrap();
    }

    /// The client secret of its one Machine Identity, as its keyring holds it.
    async fn client_secret(&self) -> Option<String> {
        let account = self.client.infisical_accounts().await.unwrap().pop()?;
        let secret = self
            .shared()
            .integrations
            .keyring
            .get(&keys::infisical_client_secret(account.id))
            .await
            .unwrap()?;
        secret.as_str().map(str::to_owned)
    }

    /// How many stamps `fleet_items` holds.
    fn stamps(&self) -> u32 {
        self.shared()
            .state
            .store()
            .read(
                |sql| Ok(sql.query_row("SELECT count(*) FROM fleet_items", [], |row| row.get(0))?),
            )
            .unwrap()
    }

    /// Whether this Machine still has a list.
    async fn left(&self) -> bool {
        let view = self.client.fleet_view().await.unwrap();
        view.me.is_none() && view.list.members.is_empty()
    }
}

/// Runs git in `dir` with a fixed identity and no user configuration.
fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .envs([
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_SYSTEM", "/dev/null"),
            ("GIT_AUTHOR_NAME", "Test"),
            ("GIT_AUTHOR_EMAIL", "test@example.com"),
            ("GIT_COMMITTER_NAME", "Test"),
            ("GIT_COMMITTER_EMAIL", "test@example.com"),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Takes `items` in on `shared` as `me`, from nobody in particular.
async fn apply(
    shared: &Arc<Shared>,
    me: MachineKey,
    items: Vec<FleetItem>,
) -> super::take::TakenIn {
    super::take_in(shared, me, None, items).await.unwrap()
}

/// Raises on `shared`, as `me`, everything an exchange that left nothing out
/// would.
async fn raise(shared: &Arc<Shared>, me: MachineKey) {
    super::raise(shared, me, &BTreeSet::new()).await;
}

/// Everything `node` answers a member that holds nothing.
async fn everything(node: &Node) -> Vec<FleetItem> {
    let answer = super::answer(node.shared(), node.key(), None, vec![]).await;
    answer.unwrap().items
}

/// Stops a node's periodic gossip, leaving explicit exchanges available.
fn stop(node: &Node) {
    lock(&node.shared().fleet.tasks)[0].abort();
    node.shared().fleet.gossip.clear();
}

/// Both join and each takes the other's list, as an app does.
async fn pair(a: &Node, b: &Node) {
    a.client.fleet_join().await.unwrap();
    b.client.fleet_join().await.unwrap();
    let from_a = a.client.fleet_view().await.unwrap().list;
    let from_b = b.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(from_b).await.unwrap();
    b.client.fleet_merge(from_a).await.unwrap();
}

/// Polls `check` for up to 10 s.
async fn until<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let start = Instant::now();
    while !check().await {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        sleep(Duration::from_millis(50)).await;
    }
}

/// Waits until none of `nodes` has passed anything on for a while.
async fn quiet(nodes: &[&Node]) {
    let counts = || -> Vec<(u64, u64)> {
        nodes
            .iter()
            .map(|node| {
                let fleet = &node.shared().fleet;
                (fleet.passed_on(), fleet.values_sent())
            })
            .collect()
    };
    loop {
        let before = counts();
        sleep(Duration::from_millis(1500)).await;
        if counts() == before {
            return;
        }
    }
}

/// Two paired Machines, in step.
async fn paired() -> (Node, Node) {
    let (a, b) = (Node::start().await, Node::start().await);
    pair(&a, &b).await;
    quiet(&[&a, &b]).await;
    (a, b)
}

/// A fake Infisical that knows the Machine Identity.
async fn infisical() -> FakeInfisical {
    let fake = FakeInfisical::start().await.unwrap();
    fake.identity(CLIENT_ID, CLIENT_SECRET);
    fake
}

/// A fake Kaneo with one person in one organization.
async fn kaneo() -> FakeKaneo {
    let fake = FakeKaneo::start().await.unwrap();
    fake.sign_in_to(serde_json::json!({
        "id": "user", "name": "User", "email": "user@example.test", "image": null,
        "role": null, "managedProfileFields": []
    }));
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "org".into(),
        name: "Org".into(),
        slug: "org".into(),
        logo: None,
        description: None,
        created_at: "2026-01-01".into(),
        role: None,
    });
    fake
}

#[tokio::test(flavor = "multi_thread")]
async fn an_infisical_account_added_on_one_member_reaches_the_other() {
    let fake = infisical().await;
    let (a, b) = paired().await;

    a.add_infisical(&fake).await;

    until("B has the Machine Identity", || async {
        b.client_secret().await.as_deref() == Some(CLIENT_SECRET)
    })
    .await;
    let theirs = b.client.infisical_accounts().await.unwrap();
    assert_eq!(theirs[0].label, "Work");
    assert_eq!(
        theirs[0].checked_at, None,
        "it was stored without logging in"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_account_added_on_one_member_reaches_the_other() {
    let fake = kaneo().await;
    let (a, b) = paired().await;

    let account = a
        .client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new(KANEO_KEY.to_owned()),
        )
        .await
        .unwrap();

    until("B has the Kaneo account", || async {
        !b.client.integrations_info().await.unwrap().kaneo.is_empty()
    })
    .await;
    let theirs = b.client.integrations_info().await.unwrap().kaneo.remove(0);
    assert_eq!(theirs.address, account.address);
    assert_ne!(theirs.id, account.id, "each Machine keeps its own id");

    a.client.kaneo_sign_out(account.id).await.unwrap();
    until("B signed out", || async {
        b.client.integrations_info().await.unwrap().kaneo.is_empty()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_that_doesnt_listen_sends_and_receives_in_its_own_call() {
    let (a, b) = (Node::start().await, Node::start().await);
    b.listen(Listen::Off).await;
    a.set(SecretScope::App, "FROM_A", "a").await;
    b.set(SecretScope::App, "FROM_B", "b").await;

    pair(&a, &b).await;

    until("both have both rows", || async {
        a.value(None, "FROM_B").await.as_deref() == Some("b")
            && b.value(None, "FROM_A").await.as_deref() == Some("a")
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_third_machine_learns_through_the_one_member_it_reaches() {
    let (a, b, c) = (
        Node::start().await,
        Node::start().await,
        Node::start().await,
    );
    a.listen(Listen::Off).await;
    c.listen(Listen::Off).await;
    pair(&b, &a).await;
    pair(&b, &c).await;
    quiet(&[&a, &b, &c]).await;

    a.set(SecretScope::App, "FROM_A", "a").await;
    until("B has it", || async {
        b.value(None, "FROM_A").await.is_some()
    })
    .await;
    share_soon(c.shared());

    until("C has it", || async {
        c.value(None, "FROM_A").await.as_deref() == Some("a")
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_of_an_unknown_project_waits_and_applies_once_the_project_is_there() {
    let (a, b) = paired().await;
    let (project, _) = a.project(Some(ORIGIN)).await;

    a.set(SecretScope::Repository(project), "TOKEN", ROW_VALUE)
        .await;
    until("B holds the row", || async { b.stamps() == 1 }).await;
    let (theirs, _) = b.project(Some("https://github.com/Acme/Web")).await;

    assert_eq!(
        b.value(Some(theirs), "TOKEN").await.as_deref(),
        Some(ROW_VALUE)
    );
    let rows = b.rows(SecretScope::Repository(theirs)).await;
    assert_eq!(rows["TOKEN"].reach, SecretRowReach::Shared);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_project_leaves_its_shared_rows_on_every_member() {
    let (a, b) = paired().await;
    let (project, _) = a.project(Some(ORIGIN)).await;
    let (theirs, path) = b.project(Some(ORIGIN)).await;
    a.set(SecretScope::Repository(project), "TOKEN", ROW_VALUE)
        .await;
    until("B has the row", || async {
        b.value(Some(theirs), "TOKEN").await.is_some()
    })
    .await;

    b.client.remove_project(theirs).await.unwrap();
    b.rows(SecretScope::App).await;
    quiet(&[&a, &b]).await;

    let again = b.client.add_project(&path).await.unwrap().id;
    assert_eq!(
        b.value(Some(again), "TOKEN").await.as_deref(),
        Some(ROW_VALUE)
    );
    assert_eq!(
        a.value(Some(project), "TOKEN").await.as_deref(),
        Some(ROW_VALUE)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_without_an_origin_and_a_workspace_share_no_row() {
    let (a, b) = paired().await;
    let (lonely, _) = a.project(None).await;
    let changed = a
        .client
        .create_workspace(NewWorkspace {
            id: None,
            project: lonely,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap();
    let workspace: WorkspaceId = changed.summary.id;

    a.set(SecretScope::Repository(lonely), "LONELY", "l").await;
    a.set(SecretScope::Workspace(workspace), "HERE", "h").await;
    quiet(&[&a, &b]).await;

    let rows = a.rows(SecretScope::Repository(lonely)).await;
    assert_eq!(rows["LONELY"].reach, SecretRowReach::Alone);
    let rows = a.rows(SecretScope::Workspace(workspace)).await;
    assert_eq!(rows["HERE"].reach, SecretRowReach::Alone);
    assert_eq!((a.stamps(), b.stamps()), (0, 0));
    assert_eq!(a.shared().fleet.values_sent(), 0);
}

/// Forces both offers before A is marked, then finishes B's delayed Give.
#[tokio::test]
async fn concurrent_first_sync_keeps_both_differing_rows_marked() {
    let (a, b) = (Node::start().await, Node::start().await);
    a.set(SecretScope::App, "RACE", "a").await;
    b.set(SecretScope::App, "RACE", "b").await;
    pair(&a, &b).await;
    let (a_stamps, a_pending) = super::offer(a.shared(), a.key()).await.unwrap();
    let (b_stamps, b_pending) = super::offer(b.shared(), b.key()).await.unwrap();
    let from_b = super::answer(b.shared(), b.key(), None, a_stamps)
        .await
        .unwrap();
    let from_a = super::answer(a.shared(), a.key(), None, b_stamps)
        .await
        .unwrap();
    apply(a.shared(), a.key(), from_b.items).await;
    let give_a = super::give(a.shared(), a.key(), None, &from_b.want, a_pending)
        .await
        .unwrap();
    apply(b.shared(), b.key(), give_a.items).await;
    raise(b.shared(), b.key()).await;
    let give_b = super::give(b.shared(), b.key(), None, &from_a.want, b_pending)
        .await
        .unwrap();
    apply(a.shared(), a.key(), give_b.items).await;
    apply(b.shared(), b.key(), from_a.items).await;
    raise(a.shared(), a.key()).await;
    for node in [&a, &b] {
        assert!(matches!(
            node.rows(SecretScope::App).await["RACE"].reach,
            SecretRowReach::OnlyHere { .. }
        ));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn different_rows_from_before_the_first_sync_stay_and_are_marked() {
    let (a, b) = (Node::start().await, Node::start().await);
    a.set(SecretScope::App, "DIFFERENT", "of-a").await;
    b.set(SecretScope::App, "DIFFERENT", "of-b").await;
    a.set(SecretScope::App, "SAME", "one").await;
    b.set(SecretScope::App, "SAME", "one").await;

    pair(&a, &b).await;
    quiet(&[&a, &b]).await;

    for (node, value) in [(&a, "of-a"), (&b, "of-b")] {
        let rows = node.rows(SecretScope::App).await;
        assert!(
            matches!(rows["DIFFERENT"].reach, SecretRowReach::OnlyHere { .. }),
            "{:?}",
            rows["DIFFERENT"]
        );
        assert_eq!(rows["SAME"].reach, SecretRowReach::Shared);
        assert_eq!(node.value(None, "DIFFERENT").await.as_deref(), Some(value));
        assert_eq!(node.value(None, "SAME").await.as_deref(), Some("one"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_only_on_this_machine_is_never_sent_and_wins_over_the_fleets() {
    let (a, b) = paired().await;
    a.set(SecretScope::App, "TOKEN", "the-fleets").await;
    until("B has it", || async {
        b.value(None, "TOKEN").await.is_some()
    })
    .await;

    b.client
        .share_secret_row(SecretScope::App, "TOKEN".to_owned(), true)
        .await
        .unwrap();
    b.set(SecretScope::App, "TOKEN", "of-b").await;
    a.set(SecretScope::App, "TOKEN", "the-fleets-next").await;
    quiet(&[&a, &b]).await;

    assert_eq!(
        a.value(None, "TOKEN").await.as_deref(),
        Some("the-fleets-next")
    );
    assert_eq!(b.value(None, "TOKEN").await.as_deref(), Some("of-b"));
    let rows = b.rows(SecretScope::App).await;
    assert_eq!(
        rows["TOKEN"].reach,
        SecretRowReach::OnlyHere {
            covers_shared: true
        }
    );

    b.client
        .share_secret_row(SecretScope::App, "TOKEN".to_owned(), false)
        .await
        .unwrap();
    until("A takes what B shared", || async {
        a.value(None, "TOKEN").await.as_deref() == Some("of-b")
    })
    .await;

    a.client
        .delete_secret_row(SecretScope::App, "TOKEN".to_owned())
        .await
        .unwrap();
    until("B deletes it", || async {
        b.rows(SecretScope::App).await.is_empty()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_gets_shared_rows_below_the_machines_own_of_the_same_scope() {
    let (a, _b) = paired().await;
    let (project, _) = a.project(Some(ORIGIN)).await;
    for (scope, name) in [
        (SecretScope::App, "APP"),
        (SecretScope::Repository(project), "PROJECT"),
    ] {
        a.set(scope, name, "shared").await;
        assert_eq!(
            a.value(Some(project), name).await.as_deref(),
            Some("shared")
        );
        a.client
            .set_secret_row(
                scope,
                name.to_owned(),
                SecretValue::new("own".to_owned()),
                Some(true),
            )
            .await
            .unwrap();
        assert_eq!(a.value(Some(project), name).await.as_deref(), Some("own"));
    }
    a.set(SecretScope::App, "BOTH", "app").await;
    a.client
        .set_secret_row(
            SecretScope::App,
            "BOTH".to_owned(),
            SecretValue::new("own-app".to_owned()),
            Some(true),
        )
        .await
        .unwrap();
    a.set(SecretScope::Repository(project), "BOTH", "project")
        .await;
    assert_eq!(
        a.value(Some(project), "BOTH").await.as_deref(),
        Some("project")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnecting_on_one_member_disconnects_on_one_that_was_off() {
    let fake = infisical().await;
    let (a, b) = paired().await;
    a.add_infisical(&fake).await;
    until("B has it", || async { b.client_secret().await.is_some() }).await;
    b.listen(Listen::Off).await;
    quiet(&[&a, &b]).await;

    let account = a.client.infisical_accounts().await.unwrap()[0].id;
    a.client.remove_infisical_account(account).await.unwrap();
    share_soon(b.shared());

    until("B forgot it", || async {
        b.client.infisical_accounts().await.unwrap().is_empty()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_connected_again_after_a_disconnect_stays() {
    let fake = infisical().await;
    let (a, b) = paired().await;
    a.add_infisical(&fake).await;
    until("B has it", || async { b.client_secret().await.is_some() }).await;
    let account = a.client.infisical_accounts().await.unwrap()[0].id;
    a.client.remove_infisical_account(account).await.unwrap();
    until("B forgot it", || async {
        b.client.infisical_accounts().await.unwrap().is_empty()
    })
    .await;

    b.add_infisical(&fake).await;

    until("A has it again", || async {
        a.client_secret().await.is_some()
    })
    .await;
    quiet(&[&a, &b]).await;
    assert!(a.client_secret().await.is_some());
    assert!(b.client_secret().await.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_machine_gets_the_merge_and_no_items() {
    let (a, c) = paired().await;
    let sent = a.shared().fleet.values_sent();

    a.set(SecretScope::App, "LATE", ROW_VALUE).await;
    a.client.fleet_remove(c.key()).await.unwrap();

    until("C left", || c.left()).await;
    quiet(&[&a, &c]).await;
    assert_eq!(a.shared().fleet.values_sent(), sent);
    assert!(c.rows(SecretScope::App).await.is_empty());
}

/// Two paired Machines in step, each with the shared Machine Identity and a
/// shared row, and B with a row of its own besides.
async fn sharing() -> (Node, Node, FakeInfisical) {
    let fake = infisical().await;
    let (a, b) = paired().await;
    a.add_infisical(&fake).await;
    a.set(SecretScope::App, "SHARED", ROW_VALUE).await;
    until("B has both", || async {
        b.client_secret().await.is_some() && b.value(None, "SHARED").await.is_some()
    })
    .await;
    b.client
        .set_secret_row(
            SecretScope::App,
            "MINE".to_owned(),
            SecretValue::new("mine".to_owned()),
            Some(true),
        )
        .await
        .unwrap();
    quiet(&[&a, &b]).await;
    (a, b, fake)
}

/// The keyring keys under which `node` holds the shared values.
async fn shared_keys(node: &Node) -> [ensemblr_secrets::Key; 2] {
    let account = node.client.infisical_accounts().await.unwrap()[0].id;
    [
        keys::infisical_client_secret(account),
        keys::shared_app_row("SHARED"),
    ]
}

/// Whether the keyring of `node` still holds any of `keys`.
async fn holds_any(node: &Node, keys: &[ensemblr_secrets::Key]) -> bool {
    for key in keys {
        if node
            .shared()
            .integrations
            .keyring
            .get(key)
            .await
            .unwrap()
            .is_some()
        {
            return true;
        }
    }
    false
}

/// Asserts that `node` has no shared account or row, and still has its own.
async fn forgot_the_shared(node: &Node) {
    assert_eq!(node.client.infisical_accounts().await.unwrap(), []);
    let rows = node.rows(SecretScope::App).await;
    assert_eq!(rows.keys().collect::<Vec<_>>(), ["MINE"]);
    assert_eq!(node.value(None, "MINE").await.as_deref(), Some("mine"));
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_forgets_what_was_shared_and_keeps_what_was_not() {
    let (a, b, _fake) = sharing().await;
    let held = shared_keys(&b).await;

    a.client.fleet_remove(b.key()).await.unwrap();

    until("B left", || b.left()).await;
    forgot_the_shared(&b).await;
    assert!(!holds_any(&b, &held).await);
    assert_eq!(b.stamps(), 0);
    quiet(&[&a, &b]).await;
    assert!(a.client_secret().await.is_some(), "A keeps everything");
    assert_eq!(a.value(None, "SHARED").await.as_deref(), Some(ROW_VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_stops_halfway_through_leaving_has_no_shared_account_when_it_starts() {
    for steps in [1, 2] {
        let (a, b, _fake) = sharing().await;
        let held = shared_keys(&b).await;
        let shared = b.shared();
        let removed = ensemblr_fleet::remove(&shared.fleet.list(), b.key(), a.key());
        drop(forget(shared, &removed).await.unwrap());
        *lock(&shared.fleet.list) = removed;
        if steps == 2 {
            leftovers(shared).await;
        }
        forgot_the_shared(&b).await;
        assert_eq!(holds_any(&b, &held).await, steps == 1);

        requests::resume(shared).await;

        assert!(b.left().await, "after step {steps}");
        assert!(!holds_any(&b, &held).await);
        assert_eq!(b.stamps(), 0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_with_a_locked_keyring_finishes_when_it_answers() {
    let (a, b, _fake) = sharing().await;
    let held = shared_keys(&b).await;
    let keyring = b.shared().integrations.keyring.clone();
    let (store, _script) = keyring.lock_for_tests();

    a.client.fleet_remove(b.key()).await.unwrap();
    until("B left", || b.left()).await;
    assert!(b.stamps() > 0, "the stamps name what is left to delete");

    keyring.replace_for_tests(store);

    until("B deleted the values", || async {
        b.stamps() == 0 && !holds_any(&b, &held).await
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_keyring_refuses_the_exchange_and_shows_no_prompt() {
    let (a, b) = paired().await;
    let asked = gossip::ask_members(a.shared()).await;
    assert_eq!((asked.members, asked.completed.len()), (1, 1));
    let keyring = b.shared().integrations.keyring.clone();
    let (_store, script) = keyring.lock_for_tests();

    a.set(SecretScope::App, "TOKEN", ROW_VALUE).await;
    share_soon(b.shared());
    let asked = gossip::ask_members(a.shared()).await;
    assert_eq!((asked.members, asked.completed.len()), (1, 0));
    let asked = gossip::ask_members(b.shared()).await;
    assert_eq!((asked.members, asked.completed.len()), (1, 0));
    sleep(Duration::from_secs(1)).await;

    assert_eq!(b.stamps(), 0);
    assert_eq!(lock(&script).len(), 1, "the keyring was never opened");

    keyring.replace_for_tests(Store::memory_failing(StoreError::Locked));
    let asked = gossip::ask_members(a.shared()).await;
    assert_eq!(
        asked.completed.len(),
        0,
        "open and locked since refuses too"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn members_in_step_send_no_value() {
    let (a, b, _fake) = sharing().await;
    let sent = (
        a.shared().fleet.values_sent(),
        b.shared().fleet.values_sent(),
    );

    for node in [&a, &b] {
        let asked = gossip::ask_members(node.shared()).await;
        assert_eq!((asked.members, asked.completed.len()), (1, 1));
    }

    assert_eq!(
        sent,
        (
            a.shared().fleet.values_sent(),
            b.shared().fleet.values_sent()
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_local_socket_is_refused_an_exchange() {
    let node = Node::start().await;
    node.client.fleet_join().await.unwrap();
    let mut stream = UnixStream::connect(node.daemon.socket()).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "fleet-items-test".to_owned(),
        offer_cutover_review: false,
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(&mut stream).await.unwrap();
    assert!(matches!(reply, Some(HelloReply::Welcome { .. })));

    let requests = [
        FleetRequest::Exchange { stamps: Vec::new() },
        FleetRequest::Give {
            items: Vec::new(),
            left_out: Vec::new(),
        },
    ];
    for (id, request) in (1..).zip(requests) {
        let frame = ClientFrame {
            id: RequestId(id),
            request: Request::Fleet(request),
        };
        write_message(&mut stream, &frame).await.unwrap();
        let outcome = loop {
            match read_message::<ServerFrame, _>(&mut stream).await.unwrap() {
                Some(ServerFrame::Response { outcome, .. }) => break outcome,
                Some(_) => {}
                None => panic!("the daemon hung up"),
            }
        };
        assert!(
            matches!(outcome, Outcome::Err(Failure::Unsupported)),
            "{outcome:?}"
        );
    }
}

/// Every log line the daemons of this process write.
#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl io::Write for Logs {
    /// Keeps `bytes`.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    /// Nothing is held back.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Every byte of every file under `directory`.
fn bytes_under(directory: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            bytes.extend(bytes_under(&path));
        } else {
            bytes.extend(std::fs::read(&path).unwrap_or_default());
        }
    }
    bytes
}

#[tokio::test(flavor = "multi_thread")]
async fn no_secret_is_in_the_store_the_log_or_debug_output() {
    let logs = Logs::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();
    let (a, b, _fake) = sharing().await;
    let fake = kaneo().await;
    a.client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new(KANEO_KEY.to_owned()),
        )
        .await
        .unwrap();
    until("B has the Kaneo account", || async {
        !b.client.integrations_info().await.unwrap().kaneo.is_empty()
    })
    .await;

    let item = FleetItem {
        key: ItemKey::AppRow {
            name: "SHARED".to_owned(),
        },
        stamp: Stamp {
            revision: 1,
            deleted: false,
            renewal: 0,
            fresh: 0,
            by: a.key(),
        },
        value: Some(ItemValue::Row {
            value: SecretValue::new(ROW_VALUE.to_owned()),
            updated_at: String::new(),
        }),
    };
    let debug = format!(
        "{:?} {:?} {:?}",
        item,
        item.value,
        FleetRequest::Give {
            items: vec![item.clone()],
            left_out: Vec::new(),
        }
    );
    let holding = held(b.shared(), b.key()).unwrap();
    let written = [
        bytes_under(&a.places.data_dir),
        bytes_under(&b.places.data_dir),
        lock(&logs.0).clone(),
        debug.into_bytes(),
        format!("{holding:?}").into_bytes(),
    ]
    .concat();
    for secret in [ROW_VALUE, CLIENT_SECRET, KANEO_KEY] {
        let found = written
            .windows(secret.len())
            .any(|window| window == secret.as_bytes());
        assert!(!found, "{secret} was written");
    }
}

/// The ten-minute round fetches a change without a change wake. The final
/// millisecond crosses the timer wheel's rounding of the deadline.
#[tokio::test]
async fn the_ten_minute_round_exchanges_without_a_change_notification() {
    let (a, b) = paired().await;
    for node in [&a, &b] {
        lock(&node.shared().fleet.tasks)[0].abort();
        node.shared().fleet.gossip.clear();
    }
    b.set(SecretScope::App, "ROUND", "from-b").await;
    tokio::time::pause();
    let ready = Arc::new(tokio::sync::Notify::new());
    let started = Arc::clone(&ready);
    let shared = Arc::clone(a.shared());
    let task = tokio::spawn(async move {
        started.notify_one();
        gossip::run(shared).await;
    });
    ready.notified().await;
    tokio::time::advance(Duration::from_secs(599)).await;
    assert_eq!(a.shared().fleet.gossip.pending_len(), 0);
    tokio::time::advance(Duration::from_millis(1001)).await;
    for _ in 0..100 {
        if a.shared().fleet.gossip.pending_len() == 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(a.shared().fleet.gossip.pending_len(), 1);
    tokio::time::resume();
    until("the round fetches B's row", || async {
        a.value(None, "ROUND").await.as_deref() == Some("from-b")
    })
    .await;
    task.abort();
}

/// A received reconnect starts a new sync and a new credential's call budget.
#[tokio::test]
async fn a_received_kaneo_account_resets_sync_progress_and_call_budget() {
    use crate::integrations::kaneo;
    use ensemblr_kaneo::pacing::{Decision, Quota, Spender};
    let fake = kaneo().await;
    fake.without_rate_headers();
    fake.set("/project", serde_json::json!([]));
    let (a, b) = paired().await;
    let account = a
        .client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new(KANEO_KEY.into()),
        )
        .await
        .unwrap();
    until("B has Kaneo", || async {
        !kaneo::accounts::all(b.shared()).is_empty()
    })
    .await;
    let b_id = kaneo::accounts::all(b.shared())[0].id;
    b.client.refresh_trackers(false).await.unwrap();
    let before = kaneo::sync::mark(b.shared());
    assert!(before > 0, "the fixture completed its first full sync");
    let lane = kaneo::call::lane(b.shared(), b_id);
    lane.lock().await.observe(
        tokio::time::Instant::now(),
        Quota {
            limit: Some(100),
            remaining: Some(0),
            resets_in: Some(Duration::from_secs(60)),
        },
        None,
    );
    assert_ne!(
        lane.lock()
            .await
            .reserve(tokio::time::Instant::now(), Spender::User),
        Decision::Ready
    );
    let info = a
        .client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new(KANEO_KEY.into()),
        )
        .await
        .unwrap();
    assert_eq!(info.id, account.id);
    gossip::ask_members(a.shared()).await;
    assert_eq!(
        lane.lock()
            .await
            .reserve(tokio::time::Instant::now(), Spender::User),
        Decision::Ready
    );
    b.client.refresh_trackers(false).await.unwrap();
    assert!(
        kaneo::sync::mark(b.shared()) > before,
        "a received reconnect starts a full sync"
    );
}

/// Verifies missing row value is repaired by the next exchange.
#[tokio::test]
async fn missing_row_value_is_repaired_by_the_next_exchange() {
    let a = Node::start().await;
    a.client.fleet_join().await.unwrap();
    lock(&a.shared().fleet.tasks)[0].abort();
    a.set(SecretScope::App, "CRASHED", "old").await;
    let key = ItemKey::AppRow {
        name: "CRASHED".into(),
    };
    let (place, _) = rows::Place::shared(&key).unwrap();
    a.shared()
        .integrations
        .keyring
        .delete(&place.key("CRASHED"))
        .await
        .unwrap();
    let item = FleetItem {
        key: key.clone(),
        stamp: Stamp {
            revision: 3,
            deleted: true,
            renewal: 0,
            fresh: 0,
            by: a.key(),
        },
        value: None,
    };
    apply(a.shared(), a.key(), vec![item.clone()]).await;
    assert!(a.rows(SecretScope::App).await.is_empty());
    let next = FleetItem {
        stamp: Stamp {
            revision: 4,
            deleted: false,
            ..item.stamp
        },
        value: Some(ItemValue::Row {
            value: SecretValue::new("repaired".into()),
            updated_at: String::new(),
        }),
        ..item
    };
    apply(a.shared(), a.key(), vec![next]).await;
    assert_eq!(a.value(None, "CRASHED").await.as_deref(), Some("repaired"));
}

/// Verifies an undecodable account never becomes a deleted credential.
#[tokio::test]
async fn an_undecodable_account_never_becomes_a_deleted_credential() {
    let fake = kaneo().await;
    let a = Node::start().await;
    a.client.fleet_join().await.unwrap();
    lock(&a.shared().fleet.tasks)[0].abort();
    let account = a
        .client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new(KANEO_KEY.into()),
        )
        .await
        .unwrap();
    let key = crate::integrations::keyring::kaneo_key(account.id, &account.api_address);
    a.shared()
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE kaneo_accounts SET info = 'broken' WHERE id = ?1",
                [account.id.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    leftovers(a.shared()).await;
    assert!(
        a.shared()
            .integrations
            .keyring
            .get(&key)
            .await
            .unwrap()
            .is_some()
    );
    assert!(held(a.shared(), a.key()).is_err());
}

/// Verifies changing an offered unraised row beats the receivers revision one.
#[tokio::test]
async fn changing_an_offered_unraised_row_beats_the_receivers_revision_one() {
    let a = Node::start().await;
    a.set(SecretScope::App, "OFFERED", "old").await;
    a.client.fleet_join().await.unwrap();
    lock(&a.shared().fleet.tasks)[0].abort();
    a.client
        .delete_secret_row(SecretScope::App, "OFFERED".into())
        .await
        .unwrap();
    let key = ItemKey::AppRow {
        name: "OFFERED".into(),
    };
    let stamp = super::version(a.shared(), &key)
        .unwrap()
        .expect("an offered own row needs a tombstone");
    assert_eq!(stamp.revision, 2);
    assert!(stamp.deleted);
}

/// Verifies upkeep removes a moved rows source after a crash.
#[tokio::test]
async fn upkeep_removes_a_moved_rows_source_after_a_crash() {
    let a = Node::start().await;
    a.set(SecretScope::App, "MOVED", "value").await;
    a.client.fleet_join().await.unwrap();
    lock(&a.shared().fleet.tasks)[0].abort();
    raise(a.shared(), a.key()).await;
    let source = keys::secret_row(SecretScope::App, "MOVED");
    a.shared()
        .integrations
        .keyring
        .set(
            &source,
            "Secret",
            &ensemblr_secrets::Secret::from("value".to_owned()),
        )
        .await
        .unwrap();
    leftovers(a.shared()).await;
    assert!(
        a.shared()
            .integrations
            .keyring
            .get(&source)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(a.value(None, "MOVED").await.as_deref(), Some("value"));
}

/// Verifies process row snapshot waits until a move has finished.
#[tokio::test]
async fn process_row_snapshot_waits_until_a_move_has_finished() {
    let a = Node::start().await;
    a.set(SecretScope::App, "MOVING", "redact-me").await;
    let guard = a.shared().fleet.items.lock().await;
    let read = crate::integrations::secrets::for_project_process(
        a.shared(),
        ProjectId::from_uuid(uuid::Uuid::nil()),
        None,
    );
    tokio::pin!(read);
    std::future::poll_fn(|cx| {
        assert!(
            read.as_mut().poll(cx).is_pending(),
            "a process must wait for the row move"
        );
        std::task::Poll::Ready(())
    })
    .await;
    let destination = rows::Place::SharedApp;
    a.shared()
        .integrations
        .keyring
        .set(
            &destination.key("MOVING"),
            "Secret",
            &ensemblr_secrets::Secret::from("redact-me".to_owned()),
        )
        .await
        .unwrap();
    a.shared()
        .state
        .store()
        .local(|sql| {
            rows::upsert(sql, &destination, "MOVING", 9, "moved", false)?;
            rows::remove(sql, &rows::Place::Own(SecretScope::App), "MOVING")
        })
        .unwrap();
    a.shared()
        .integrations
        .keyring
        .delete(&keys::secret_row(SecretScope::App, "MOVING"))
        .await
        .unwrap();
    drop(guard);
    let layers = read.await;
    assert_eq!(layers.rows[0].0, "MOVING");
    assert_eq!(layers.rows[0].1.as_str(), Some("redact-me"));
}

/// Verifies a give waiting on items cannot apply after its sender is removed.
#[tokio::test]
async fn a_give_waiting_on_items_cannot_apply_after_its_sender_is_removed() {
    let (a, b) = paired().await;
    for node in [&a, &b] {
        lock(&node.shared().fleet.tasks)[0].abort();
    }
    let item = FleetItem {
        key: ItemKey::AppRow {
            name: "REMOVED".into(),
        },
        stamp: Stamp {
            revision: 1,
            deleted: false,
            renewal: 0,
            fresh: 0,
            by: b.key(),
        },
        value: Some(ItemValue::Row {
            value: SecretValue::new("removed-sender".into()),
            updated_at: String::new(),
        }),
    };
    let guard = a.shared().fleet.items.lock().await;
    let give = requests::from_member(
        a.shared(),
        b.key(),
        FleetRequest::Give {
            items: vec![item],
            left_out: Vec::new(),
        },
    );
    tokio::pin!(give);
    std::future::poll_fn(|cx| {
        assert!(give.as_mut().poll(cx).is_pending());
        std::task::Poll::Ready(())
    })
    .await;
    lock(&a.shared().fleet.list).members.remove(&b.key());
    drop(guard);
    assert!(give.await.is_err());
    assert!(a.rows(SecretScope::App).await.is_empty());
}

/// Verifies that changes to an offered identity outrank its promoted old version.
#[tokio::test]
async fn changing_or_disconnecting_an_unraised_account_takes_revision_two() {
    let fake = infisical().await;
    for deleted in [false, true] {
        let a = Node::start().await;
        a.add_infisical(&fake).await;
        let id = a.client.infisical_accounts().await.unwrap()[0].id;
        a.client.fleet_join().await.unwrap();
        lock(&a.shared().fleet.tasks)[0].abort();
        if deleted {
            a.client.remove_infisical_account(id).await.unwrap();
        } else {
            a.add_infisical(&fake).await;
        }
        let (stamps, _) = super::offer(a.shared(), a.key()).await.unwrap();
        assert_eq!(stamps.len(), 1);
        assert_eq!(stamps[0].1.revision, 2);
        assert_eq!(stamps[0].1.deleted, deleted);
    }
}

/// Verifies that a missing own value leaves no covering metadata after a received repair.
#[tokio::test]
async fn a_missing_unshared_row_value_takes_a_replacement_or_tombstone() {
    for deleted in [false, true] {
        let a = Node::start().await;
        a.set(SecretScope::App, "MISSING", "lost").await;
        a.shared()
            .integrations
            .keyring
            .delete(&keys::secret_row(SecretScope::App, "MISSING"))
            .await
            .unwrap();
        a.client.fleet_join().await.unwrap();
        lock(&a.shared().fleet.tasks)[0].abort();
        let item = FleetItem {
            key: ItemKey::AppRow {
                name: "MISSING".into(),
            },
            stamp: Stamp {
                revision: 3,
                deleted,
                renewal: 0,
                fresh: 0,
                by: a.key(),
            },
            value: (!deleted).then(|| ItemValue::Row {
                value: SecretValue::new("replacement".into()),
                updated_at: String::new(),
            }),
        };
        apply(a.shared(), a.key(), vec![item]).await;
        let layers = crate::integrations::secrets::for_project_process(
            a.shared(),
            ProjectId::from_uuid(uuid::Uuid::nil()),
            None,
        )
        .await;
        assert_eq!(layers.rows.len(), usize::from(!deleted));
        assert!(
            rows::all(a.shared())
                .unwrap()
                .iter()
                .all(|row| row.place != rows::Place::Own(SecretScope::App))
        );
    }
}
