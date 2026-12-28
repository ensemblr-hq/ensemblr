//! The player: what a script's turn says, and at which offset from the
//! turn's start, as [`Item`]s. It is pure (no clock, no I/O), so a test
//! reads a whole turn at once; the session ([`crate::session`]) only waits
//! for each item's offset.
//!
//! Offsets are kept in real-time nanoseconds (rate 1) and divided by the
//! rate on the way out. Each is the one before plus an interval, never
//! "now" plus one, so a late reader gets a burst of overdue events, each
//! stamped with the time it was due, and lag shows as latency.
//!
//! A step is made into items when the one before has been taken, so a
//! session holds one step's events at a time, never a whole transcript.

mod blocks;
mod tools;

use std::collections::VecDeque;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_harness::build::{self, Ending};
use ensemblr_harness::{
    AssistantError, AssistantMessage, BRANCH_POINT, ContentBlock, Event, Exit, Init, McpServer,
    Message, PermissionDecision, PermissionRequestId, ResultSubtype, StreamEvent,
};
use serde_json::{Map, Value};

use crate::rng::Rng;
use crate::script::{OnTimeout, PermissionWait, Script, Step, ToolOutput};
use crate::{FakeConfig, control};

/// How long one token takes at 60 tokens a second (ADR 0108), in ns.
const TOKEN_NANOS: u64 = 1_000_000_000 / 60;
/// What a rate limit says.
const RATE_LIMITED: &str = "API Error: Rate limit reached";
/// The model of a message the Harness makes up itself.
const SYNTHETIC: &str = "<synthetic>";

/// What the player hands the session: something that happens at an offset
/// from the turn's start.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "an item lives only until the session takes it, and most are events"
)]
pub(crate) enum Item {
    /// The session hands out this event.
    Event(Duration, Event),
    /// A usage report with a reset relative to delivery.
    RateWindow {
        at: Duration,
        status: String,
        window: String,
        resets_in_s: u64,
    },
    /// The Harness exits.
    Exit(Duration, Exit),
}

impl Item {
    /// Its offset from the turn's start.
    pub(crate) const fn at(&self) -> Duration {
        match self {
            Self::Event(at, _) | Self::Exit(at, _) | Self::RateWindow { at, .. } => *at,
        }
    }
}

/// Where a turn stands: the step it plays, and inside a Subagent, the
/// Subagent's next step.
#[derive(Debug, Clone, Copy)]
struct Turn {
    index: usize,
    step: usize,
    inner: Option<usize>,
}

/// The open message: its id, and how many blocks it has.
#[derive(Debug)]
struct Open {
    id: String,
    blocks: usize,
}

/// The Subagent that runs: its `Agent` call and its id.
#[derive(Debug, Clone)]
struct Agent {
    call: String,
    id: String,
}

/// A tool call whose result is still to come.
#[derive(Debug)]
struct Call {
    id: String,
    tool: String,
    output: ToolOutput,
    /// How long it runs, real-time ns.
    took: u64,
    is_error: bool,
    /// The Subagent call it runs under.
    parent: Option<String>,
    /// A `Bash` call's command, which `FakeConfig::exec_bash` runs.
    command: Option<String>,
    /// A control tool's call, which `FakeConfig::control_calls` makes.
    control: Option<Box<control::Request>>,
}

/// A permission request, or a gate, waiting for an answer.
#[derive(Debug)]
struct Asking {
    id: PermissionRequestId,
    /// When it times out, real-time ns from the turn's start; a gate never
    /// does, as Claude Code's hook waits a day.
    until: u64,
    on_timeout: OnTimeout,
    call: Call,
    /// It is the call's gate (`Event::ToolGate`): an allow goes on to the
    /// permission request the script asks for, if any.
    gate: Option<Gated>,
}

