//! The models the daemon lists again while it runs (ADR 0327): Pi's after each
//! sign-in in its home, the other Harnesses' now and then. Driven through the
//! client with the scripted `pi` and `muse`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::{Client, WorkspacesEvent, WorkspacesSubscription};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::{NewSession, Readiness};
use tokio::time::{sleep, timeout};

use crate::support::sessions::{Follow, eventually, prompts};
use crate::support::setup::{name_harness_programs, scripted_muse, scripted_pi};
use crate::support::{Fixture, PATIENCE, live};

/// Longer than the watch waits before it lists. That nothing more is listed
/// shows only by waiting.
const QUIET: Duration = Duration::from_secs(3);

/// What Pi writes for a sign-in to mistral.
const SIGN_IN: &str = r#"{"mistral":{"type":"api_key","key":"made-up"}}"#;

/// What Pi's `models.json` holds for a provider of the user's own.
const OWN_PROVIDER: &str = r#"{"providers":{"local":{}}}"#;

/// A running daemon whose Harnesses are the scripted `pi`, and the scripted
/// `muse` where the test wrote it.
struct World {
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
    /// The summaries, for what the daemon says of the Harnesses.
    told: WorkspacesSubscription,
}

impl World {
    /// Starts a daemon on the scripted `pi`, its switch files `switches` there
    /// from the start, that lists the other Harnesses' models again every
    /// `relist_every`.
    async fn start(switches: &[&str], relist_every: Duration) -> Self {
        let fixture = Fixture::new();
        let home = fixture.temp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let (bin, state) = (
            fixture.temp.path().join("pi-bin"),
            fixture.temp.path().join("pi-state"),
        );
        let pi = scripted_pi(&bin, &home.join(".pi/agent"), &state);
        for switch in switches {
            fs::write(state.join(switch), "").unwrap();
        }
        scripted_muse(&bin, &fixture.temp.path().join("muse-state"));
        let none = bin.join("nothing");
        name_harness_programs(&fixture.places, [&none, &none, &pi]);
        Self::serve(fixture, relist_every).await
    }

