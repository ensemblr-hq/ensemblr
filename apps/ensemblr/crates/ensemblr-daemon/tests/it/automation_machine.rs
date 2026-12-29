//! Which Machine of a Fleet runs automations (ADR 0276), over the real socket:
//! two daemons hold clones of one `origin` under different Project ids, both
//! with the same automation on, and only the selected one ever runs it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use crate::support::PATIENCE;
use crate::support::fleet::Node;
use ensemblr_client::{Client, ClientError};
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::{AutomationName, ProjectId};
use ensemblr_daemon::Config;
use ensemblr_protocol::{AutomationFailure, AutomationRunView, Failure};
use tokio::time::{Instant, sleep};

/// The time the test starts at, in milliseconds since the Unix epoch.
const T0: i64 = 1_000_000_000_000;

/// One minute, the automation's `every`.
const MINUTE: i64 = 60_000;

/// The environment every git here runs with.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// Runs `git args` in `folder`.
fn git(folder: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(folder)
        .envs(GIT_ENV)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// Makes the bare repository `origin.git` in `folder`, whose Base branch
/// declares `nightly`.
fn make_origin(folder: &Path) {
    git(
        folder,
        &["init", "--bare", "--quiet", "-b", "main", "origin.git"],
    );
    git(folder, &["init", "--quiet", "-b", "main", "seed"]);
    let seed = folder.join("seed");
    std::fs::create_dir(seed.join(".ensemblr")).unwrap();
    std::fs::write(
        seed.join(".ensemblr/settings.toml"),
        "[automations.nightly]\nevery = \"1m\"\ncommand = \"true\"\n",
    )
    .unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "--message", "first"]);
    git(&seed, &["push", "--quiet", "../origin.git", "main"]);
}

/// The automation both Machines have on.
fn nightly() -> AutomationName {
    AutomationName::new("nightly").unwrap()
}

/// A member of the Fleet with its own clone, and the clock its daemon reads.
struct Member {
    node: Node,
    project: ProjectId,
    clock: Arc<AtomicI64>,
}

impl Member {
    /// A daemon that joined a Fleet of its own and holds `clone`, a new clone
    /// of `folder`'s origin, with `nightly` on.
    async fn new(folder: &Path, clone: &str) -> Self {
        git(folder, &["clone", "--quiet", "origin.git", clone]);
        let node = Node::start_with(|config| Config {
            git_env: GIT_ENV
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value)))
                .collect(),
            ..config
        })
        .await;
        let clock = Arc::new(AtomicI64::new(T0));
        let read = Arc::clone(&clock);
        node.daemon
            .set_automation_clock(move || read.load(Ordering::SeqCst));
        let client = &node.client;
        let project = client.add_project(folder.join(clone)).await.unwrap().id;
        client.refresh_automations(project).await.unwrap();
        let shown = Shown::Command {
            command: "true".to_owned(),
        };
        client
            .enable_automation(project, nightly(), shown)
            .await
            .unwrap();
        client.fleet_join().await.unwrap();
        Self {
            node,
            project,
            clock,
        }
    }

    /// Its daemon's client.
    fn client(&self) -> &Client {
        &self.node.client
    }

    /// Its key.
    async fn key(&self) -> MachineKey {
        self.node.entry().await.key
    }

    /// Moves its clock to `now` and ticks, as an interval, a start or a wake
    /// that finds the automation due does.
    async fn tick(&self, now: i64) {
        self.clock.store(now, Ordering::SeqCst);
        self.node.daemon.tick_automations(now).await;
    }

    /// The newest run it has recorded, once that has ended.
    async fn latest(&self) -> Option<AutomationRunView> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let list = self.client().list_automations(self.project).await.unwrap();
            let latest = list.automations.into_iter().next().unwrap().latest;
            if latest.as_ref().is_none_or(|run| run.outcome.ended()) {
                return latest;
            }
            assert!(Instant::now() < deadline, "the run never ended");
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// Why Run now is refused here.
    async fn refused(&self) -> Held {
        let answer = self
            .client()
            .run_automation_now(self.project, nightly())
            .await;
        match answer.unwrap_err() {
            ClientError::Daemon(Failure::Automation(AutomationFailure::Held { held, .. })) => held,
            other => panic!("{other}"),
        }
    }

    /// Waits until it may start automations. Its clock is at [`T0`] then, when
    /// nothing is due, so asking the Fleet fires nothing yet.
    async fn may_start(&self) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            match self.client().automation_host().await.unwrap().held {
                None => return,
                Some(Held::Unasked) => self.tick(T0).await,
                Some(_) => sleep(Duration::from_millis(20)).await,
            }
            assert!(Instant::now() < deadline, "it never might start");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_selected_machine_runs_an_automation_both_have_on() {
    let folder = tempfile::tempdir().unwrap();
    make_origin(folder.path());
    let (a, b) = (
        Member::new(folder.path(), "a").await,
        Member::new(folder.path(), "b").await,
    );
    assert_ne!(a.project, b.project);
    let list = b.client().fleet_view().await.unwrap().list;
    let list = a.client().fleet_merge(list).await.unwrap().list;
    b.client().fleet_merge(list).await.unwrap();
    let (key_a, key_b) = (a.key().await, b.key().await);

    a.tick(T0 + MINUTE).await;
    b.tick(T0 + MINUTE).await;
    assert_eq!((a.latest().await, b.latest().await), (None, None));
    assert_eq!(a.refused().await, Held::NoSelection);

    b.client()
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    let elsewhere = Held::Elsewhere { machine: key_a };
    for (now, cause) in [
        (T0 + 10 * MINUTE, Cause::CatchUp),
        (T0 + 11 * MINUTE, Cause::Interval),
        (T0 + 90 * MINUTE, Cause::CatchUp),
    ] {
        a.tick(now).await;
        b.tick(now).await;
        let run = a.latest().await.unwrap();
        assert_eq!((run.cause, run.queued_at), (cause, now));
        assert_eq!(b.latest().await, None);
    }
    a.client()
        .run_automation_now(a.project, nightly())
        .await
        .unwrap();
    assert_eq!(a.latest().await.unwrap().cause, Cause::RunNow);
    assert_eq!(b.refused().await, elsewhere);

    a.client()
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    b.may_start().await;
    b.tick(T0 + 91 * MINUTE).await;
    let before = a.latest().await;
    a.tick(T0 + 200 * MINUTE).await;

    assert!(b.latest().await.is_some());
    assert_eq!(a.latest().await, before);
    assert_eq!(a.refused().await, Held::Elsewhere { machine: key_b });
}