/// What a gate asked about.
#[derive(Debug)]
enum Gated {
    /// A tool call.
    Call {
        /// Its input, for the permission request.
        input: Value,
        /// The permission request the script asks for after an allow.
        then: Option<PermissionWait>,
    },
    /// A command a skill runs while it loads.
    SkillCommand,
}

/// The ids a session hands out, each counting from 1.
#[derive(Debug, Default)]
struct Ids {
    calls: u64,
    agents: u64,
    permissions: u64,
    gates: u64,
    messages: u64,
    /// Text and thinking deltas, for stamps.
    deltas: u64,
}

/// One session's script, played turn by turn.
#[derive(Debug)]
pub(crate) struct Player {
    session: String,
    script: Arc<Script>,
    cwd: String,
    /// Every tool the script calls, for `Init`.
    tools: Vec<String>,
    rng: Rng,
    rate: f64,
    stamp_every: Option<u64>,
    /// Items made and not taken yet.
    queue: VecDeque<Item>,
    turn: Option<Turn>,
    /// The turn the next message plays.
    next_turn: usize,
    /// The offset of the last item made, real-time ns.
    at: u64,
    /// When the turn started on `CLOCK_MONOTONIC`, ns.
    start_ns: u64,
    open: Option<Open>,
    agent: Option<Agent>,
    asking: Option<Asking>,
    /// The turn's last text, its answer.
    answer: Option<String>,
    ids: Ids,
    /// Each tool call asks the gate first, as Claude Code's `PreToolUse`
    /// hook does under `SpawnSettings::gate_tool_calls`.
    gating: bool,
    /// Allowed `Bash` calls run (`FakeConfig::exec_bash`).
    exec_bash: bool,
    /// What a run `Bash` call's environment changes, as the Harness's
    /// process would have it (`SpawnSettings::environment`).
    environment: Vec<(OsString, Option<OsString>)>,
    /// Control tools' calls go to the server (`FakeConfig::control_calls`).
    control_calls: bool,
    /// The server they go to, from the environment, and the call the turn
    /// waits on; boxed, as most sessions have neither.
    link: Option<Box<Link>>,
}

/// Where control calls go, and the one in flight.
#[derive(Debug)]
struct Link {
    endpoint: control::Endpoint,
    /// The control call made and not answered yet: the turn waits for it.
    calling: Option<Call>,
}

impl Player {
    /// A player for `session` on `script`, in `cwd`, as `config` says;
    /// `gating` as `SpawnSettings::gate_tool_calls` says.
    pub(crate) fn new(
        session: String,
        script: Arc<Script>,
        cwd: String,
        config: &FakeConfig,
        gating: bool,
    ) -> Self {
        let rate = if config.rate.is_finite() && config.rate > 0.0 {
            config.rate
        } else {
            1.0
        };
        Self {
            session,
            tools: tools::tools(&script),
            script,
            cwd,
            rng: Rng::new(config.seed),
            rate,
            stamp_every: config.stamp_every.map(|every| u64::from(every.get())),
            queue: VecDeque::new(),
            turn: None,
            next_turn: 0,
            at: 0,
            start_ns: 0,
            open: None,
            agent: None,
            asking: None,
            answer: None,
            ids: Ids::default(),
            gating,
            exec_bash: config.exec_bash,
            environment: Vec::new(),
            control_calls: config.control_calls,
            link: None,
        }
    }

    /// Its `Bash` calls run with `environment` changed, as a Harness's
    /// process started with it would, and its control calls go to the
    /// server it names.
    #[must_use]
    pub(crate) fn with_environment(self, environment: Vec<(OsString, Option<OsString>)>) -> Self {
        let link = self
            .control_calls
            .then(|| control::Endpoint::from(&environment))
            .flatten()
            .map(|endpoint| {
                Box::new(Link {
                    endpoint,
                    calling: None,
                })
            });
        Self {
            environment,
            link,
            ..self
        }
    }

