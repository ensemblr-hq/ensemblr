//! A fake Harness: sessions that play hand-written scripts instead of
//! calling a model, so a benchmark or a test streams realistic work
//! without spending tokens (ADR 0108).
//!
//! [`FakeBackend`] implements `ensemblr_harness`'s [`Backend`] and its
//! [`FakeSession`] the [`Session`](ensemblr_harness::Session) trait, so
//! whatever drives a real Harness drives this one the same way, from
//! [`Session::next_event`](ensemblr_harness::Session::next_event) on. The
//! events it makes are the ones Claude Code makes, in Claude Code's order.
//!
//! - A [`Script`] is a JSON Lines file of [`Step`]s: text, thinking, tool
//!   calls, task lists, Subagents, permission requests, a rate limit, a
//!   crash. [`load_dir`] reads every `*.jsonl` in a directory.
//! - The session for a script is picked by the model it starts with:
//!   `SpawnSettings::model` names the script.
//! - [`FakeConfig`] sets how fast it plays, the seed of the words it makes
//!   up, the latency stamps it writes into its text ([`stamps`]) and the
//!   slow mode the benchmark's gate test uses.
//!
//! It sets no policy of its own: which scripts run, and when, is up to the
//! app that uses it (ADR 0104).
//!
//! The pace is ADR 0108's: text and thinking at about 60 tokens a second,
//! each delta's interval drawn from a seeded stream, so two runs with one
//! seed play the same events at the same offsets.

mod control;
mod exec;
mod player;
mod prose;
mod rng;
mod script;
mod session;
mod stamp;
mod words;

use std::collections::{BTreeMap, VecDeque};
use std::future::{Future, ready};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    Backend, BranchPoint, GoalCapability, HarnessWarning, SessionStart, SpawnSettings, StartError,
};

pub use script::{
    OnTimeout, PermissionWait, Script, ScriptError, Step, Subagent, SubagentOutcome, Todo,
    TodoStatus, Tool, ToolOutput, Words, load_dir,
};
pub use session::FakeSession;
pub use stamp::{monotonic_nanos, push_stamp, stamps};

/// How the fake plays.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent switch a test or the bench sets"
)]
pub struct FakeConfig {
    /// The scripts, by name: a model names one.
    pub scripts: Arc<BTreeMap<String, Script>>,
    /// How much faster than real time it plays, above 0: `2.0` halves every
    /// duration.
    pub rate: f64,
    /// The seed of the words and pauses it makes up. Each session derives
    /// its own from it and the order sessions start in.
    pub seed: u64,
    /// Every how many text or thinking deltas of a session it appends a
    /// latency stamp ([`push_stamp`]); never to a tool's input, whose JSON
    /// a stamp would break. `None` in normal use.
    pub stamp_every: Option<NonZeroU32>,
    /// Slow mode: before it hands out each event, a session holds one lock
    /// shared by every session of the process for this long, so a process
    /// can't take more than one event per `stall`. `None` in normal use.
    pub stall: Option<Duration>,
    /// It picks its sessions' ids itself, as Codex does: a new session
    /// ignores the id it was started with and reports a fresh one in
    /// `session_id` (phase 6). `false` takes the daemon's, as Claude Code
    /// does.
    pub picks_id: bool,
    /// It can branch a session (`Backend::branch`). `false` answers
    /// `StartError::BranchUnsupported`, as Pi does.
    pub branches: bool,
    /// A warning each branch emits before it receives a prompt.
    pub branch_warning: Option<HarnessWarning>,
    /// It takes a Steer into the turn that runs. `false` refuses one with
    /// `SessionError::Refused` while a turn runs, as Codex does for a turn
    /// it can't steer.
    pub steers: bool,
    /// An allowed `Bash` call runs `sh -c` with its command in the
    /// session's working directory, and its output is the call's result
    /// (phase 11's AFK-to-pull-request test). `false` plays the script's
    /// result, as in normal use.
    pub exec_bash: bool,
    /// A tool call named `mcp__ensemblr__ensemblr_<op>` goes to the control
    /// server the session's environment names (`ENSEMBLR_CONTROL_URL` and
    /// `ENSEMBLR_CONTROL_TOKEN`) as `POST /invoke`, and the answer is its
    /// result: a refusal is a tool error carrying the envelope (Ensemblr's
    /// phase 12). `false` plays the script's result, as in normal use.
    pub control_calls: bool,
    /// Where it writes down every start, branch, message and Steer, for a
    /// test to read back. A resume of an id the journal never saw started
    /// fails as Claude Code does for a conversation it doesn't have
    /// ([`session_not_found`]); without a journal every resume works.
    pub journal: Option<FakeJournal>,
    /// How tests can change goals. For slash commands, each sent message
    /// plays the next scripted turn, including any goal confirmation.
    pub goal: GoalCapability,
    /// How long a new session takes to start (`Backend::start`), to hold
    /// the daemon in its start for a test. `None` in normal use.
    pub start_delay: Option<Duration>,
}

