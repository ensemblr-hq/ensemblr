//! Helpers for the Session tests: a daemon on the fake Harness, its
//! journal, opening and following a Session (phase 6, Builder B).

use super::PATIENCE;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::{
    AttachmentSource, Client, LiveBlock, NewWorkspace, SessionChange, SessionEvent, SessionState,
    SessionSubscription, SessionSummary, SessionView, SourceRequest,
};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::{FakeConfig, Script};
use tokio::time::timeout;

use super::Fixture;

/// The scripts the Session tests play besides the bench's. Each asking one
/// waits long for its answer, so only the daemon's answer moves it on.
const SCRIPTS: [(&str, &str); 14] = [
    (
        "no-build",
        concat!(
            r#"{"step":"script","name":"no-build","version":1,"unavailable_commands":["factory:build"]}"#,
            "\n",
            r#"{"step":"text","literal":"ok"}"#,
        ),
    ),
    (
        "ask-read",
        r#"{"step":"tool","name":"Read","input":{"file_path":"src/lib.rs"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "ask-edit-inside",
        r#"{"step":"tool","name":"Edit","input":{"file_path":"src/lib.rs","old_string":"a","new_string":"b"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "ask-edit-outside",
        r#"{"step":"tool","name":"Edit","input":{"file_path":"/etc/ensemblr-test/x","old_string":"a","new_string":"b"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "ask-remember",
        r#"{"step":"tool","name":"Write","input":{"file_path":"~/.claude/projects/-ensemblr-test/memory/MEMORY.md","content":"x"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "ask-bash",
        r#"{"step":"tool","name":"Bash","input":{"command":"cargo clean"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "skill-command",
        r#"{"step":"skill_command","skill":"probe","command":"touch proof"}"#,
    ),
    (
        "ask-mcp",
        r#"{"step":"tool","name":"mcp__notes__write","input":{"text":"x"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
    (
        "slow",
        "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":3000}\n{\"step\":\"text\",\"literal\":\"Done.\"}",
    ),
    // A turn that runs until something stops it.
    (
        "long",
        "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":600000}\n{\"step\":\"text\",\"literal\":\"Done.\"}",
    ),
    (
        "move-files",
        r#"{"step":"tool","name":"Bash","input":{"command":"printf 'demo, edited\n' > README.md && printf 'uncommitted\n' > notes.txt"},"result":"ok"}"#,
    ),
    ("hello", r#"{"step":"text","literal":"Hello."}"#),
    // An MCP call only the gate's hook hears of, as Claude Code makes one
    // the user allowed in its own settings.
    (
        "mcp",
        r#"{"step":"tool","name":"mcp__notes__write","input":{"text":"x"},"result":"ok"}"#,
    ),
    // A write only the gate's hook hears of, after a pause a test changes
    // the Permission mode in.
    (
        "edit-later",
        "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":2000}\n{\"step\":\"tool\",\"name\":\"Edit\",\"input\":{\"file_path\":\"src/lib.rs\",\"old_string\":\"a\",\"new_string\":\"b\"},\"result\":\"ok\"}",
    ),
];

/// The bench's scripts and [`SCRIPTS`], at `rate`.
pub(crate) fn fake(rate: f64) -> FakeConfig {
    let mut scripts = ensemblr_fake_harness::load_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts"),
    )
    .unwrap();
    for (name, text) in SCRIPTS {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        scripts.insert(name.to_owned(), script);
    }
    FakeConfig {
        rate,
        ..FakeConfig::new(scripts)
    }
}

/// A daemon on the fake, a client, and a live Workspace, as [`start`] made
/// them.
pub(crate) struct Started {
    pub(crate) fixture: Fixture,
    pub(crate) daemon: Daemon,
    pub(crate) client: Client,
    pub(crate) workspace: WorkspaceId,
}

/// Starts a daemon with `config` on `fixture`'s places, connects a client,
/// and adds the fixture's Project with one Workspace on its default branch.
/// Returns them with `fixture`.
pub(crate) async fn start(fixture: Fixture, config: Config) -> Started {
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "session test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    Started {
        fixture,
        daemon,
        client,
        workspace,
    }
}