    /// The control call to make, while the turn waits for its answer.
    pub(crate) fn control_request(&self) -> Option<(control::Endpoint, control::Request)> {
        let link = self.link.as_ref()?;
        let request = link.calling.as_ref()?.control.as_deref()?.clone();
        Some((link.endpoint.clone(), request))
    }

    /// Whether a control call waits for its answer.
    fn calling(&self) -> bool {
        self.link
            .as_ref()
            .is_some_and(|link| link.calling.is_some())
    }

    /// The control call came back at offset `at` with `text`, an error
    /// when `failed`: it is the call's result, and the turn goes on.
    pub(crate) fn control_answered(&mut self, text: String, failed: bool, at: Duration) {
        let Some(call) = self.link.as_mut().and_then(|link| link.calling.take()) else {
            return;
        };
        self.at = self.at.max(self.real(at));
        self.answered(call.id, call.parent, text, failed);
    }

    /// Starts the next turn on the user's `text`, at `start_ns` on
    /// `CLOCK_MONOTONIC`, its replay naming `point` as where a branch at
    /// it forks. After the last turn comes the first again.
    pub(crate) fn start_turn(&mut self, text: &str, start_ns: u64, point: Option<&str>) {
        let index = self.next_turn;
        self.next_turn = (index + 1) % self.script.turns.len().max(1);
        self.turn = Some(Turn {
            index,
            step: 0,
            inner: None,
        });
        self.at = 0;
        self.start_ns = start_ns;
        let mut replay = build::replay(&self.session, text);
        if let (Some(point), Event::User(user)) = (point, &mut replay) {
            user.extra
                .insert(BRANCH_POINT.to_owned(), Value::String(point.to_owned()));
        }
        self.push(replay);
        self.init(Vec::new());
    }

    /// Reports the offered tools and `mcp_servers` to the driver consumer.
    fn init(&mut self, mcp_servers: Vec<McpServer>) {
        self.push(Event::Init(Init {
            session_id: self.session.clone(),
            cwd: self.cwd.clone(),
            model: self.script.name.clone(),
            permission_mode: "default".to_owned(),
            claude_code_version: String::new(),
            tools: self.tools.clone(),
            mcp_servers,
            slash_commands: Vec::new(),
            extra: Map::new(),
        }));
    }

    /// The next item, or `None` while no turn plays or a permission request
    /// waits for its answer.
    pub(crate) fn next(&mut self) -> Option<Item> {
        loop {
            if let Some(item) = self.queue.pop_front() {
                return Some(item);
            }
            if self.asking.is_some() || self.calling() || self.turn.is_none() {
                return None;
            }
            self.expand();
        }
    }

    /// Whether a turn plays: its steps aren't all made into items yet.
    pub(crate) const fn plays(&self) -> bool {
        self.turn.is_some()
    }

    /// Whether the turn is over and every item of it taken.
    pub(crate) fn is_idle(&self) -> bool {
        self.turn.is_none() && self.queue.is_empty()
    }

    /// The permission request that waits for an answer.
    pub(crate) fn permission(&self) -> Option<&PermissionRequestId> {
        self.asking.as_ref().map(|asking| &asking.id)
    }

    /// When the waiting permission request times out.
    pub(crate) fn asking_until(&self) -> Option<Duration> {
        self.asking
            .as_ref()
            .map(|asking| Duration::from_nanos(self.scaled(asking.until)))
    }