impl FakeConfig {
    /// `scripts` at real time, seed 1, without stamps or slow mode, taking
    /// the daemon's ids, without branches, taking Steers, playing every
    /// result (control calls included), with no journal.
    #[must_use]
    pub fn new(scripts: BTreeMap<String, Script>) -> Self {
        Self {
            scripts: Arc::new(scripts),
            rate: 1.0,
            seed: 1,
            stamp_every: None,
            stall: None,
            picks_id: false,
            branches: false,
            branch_warning: None,
            steers: true,
            exec_bash: false,
            control_calls: false,
            journal: None,
            start_delay: None,
            goal: GoalCapability::None,
        }
    }
}

/// What a fake backend and its sessions were asked to do, in order. Clones
/// share it, so a test keeps one and hands a clone to the daemon's config.
#[derive(Debug, Clone, Default)]
pub struct FakeJournal(Arc<Mutex<Journal>>);

/// The calls, and the sessions that started, which a resume may reopen.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch models an independent transport fault or plan-server condition"
)]
struct Journal {
    calls: Vec<FakeCall>,
    sessions: Vec<SessionId>,
    exit_next_delivery: bool,
    lose_next_reply: bool,
    plan_disconnected: bool,
    plan_states: VecDeque<ensemblr_harness::McpServerState>,
    plan_silent: bool,
    plan_queries: usize,
}

impl FakeJournal {
    /// Makes the next send or Steer report that its process had already exited.
    pub fn exit_next_delivery(&self) {
        if let Ok(mut journal) = self.0.lock() {
            journal.exit_next_delivery = true;
        }
    }

    /// Makes the next Steer lose its acknowledgement after being written.
    pub fn lose_next_reply(&self) {
        if let Ok(mut journal) = self.0.lock() {
            journal.lose_next_reply = true;
        }
    }

    /// Sets whether this fake Harness reports the plan server disconnected.
    pub fn disconnect_plan_tool(&self, disconnected: bool) {
        if let Ok(mut journal) = self.0.lock() {
            journal.plan_disconnected = disconnected;
        }
    }

    /// Replays `states` on plan status requests, retaining the final state.
    pub fn plan_tool_reports(&self, states: Vec<ensemblr_harness::McpServerState>) {
        if let Ok(mut journal) = self.0.lock() {
            journal.plan_states = states.into();
        }
    }

    /// Makes plan status requests wait without an answer when `silent`.
    pub fn silence_plan_tool(&self, silent: bool) {
        if let Ok(mut journal) = self.0.lock() {
            journal.plan_silent = silent;
        }
    }

    /// Returns how many plan status requests the fake has received.
    #[must_use]
    pub fn plan_queries(&self) -> usize {
        self.0.lock().map_or(0, |journal| journal.plan_queries)
    }

    /// Reads the next plan status, or leaves the request unanswered.
    pub(crate) fn plan_report(&self) -> Option<ensemblr_harness::McpServerState> {
        let mut journal = self.0.lock().ok()?;
        journal.plan_queries += 1;
        if journal.plan_silent {
            return None;
        }
        if let Some(state) = journal.plan_states.front().cloned() {
            if journal.plan_states.len() > 1 {
                journal.plan_states.pop_front();
            }
            return Some(state);
        }
        Some(if journal.plan_disconnected {
            ensemblr_harness::McpServerState::Failed
        } else {
            ensemblr_harness::McpServerState::Connected
        })
    }