/// `session`'s rows in the `timeline` table of `fixture`'s places, in order,
/// once the writer wrote them: after the daemon stopped, or a moment after
/// the last entry.
pub(crate) fn stored(fixture: &Fixture, session: SessionId) -> Vec<TimelineEntry> {
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    let mut select = store
        .prepare("SELECT body FROM timeline WHERE session = ?1 ORDER BY seq")
        .unwrap();
    select
        .query_map([session.to_string()], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

/// A daemon on the fake, a client, and a Workspace to open Sessions in.
pub(crate) struct World {
    pub(crate) fixture: Fixture,
    pub(crate) daemon: Option<Daemon>,
    pub(crate) client: Client,
    pub(crate) workspace: WorkspaceId,
    fake: FakeConfig,
    /// What the test changes in the daemon's configuration.
    tweak: fn(&mut Config),
}

impl World {
    /// `fake` with config.json holding `config_json`, if any.
    pub(crate) async fn new(fake: FakeConfig, config_json: Option<&str>) -> Self {
        Self::tweaked(fake, config_json, |_| {}).await
    }

    /// [`World::new`], with `tweak` applied to the daemon's configuration
    /// at every start.
    pub(crate) async fn tweaked(
        fake: FakeConfig,
        config_json: Option<&str>,
        tweak: fn(&mut Config),
    ) -> Self {
        let fixture = Fixture::new();
        if let Some(text) = config_json {
            let path = fixture.places.config_file();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let config = config(&fixture, &fake, tweak);
        let started = start(fixture, config).await;
        Self {
            fixture: started.fixture,
            daemon: Some(started.daemon),
            client: started.client,
            workspace: started.workspace,
            fake,
            tweak,
        }
    }

    /// A new world with the shared memory off, for a test of what a Harness
    /// gets without it.
    pub(crate) async fn without_memory(fake: FakeConfig) -> Self {
        let world = Self::new(fake, None).await;
        world.client.set_shared_memory(false).await.unwrap();
        world
    }

    /// Stops the daemon and starts it again on the same places, with
    /// `fake`, or the same fake.
    pub(crate) async fn restart(&mut self, fake: Option<FakeConfig>) {
        if let Some(daemon) = self.daemon.take() {
            daemon.shutdown().await;
        }
        if let Some(fake) = fake {
            self.fake = fake;
        }
        let daemon = Daemon::start(config(&self.fixture, &self.fake, self.tweak))
            .await
            .unwrap();
        self.client = Client::connect(daemon.socket(), "session test")
            .await
            .unwrap();
        self.daemon = Some(daemon);
    }

    /// Opens a Session on `fake/<script>` and sends it `prompt`.
    pub(crate) async fn open(&self, script: &str, prompt: &str) -> SessionSummary {
        self.client
            .start_session(self.workspace, format!("fake/{script}"), prompt)
            .await
            .unwrap()
    }

    /// Follows `session`.
    pub(crate) async fn follow(&self, session: SessionId) -> Follow {
        let subscription = self.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        Follow { subscription, view }
    }

    /// [`stored`] for `session`, on this World's places.
    pub(crate) fn stored(&self, session: SessionId) -> Vec<TimelineEntry> {
        stored(&self.fixture, session)
    }

    /// Stops the daemon.
    pub(crate) async fn shutdown(mut self) {
        if let Some(daemon) = self.daemon.take() {
            daemon.shutdown().await;
        }
    }
}

fn config(fixture: &Fixture, fake: &FakeConfig, tweak: fn(&mut Config)) -> Config {
    let mut config = Config {
        fake: Some(fake.clone()),
        ..fixture.config()
    };
    tweak(&mut config);
    config
}

/// A Session subscription, and its view folded from its changes.
pub(crate) struct Follow {
    pub(crate) subscription: SessionSubscription,
    pub(crate) view: SessionView,
}

impl Follow {
    /// Folds changes in until `done` says so.
    pub(crate) async fn until(&mut self, done: impl Fn(&SessionView) -> bool) {
        while !done(&self.view) {
            let event = timeout(PATIENCE, self.subscription.next())
                .await
                .unwrap_or_else(|_| panic!("waited too long; the view is {:#?}", self.view))
                .unwrap();
            match event {
                SessionEvent::Changes(changes) => {
                    for change in changes {
                        fold(&mut self.view, change);
                    }
                }
                SessionEvent::Resync(view) | SessionEvent::Resubscribed(view) => self.view = *view,
                SessionEvent::Disconnected => panic!("the subscription dropped"),
            }
        }
    }

    /// Folds changes in until the turn running ends.
    pub(crate) async fn until_idle(&mut self) {
        self.until(|view| ended(view.summary.state)).await;
    }

    /// The kinds of the entries seen, in order.
    pub(crate) fn kinds(&self) -> Vec<&EntryKind> {
        self.view.entries.iter().map(|entry| &entry.kind).collect()
    }
}

/// Whether a Session in `state` runs no turn.
pub(crate) const fn ended(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Idle | SessionState::Failed { .. } | SessionState::Closed
    )
}

/// The user prompts among `entries`: their text, whether they steered,
/// and their turn.
pub(crate) fn prompts(entries: &[TimelineEntry]) -> Vec<(&str, bool, u32)> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt { text, steered, .. } => {
                Some((text.as_str(), *steered, entry.turn))
            }
            _ => None,
        })
        .collect()
}