    /// Answers the waiting permission request at offset `at` with
    /// `decision`: the call runs, or is refused. A gate's allow goes on to
    /// the permission request the script asks for; its refusal is the
    /// call's result, with the refusal's message, and one that interrupts
    /// ends the turn, as Claude Code's `continue: false` does.
    pub(crate) fn answer(&mut self, decision: &PermissionDecision, at: Duration) {
        let Some(asking) = self.asking.take() else {
            return;
        };
        self.at = self.at.max(self.real(at));
        match (asking.gate, decision) {
            (Some(Gated::SkillCommand), decision) => {
                self.skill_command_answered(asking.call.command.as_deref(), decision);
            }
            (Some(Gated::Call { input, then }), PermissionDecision::Allow { .. }) => match then {
                Some(wait) => self.ask(asking.call, &input, wait),
                None => self.finish(asking.call, true),
            },
            (Some(_), PermissionDecision::Deny { message, interrupt }) => {
                self.answered(asking.call.id, asking.call.parent, message.clone(), true);
                if *interrupt {
                    self.end_turn();
                }
            }
            (None, decision) => {
                let allow = matches!(decision, PermissionDecision::Allow { .. });
                self.finish(asking.call, allow);
            }
        }
    }

    /// Nobody answered the waiting permission request: it is withdrawn,
    /// and the call runs or is refused as the script says.
    pub(crate) fn time_out(&mut self) {
        if let Some(asking) = self.asking.take() {
            self.at = self.at.max(asking.until);
            self.push(Event::PermissionCancelled(asking.id));
            self.finish(asking.call, asking.on_timeout == OnTimeout::Allow);
        }
    }

    /// Ends the turn at offset `at`: what it hadn't made is dropped, a
    /// waiting permission request is withdrawn, and an interrupted result
    /// follows.
    pub(crate) fn interrupt(&mut self, at: Duration) {
        if self.turn.is_none() {
            return;
        }
        self.queue.clear();
        self.at = self.real(at);
        if let Some(link) = &mut self.link {
            link.calling = None;
        }
        if let Some(asking) = self.asking.take() {
            self.push(Event::PermissionCancelled(asking.id));
        }
        let interrupted = self.result(false, None);
        self.end(interrupted);
    }

    /// Makes the turn's next step into items.
    fn expand(&mut self) {
        let script = Arc::clone(&self.script);
        let Some(turn) = self.turn else {
            return;
        };
        match script
            .turns
            .get(turn.index)
            .and_then(|steps| steps.get(turn.step))
        {
            None => self.end_turn(),
            Some(Step::Subagent(subagent)) => self.subagent(turn, subagent),
            Some(step) => {
                self.turn = Some(Turn {
                    step: turn.step + 1,
                    ..turn
                });
                self.play(step, None);
            }
        }
    }

    /// Enqueues the events or advances the clock for `step`, inside the
    /// Subagent whose call is `parent` if any.
    fn play(&mut self, step: &Step, parent: Option<&str>) {
        match step {
            Step::Thinking(words) => self.block(words, true, parent),
            Step::Text(words) => self.block(words, false, parent),
            Step::Tool(tool) => self.tool(tool, parent),
            Step::Tasks(todos) => self.tool(&tools::todo_write(todos), parent),
            Step::SkillCommand { skill, command } => self.skill_command(skill, command),
            Step::Background(background) => self.push(Event::Background(background.clone())),
            Step::Goal(goal) => self.push(Event::Goal(goal.clone())),
            Step::Pause(pause) => self.at = self.at.saturating_add(nanos(*pause)),
            Step::RateLimit { resets_in } => self.rate_limit(*resets_in),
            Step::Driver(event) => self.driver(event),
            Step::RateWindow {
                status,
                window,
                resets_in_s,
            } => {
                self.rate_window(status, window, *resets_in_s);
            }
            Step::Connector(server) => self.init(vec![server.clone()]),
            Step::Crash { code, stderr } => self.crash(*code, stderr),
            Step::Subagent(_) => {}
        }
    }

    /// Emits `event` as a driver would. A classified failure ends the turn.
    fn driver(&mut self, event: &Event) {
        if let Event::Failure(failure) = event {
            self.close("end_turn");
            self.push(event.clone());
            self.end(self.result(false, failure.text.clone()));
        } else {
            self.push(event.clone());
        }
    }