    /// Consumes the next Steer's simulated lost acknowledgement.
    pub(crate) fn take_lost_reply(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|mut journal| std::mem::take(&mut journal.lose_next_reply))
    }

    /// Consumes the next delivery's simulated exit.
    pub(crate) fn take_delivery_exit(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|mut journal| std::mem::take(&mut journal.exit_next_delivery))
    }

    /// Everything written down so far.
    #[must_use]
    pub fn calls(&self) -> Vec<FakeCall> {
        self.0
            .lock()
            .map(|journal| journal.calls.clone())
            .unwrap_or_default()
    }

    /// Writes `call` down.
    pub(crate) fn push(&self, call: FakeCall) {
        if let Ok(mut journal) = self.0.lock() {
            journal.calls.push(call);
        }
    }

    /// Writes down that the session `id` started, new, resumed or branched.
    fn started(&self, id: SessionId) {
        if let Ok(mut journal) = self.0.lock() {
            journal.sessions.push(id);
        }
    }

    /// Whether the session `id` ever started.
    fn knows(&self, id: SessionId) -> bool {
        self.0
            .lock()
            .is_ok_and(|journal| journal.sessions.contains(&id))
    }
}

/// One thing a fake was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakeCall {
    /// `Backend::start`, new or resumed.
    Start(SessionStart),
    /// `Backend::branch`.
    Branch {
        /// The session branched from.
        from: SessionId,
        /// Where.
        at: String,
        /// The branch's id.
        new: SessionId,
    },
    /// `Session::send_user_message`.
    Send {
        /// The session.
        session: SessionId,
        /// The message.
        text: String,
    },
    /// `Session::steer`.
    Steer {
        /// The session.
        session: SessionId,
        /// The message.
        text: String,
    },
}

/// Whether `error` is the fake saying it has no conversation to resume,
/// as `ensemblr_claude::session_not_found` says for Claude Code.
#[must_use]
pub fn session_not_found(error: &StartError) -> bool {
    matches!(error, StartError::Exited { stderr, .. } if stderr.starts_with(NOT_FOUND))
}

/// What the fake says for a resume of a session it never started, in
/// Claude Code's words.
const NOT_FOUND: &str = "No conversation found with session ID";

/// Starts fake sessions. Cheap to clone; clones share their config and
/// count the sessions they start together.
#[derive(Debug, Clone)]
pub struct FakeBackend {
    config: Arc<FakeConfig>,
    /// Sessions started so far: each one's seed comes from its place.
    started: Arc<AtomicU64>,
}

impl FakeBackend {
    /// A backend that plays `config`'s scripts.
    #[must_use]
    pub fn new(config: FakeConfig) -> Self {
        Self {
            config: Arc::new(config),
            started: Arc::new(AtomicU64::new(0)),
        }
    }

    /// What it plays.
    #[must_use]
    pub fn config(&self) -> &FakeConfig {
        &self.config
    }
}

impl Backend for FakeBackend {
    type Session = FakeSession;

    /// Starts a session on the script `settings.model` names. A name that
    /// isn't one of the scripts fails as a Harness would that exits at
    /// once: [`StartError::Exited`] with code 2. With a journal, a resume
    /// of a session it never started fails as [`session_not_found`] says.
    ///
    /// The session's seed comes from the config's and how many sessions
    /// started before it, so a run that starts them in one order replays.
    fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> impl Future<Output = Result<FakeSession, StartError>> + Send {
        self.note(FakeCall::Start(start));
        let started = match start {
            SessionStart::New(id) => self.open(settings, self.own(id), false),
            SessionStart::Resume(id) => self.reopen(settings, id),
        };
        let delay = self.config.start_delay;
        async move {
            if let Some(delay) = delay {
                tokio::time::sleep(delay).await;
            }
            started
        }
    }