/// Applies one subscription change to the retained Session view.
pub(crate) fn fold(view: &mut SessionView, change: SessionChange) {
    let live = &mut view.live;
    match change {
        SessionChange::Begin { block, kind } => live.push(LiveBlock {
            block,
            kind,
            text: String::new(),
        }),
        SessionChange::Append { block, text } => {
            if let Some(open) = live.iter_mut().find(|live| live.block == block) {
                open.text.push_str(&text);
            }
        }
        SessionChange::Entry { entry, completes } => {
            live.retain(|live| Some(live.block) != completes);
            view.entries.push(entry);
        }
        SessionChange::Summary { summary } => view.summary = summary,
        SessionChange::Detail { detail } => view.detail = *detail,
        SessionChange::Activity(_) => {}
    }
}

/// The worktree of `world`'s Workspace.
pub(crate) async fn worktree(world: &World) -> PathBuf {
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = summaries
        .workspaces()
        .iter()
        .find(|summary| summary.id == world.workspace)
        .unwrap()
        .clone();
    world.fixture.worktree(&summary)
}

/// Stores a two-line paste named `paste` in `world`'s Workspace, as the
/// composer's tray holds it, and returns it.
pub(crate) async fn long_paste(world: &World) -> Attachment {
    let source = AttachmentSource::Text {
        text: "a long paste\nof two lines\n".to_owned(),
        kind: AttachmentKind::Text,
        name: "paste".to_owned(),
    };
    world
        .client
        .store_attachment(world.workspace, source)
        .await
        .unwrap()
}

/// config.json with `app.general.followUpBehavior` set to `behaviour`.
pub(crate) fn follow_up(behaviour: &str) -> String {
    serde_json::json!({ "app": { "general": { "followUpBehavior": behaviour } } }).to_string()
}

/// Whether `summaries` has `session` in `state`.
#[must_use]
pub(crate) fn session_in(
    summaries: &[SessionSummary],
    session: SessionId,
) -> Option<&SessionSummary> {
    summaries.iter().find(|summary| summary.id == session)
}

/// Waits until `check` holds, asking again every 20 ms.
pub(crate) async fn eventually<T>(mut check: impl AsyncFnMut() -> Option<T>) -> T {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        if let Some(found) = check().await {
            return found;
        }
        assert!(tokio::time::Instant::now() < deadline, "waited too long");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