    /// Queues `window`'s `status` with a reset `resets_in_s` seconds after delivery.
    fn rate_window(&mut self, status: &str, window: &str, resets_in_s: u64) {
        self.queue.push_back(Item::RateWindow {
            at: self.offset(),
            status: status.into(),
            window: window.into(),
            resets_in_s,
        });
    }

    /// The provider's rate limit: Claude Code's made-up message, then a
    /// failed result, and the turn is over.
    fn rate_limit(&mut self, resets_in: Option<Duration>) {
        self.close("end_turn");
        let text = resets_in.map_or_else(
            || RATE_LIMITED.to_owned(),
            |resets_in| format!("{RATE_LIMITED}, resets in {} s", resets_in.as_secs()),
        );
        let id = issue(&mut self.ids.messages, "msg-");
        self.push(Event::Assistant(AssistantMessage {
            message: Message {
                id,
                model: SYNTHETIC.to_owned(),
                content: vec![ContentBlock::text(text.clone())],
                stop_reason: None,
                extra: Map::new(),
            },
            parent_tool_use_id: None,
            session_id: self.session.clone(),
            error: Some(AssistantError::RateLimit),
            extra: Map::new(),
        }));
        let mut limited = self.result(false, Some(text));
        // Claude Code says a turn that hit the limit succeeded with an error.
        if let Event::Result(result) = &mut limited {
            result.subtype = ResultSubtype::Success;
        }
        self.end(limited);
    }

    /// The Harness exits with `code`, saying `stderr`.
    fn crash(&mut self, code: i32, stderr: &str) {
        self.queue.push_back(Item::Exit(
            self.offset(),
            Exit {
                code: Some(code),
                stderr: stderr.to_owned(),
            },
        ));
        self.turn = None;
        self.open = None;
        self.agent = None;
    }

    /// The turn ran out of steps: it ends well.
    fn end_turn(&mut self) {
        self.close("end_turn");
        let answer = self.answer.take();
        let done = self.result(true, answer);
        self.end(done);
    }

    /// The turn ends with `result`.
    fn end(&mut self, result: Event) {
        self.push(result);
        self.turn = None;
        self.open = None;
        self.agent = None;
        self.answer = None;
    }

    fn result(&self, completed: bool, text: Option<String>) -> Event {
        build::result(
            &self.session,
            Ending {
                completed,
                error: None,
                text,
                duration_ms: u64::try_from(self.offset().as_millis()).unwrap_or(u64::MAX),
                model: &self.script.name,
                window: None,
            },
        )
    }

    fn partial(&mut self, event: StreamEvent) {
        let event = build::partial(&self.session, event);
        self.push(event);
    }

    fn push(&mut self, event: Event) {
        self.queue.push_back(Item::Event(self.offset(), event));
    }

    /// The offset of the last item made.
    fn offset(&self) -> Duration {
        Duration::from_nanos(self.scaled(self.at))
    }

    /// How long `tokens` tokens take, real-time ns: 60 a second, give or
    /// take half, so the mean holds.
    fn interval(&mut self, tokens: u64) -> u64 {
        let permille = self.rng.between(500, 1499);
        tokens.saturating_mul(TOKEN_NANOS).saturating_mul(permille) / 1000
    }

    /// Real-time `nanos` at the rate.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a schedule, exact to the nanosecond below 2^53 ns (104 days), saturating above"
    )]
    fn scaled(&self, nanos: u64) -> u64 {
        (nanos as f64 / self.rate) as u64
    }

    /// The real-time offset of `at`, an offset at the rate.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a schedule, exact to the nanosecond below 2^53 ns (104 days), saturating above"
    )]
    fn real(&self, at: Duration) -> u64 {
        (nanos(at) as f64 * self.rate) as u64
    }
}

/// Hands out the next id of a kind: `prefix` and the count, from 1.
fn issue(count: &mut u64, prefix: &str) -> String {
    *count += 1;
    format!("{prefix}{count}")
}

fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