    /// Starts `new` as a copy of `from` when the config `branches`;
    /// otherwise [`StartError::BranchUnsupported`].
    fn branch(
        &self,
        settings: &SpawnSettings,
        from: SessionId,
        at: BranchPoint,
        new: SessionId,
    ) -> impl Future<Output = Result<FakeSession, StartError>> + Send {
        self.note(FakeCall::Branch {
            from,
            at: at.0,
            new,
        });
        ready(if self.config.branches {
            self.reopen(settings, from)
                .and_then(|_| self.open(settings, self.own(new), true))
                .map(|session| session.with_startup_warning(self.config.branch_warning.clone()))
        } else {
            Err(StartError::BranchUnsupported)
        })
    }
}

impl FakeBackend {
    /// Writes `call` down, if the config keeps a journal.
    fn note(&self, call: FakeCall) {
        if let Some(journal) = &self.config.journal {
            journal.push(call);
        }
    }

    /// The id a new session gets: a fresh one if the fake picks its own.
    fn own(&self, id: SessionId) -> SessionId {
        if self.config.picks_id {
            SessionStart::new_session().session_id()
        } else {
            id
        }
    }

    /// Reopens `id`, which must have started before if there is a journal.
    fn reopen(&self, settings: &SpawnSettings, id: SessionId) -> Result<FakeSession, StartError> {
        match &self.config.journal {
            Some(journal) if !journal.knows(id) => Err(StartError::Exited {
                code: Some(1),
                stderr: format!("{NOT_FOUND}: {id}\n"),
            }),
            _ => self.open(settings, id, true),
        }
    }