    /// Runs a daemon on `fixture` that lists the other Harnesses' models again
    /// every `relist_every`, and connects to it.
    async fn serve(fixture: Fixture, relist_every: Duration) -> Self {
        let mut config = Config {
            harnesses: true,
            watch_files: true,
            relist_every,
            ..fixture.config()
        };
        config.harness_homes.home = fixture.temp.path().join("home");
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "pi models test")
            .await
            .unwrap();
        let told = client.subscribe_workspaces().await.unwrap();
        Self {
            fixture,
            daemon,
            client,
            told,
        }
    }

    /// [`World::start`] with no switch, its first list of Pi's models read.
    async fn listed() -> Self {
        let mut world = Self::start(&[], Duration::from_hours(4)).await;
        world.until_offered(&["fake/pi-fake"]).await;
        world
    }

    /// The file `name` in Pi's home.
    fn in_pi_home(&self, name: &str) -> PathBuf {
        self.fixture.temp.path().join("home/.pi/agent").join(name)
    }

    /// The switch or record `name` of the scripted `pi`.
    fn pi_file(&self, name: &str) -> PathBuf {
        self.fixture.temp.path().join("pi-state").join(name)
    }

    /// The arguments of every `pi --mode rpc` the daemon started, in order.
    fn starts(&self) -> Vec<String> {
        fs::read_to_string(self.pi_file("args"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// How many of those only listed the models.
    fn listings(&self) -> usize {
        self.starts()
            .iter()
            .filter(|start| start.contains("--no-session"))
            .count()
    }

    /// Pi's models in the catalogue.
    async fn offered(&self) -> Vec<String> {
        self.client
            .list_models()
            .await
            .unwrap()
            .groups
            .into_iter()
            .flat_map(|group| group.models)
            .filter(|model| model.harness == HarnessId::Pi)
            .map(|model| model.id)
            .collect()
    }

    /// Waits until the catalogue holds `models` for Pi, asking again each time
    /// the daemon says the Harnesses changed, as the app does. Returns what it
    /// said of Pi meanwhile.
    async fn until_offered(&mut self, models: &[&str]) -> Vec<Readiness> {
        let mut said = Vec::new();
        while self.offered().await != models {
            let event = timeout(PATIENCE, self.told.next()).await.unwrap().unwrap();
            if let WorkspacesEvent::HarnessesChanged(harnesses) = event {
                said.extend(
                    harnesses
                        .into_iter()
                        .filter(|info| info.harness == HarnessId::Pi)
                        .map(|info| info.readiness),
                );
            }
        }
        said
    }

    /// Whether Pi is Ready.
    async fn pi_is_ready(&self) -> bool {
        self.client
            .list_harnesses()
            .await
            .unwrap()
            .iter()
            .any(|info| info.harness == HarnessId::Pi && info.readiness.is_ready())
    }

    /// Opens a Session on `fake/pi-fake` in a new Workspace with `prompt`.
    async fn open(&self, prompt: &str) -> SessionId {
        let workspace = live::workspace(&self.client, &self.fixture).await;
        self.client
            .open_session(NewSession {
                prompt_id: None,
                id: None,
                workspace,
                model: Some("pi/fake/pi-fake".to_owned()),
                thinking: None,
                prompt: Some(Message::text(prompt)),
                modes: Some(SessionModes::default()),
                linked: Vec::new(),
                worktree: None,
            })
            .await
            .unwrap()
            .id
    }

    /// How many `pi` were started to hold a conversation.
    fn chats(&self) -> usize {
        self.starts().len() - self.listings()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_in_pi_reaches_the_pickers_and_the_chat_whose_pi_runs() {
    let mut world = World::listed().await;
    let session = world.open("first").await;
    let first = live::settle(&world.client, session).await;
    assert_eq!(live::said(&first), "hi", "{first:#?}");

    fs::write(world.in_pi_home("auth.json"), SIGN_IN).unwrap();
    let all = ["fake/pi-fake", "mistral/large"];
    let said = world.until_offered(&all).await;
    assert!(
        said.iter().all(Readiness::is_ready),
        "Pi went while its models were listed: {said:?}"
    );

    world
        .client
        .set_session_model(session, Some("pi/mistral/large".to_owned()))
        .await
        .unwrap();
    let again = live::exchange(&world.client, session, "the new model", "again").await;

    assert_eq!(live::said(&again), "hi\nhi", "{again:#?}");
    assert_eq!(world.chats(), 1, "the chat lost its process");
    assert_eq!(world.offered().await, all, "a chat put its older list back");
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_moves_to_a_new_model_while_its_turn_runs() {
    let mut world = World::listed().await;
    let session = world.open("first").await;
    live::settle(&world.client, session).await;
    fs::write(world.in_pi_home("auth.json"), SIGN_IN).unwrap();
    world
        .until_offered(&["fake/pi-fake", "mistral/large"])
        .await;

    fs::write(world.pi_file("hold"), "").unwrap();
    world.client.send_message(session, "second").await.unwrap();
    let queued = world
        .client
        .send(session, Message::text("third"), SendHow::Queue)
        .await
        .unwrap();
    assert_eq!(queued, Disposition::Queue);
    world
        .client
        .set_session_model(session, Some("pi/mistral/large".to_owned()))
        .await
        .unwrap();
    fs::remove_file(world.pi_file("hold")).unwrap();

    let subscription = world.client.subscribe_session(session).await.unwrap();
    let view = subscription.view().clone();
    let mut follow = Follow { subscription, view };
    follow
        .until(|view| {
            prompts(&view.entries)
                .iter()
                .any(|(text, _, _)| *text == "third")
        })
        .await;
    follow.until_idle().await;
    assert_eq!(world.chats(), 1, "the chat lost its process");
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_change_in_pis_home_is_listed_once_and_a_listing_sets_off_no_other() {
    let mut world = World::listed().await;
    sleep(QUIET).await;
    assert_eq!(world.listings(), 1, "the first listing set off another");

    fs::write(world.in_pi_home("auth.json"), SIGN_IN).unwrap();
    world
        .until_offered(&["fake/pi-fake", "mistral/large"])
        .await;
    fs::write(world.in_pi_home("models.json"), OWN_PROVIDER).unwrap();
    world
        .until_offered(&["fake/pi-fake", "mistral/large", "local/tiny"])
        .await;
    sleep(QUIET).await;

    assert_eq!(world.listings(), 3);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_follows_pis_home_lets_go_of_its_data_as_it_stops() {
    let world = World::listed().await;
    let World {
        fixture, daemon, ..
    } = world;

    daemon.shutdown().await;
    let mut again = World::serve(fixture, Duration::from_hours(4)).await;

    again.until_offered(&["fake/pi-fake"]).await;
    again.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_with_no_provider_is_ready_after_a_sign_in() {
    let mut world = World::start(&["no-models"], Duration::from_hours(4)).await;
    let auth = world.in_pi_home("auth.json");
    eventually(|| async {
        fs::read_to_string(&auth)
            .is_ok_and(|held| held == "{}")
            .then_some(())
    })
    .await;
    assert!(!world.pi_is_ready().await);

    fs::write(&auth, SIGN_IN).unwrap();
    world.until_offered(&["mistral/large"]).await;

    eventually(|| async { world.pi_is_ready().await.then_some(()) }).await;
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_listing_that_fails_leaves_pi_and_its_last_list() {
    let mut world = World::listed().await;

    fs::write(world.pi_file("broken"), "").unwrap();
    fs::write(world.in_pi_home("auth.json"), SIGN_IN).unwrap();
    eventually(|| async { (world.listings() == 2).then_some(()) }).await;
    sleep(QUIET).await;
    assert_eq!(world.offered().await, ["fake/pi-fake"]);
    fs::remove_file(world.pi_file("broken")).unwrap();
    fs::write(world.in_pi_home("models.json"), OWN_PROVIDER).unwrap();
    let said = world
        .until_offered(&["fake/pi-fake", "mistral/large", "local/tiny"])
        .await;

    assert!(
        said.iter().all(Readiness::is_ready),
        "Pi went with a listing that failed: {said:?}"
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_codes_models_are_listed_again_now_and_then() {
    let world = World::start(&[], Duration::from_millis(200)).await;
    let state = world.fixture.temp.path().join("muse-state");
    let listings = || {
        fs::read_dir(&state)
            .unwrap()
            .filter_map(|entry| fs::read_to_string(entry.unwrap().path()).ok())
            .filter(|record| record.contains("\"model/list\""))
            .count()
    };

    eventually(|| async { (listings() >= 3).then_some(()) }).await;

    assert_eq!(world.listings(), 1, "Pi was listed on the timer");
    world.daemon.shutdown().await;
}