    /// A session `id` on the script `settings.model` names; `history` if it
    /// holds a conversation already.
    fn open(
        &self,
        settings: &SpawnSettings,
        id: SessionId,
        history: bool,
    ) -> Result<FakeSession, StartError> {
        let name = settings.model.as_deref().unwrap_or_default();
        let Some(script) = self.config.scripts.get(name) else {
            return Err(StartError::Exited {
                code: Some(2),
                stderr: format!("no fake script {name:?}"),
            });
        };
        if history {
            if let Some(failure) = &script.resume_failure {
                return Err(failure.error());
            }
        } else if let Some(failure) = &script.start_failure {
            return Err(failure.error(&settings.working_directory));
        }
        let ordinal = self.started.fetch_add(1, Ordering::Relaxed);
        let config = FakeConfig {
            seed: rng::session_seed(self.config.seed, ordinal),
            ..FakeConfig::clone(&self.config)
        };
        if let Some(journal) = &self.config.journal {
            journal.started(id);
        }
        Ok(FakeSession::new(
            id,
            script,
            settings,
            Arc::new(config),
            history,
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use ensemblr_harness::{Backend, Event, Session, SessionStart, SpawnSettings, StartError};

    use super::{FakeBackend, FakeConfig, Script};

    fn backend() -> FakeBackend {
        let script = Script::parse(
            Path::new("e2e.jsonl"),
            "{\"step\":\"text\",\"literal\":\"ok\"}\n",
        )
        .unwrap();
        FakeBackend::new(FakeConfig::new(BTreeMap::from([(
            "e2e".to_owned(),
            script,
        )])))
    }

    #[tokio::test]
    async fn the_model_names_the_script() {
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("nope".to_owned());

        let refused = backend()
            .start(&settings, SessionStart::new_session())
            .await;

        assert!(matches!(
            refused,
            Err(StartError::Exited { code: Some(2), .. })
        ));
    }

    #[tokio::test]
    async fn a_message_plays_a_turn_that_ends_in_a_result() {
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("e2e".to_owned());
        let mut session = backend()
            .start(&settings, SessionStart::new_session())
            .await
            .unwrap();

        session.send_user_message("go").await.unwrap();

        let mut last = None;
        while let Some(event) = session.next_event().await {
            let done = matches!(event, Event::Result(_));
            last = Some(event);
            if done {
                break;
            }
        }
        assert!(matches!(last, Some(Event::Result(result)) if !result.is_error));
    }

    /// A scripted failure reaches the session consumer before a failed result.
    #[tokio::test]
    async fn a_scripted_failure_ends_the_turn() {
        let script = Script::parse(
            Path::new("failure.jsonl"),
            r#"{"step":"failure","kind":"provider_unavailable","text":"Unavailable","http_status":529}"#,
        )
        .unwrap();
        let backend = FakeBackend::new(FakeConfig::new(BTreeMap::from([(
            script.name.clone(),
            script,
        )])));
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("failure".into());
        let mut session = backend
            .start(&settings, SessionStart::new_session())
            .await
            .unwrap();
        session.send_user_message("go").await.unwrap();

        while let Some(event) = session.next_event().await {
            if let Event::Failure(failure) = event {
                assert_eq!(
                    failure.kind,
                    ensemblr_harness::FailureKind::ProviderUnavailable
                );
                assert_eq!(failure.text.as_deref(), Some("Unavailable"));
                assert_eq!(failure.http_status, Some(529));
                assert!(
                    matches!(session.next_event().await, Some(Event::Result(result)) if result.is_error)
                );
                return;
            }
            assert!(!matches!(event, Event::Result(_)));
        }
        panic!("the script never reported its failure");
    }

    /// A resume refusal only applies after the Session has started once.
    #[tokio::test]
    async fn a_resume_failure_preserves_the_missing_conversation_marker() {
        let script = Script::parse(
            Path::new("resume.jsonl"),
            r#"{"step":"script","name":"resume","version":1,"resume_failure":{"cause":"not_found","stderr":"Missing fixture"}}
{"step":"text","literal":"Ready."}"#,
        )
        .unwrap();
        let backend = FakeBackend::new(FakeConfig::new(BTreeMap::from([(
            script.name.clone(),
            script,
        )])));
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("resume".into());
        let start = SessionStart::new_session();
        assert!(backend.start(&settings, start).await.is_ok());
        let refused = backend
            .start(&settings, SessionStart::Resume(start.session_id()))
            .await
            .unwrap_err();
        assert!(super::session_not_found(&refused));
        assert!(refused.to_string().contains("Missing fixture"));
    }

    /// A launch refusal preserves its exit code and original stderr.
    #[tokio::test]
    async fn a_start_failure_returns_the_scripted_exit() {
        let script = Script::parse(
            Path::new("start.jsonl"),
            r#"{"step":"script","name":"start","version":1,"start_failure":{"cause":"unready","exit":9,"stderr":"Start fixture"}}
{"step":"text","literal":"Ready."}"#,
        )
        .unwrap();
        let backend = FakeBackend::new(FakeConfig::new(BTreeMap::from([(
            script.name.clone(),
            script,
        )])));
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("start".into());
        let refused = backend.start(&settings, SessionStart::new_session()).await;
        assert!(matches!(
            refused,
            Err(StartError::Exited { code: Some(9), stderr }) if stderr == "Start fixture"
        ));
    }

    /// What the first session of a fresh backend on `config` says, and
    /// what the second says.
    async fn first_two(config: FakeConfig, start: SessionStart) -> (Vec<Event>, Vec<Event>) {
        let backend = FakeBackend::new(config);
        let mut settings = SpawnSettings::new("/tmp");
        settings.model = Some("mix".to_owned());
        let mut said = Vec::new();
        for _ in 0..2 {
            let mut session = backend.start(&settings, start).await.unwrap();
            session.send_user_message("go").await.unwrap();
            let mut events = Vec::new();
            while let Some(event) = session.next_event().await {
                let done = matches!(event, Event::Result(_));
                events.push(event);
                if done {
                    break;
                }
            }
            said.push(events);
        }
        let second = said.pop().unwrap();
        (said.pop().unwrap(), second)
    }

    #[tokio::test(start_paused = true)]
    async fn each_session_takes_its_seed_from_the_order_it_started_in() {
        let script =
            Script::parse(Path::new("mix.jsonl"), "{\"step\":\"text\",\"tokens\":30}").unwrap();
        let config = FakeConfig::new(BTreeMap::from([("mix".to_owned(), script)]));
        let reseeded = FakeConfig {
            seed: 2,
            ..config.clone()
        };

        let start = SessionStart::new_session();

        let (first, second) = first_two(config.clone(), start).await;
        let (first_again, second_again) = first_two(config, start).await;
        let (other, _) = first_two(reseeded, start).await;

        assert_ne!(first, second);
        assert_eq!((&first, &second), (&first_again, &second_again));
        assert_ne!(first, other);
    }
}
