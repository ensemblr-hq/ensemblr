//! The Muse backend and running Session.

mod activity;
mod compact;
pub(crate) mod launch;
mod mcp;
mod pipes;
mod subagents;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::{Model, SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, BranchPoint, Event, Exit, GroupLedger, HarnessProcess, Outbox,
    PendingBackgroundOutput, PendingMcpStatus, PendingTitle, PermissionDecision,
    PermissionRequestId, Session, SessionCapabilities, SessionError, SessionOptions, SessionStart,
    SpawnSettings, StartError, check_working_directory,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use compact::{ManualCompact, is_compact};

use crate::{gate::Gate, muse::Muse, translate::Translator};

/// Deadline for ordinary MSP commands.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Deadline for opening a session and its MCP servers.
const OPEN_TIMEOUT: Duration = Duration::from_secs(120);

/// Generates a `UUIDv7` Session id for commands and new sessions.
fn fresh_id() -> SessionId {
    SessionId::from_uuid(uuid::Uuid::now_v7())
}

/// Preserves a supplied v7 `id`, replacing other versions with a fresh Muse-compatible id.
fn new_id(id: SessionId) -> SessionId {
    if id.uuid().get_version_num() == 7 {
        id
    } else {
        fresh_id()
    }
}

/// The backend over one `muse serve` per Session.
#[derive(Debug, Clone)]
pub struct MuseBackend {
    muse: Muse,
    data: PathBuf,
    ledger: Option<Arc<dyn GroupLedger>>,
}

impl MuseBackend {
    /// Creates a backend over `muse`, using `data` unless settings override it.
    #[must_use]
    pub const fn new(muse: Muse, data: PathBuf) -> Self {
        Self {
            muse,
            data,
            ledger: None,
        }
    }

    /// Returns this backend with process groups reported to `ledger`.
    #[must_use]
    pub fn with_ledger(self, ledger: Arc<dyn GroupLedger>) -> Self {
        Self {
            ledger: Some(ledger),
            ..self
        }
    }

    /// Returns the CLI this backend runs.
    #[must_use]
    pub const fn muse(&self) -> &Muse {
        &self.muse
    }

    /// Lists options using `settings`, without spending a model turn.
    ///
    /// # Errors
    /// Returns process, handshake or sign-in errors when the catalogue cannot be read.
    pub async fn offered_with(
        &self,
        settings: &SpawnSettings,
    ) -> Result<SessionOptions, StartError> {
        check_working_directory(&settings.working_directory).await?;
        let launched = launch::spawn(self, settings, launch::Mode::Options).await?;
        let mut session = MuseSession::launched(launched, settings, fresh_id());
        session.catalogue().await?;
        let options = session.options.clone();
        session.stop().await.map_err(StartError::Handshake)?;
        Ok(options)
    }

    /// Opens `method` with `params` under `settings` and verifies both hooks.
    async fn open(
        &self,
        settings: &SpawnSettings,
        id: SessionId,
        method: &str,
        params: Value,
    ) -> Result<MuseSession, StartError> {
        check_working_directory(&settings.working_directory).await?;
        let launched = launch::spawn(self, settings, launch::Mode::Session).await?;
        let mut session = MuseSession::launched(launched, settings, id);
        session.catalogue().await?;
        session.open_session(settings, method, params).await?;
        launch::check_hooks(&mut session).await?;
        session.load_skills().await?;
        if let Some(level) = settings.effort {
            session
                .set_thinking_level(level)
                .await
                .map_err(StartError::Handshake)?;
        }
        let usage = session
            .call("usage/read", json!({}), REQUEST_TIMEOUT)
            .await
            .map_err(StartError::Handshake)?;
        session.ready.extend(session.translator.usage(&usage));
        Ok(session)
    }
}

/// Returns whether `error` explicitly reports a missing resumed session.
#[must_use]
pub fn session_not_found(error: &StartError) -> bool {
    matches!(error, StartError::Handshake(SessionError::Refused(text)) if text.contains("sessionNotFound"))
}

impl Backend for MuseBackend {
    type Session = MuseSession;

    /// Starts or resumes `start` with `settings`, returning a verified Session.
    async fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> Result<MuseSession, StartError> {
        let config = crate::config::session_config(settings).await?;
        let command = fresh_id().to_string();
        let (method, id, params) = match start {
            SessionStart::New(id) => {
                let id = new_id(id);
                (
                    "session/start",
                    id,
                    crate::config::start_params(settings, id, &command, config),
                )
            }
            SessionStart::Resume(id) => (
                "session/resume",
                id,
                crate::config::resume_params(settings, id, &command, config),
            ),
        };
        self.open(settings, id, method, params).await
    }

    /// Forks `from` through `at` under `settings`, returning the server's fork id.
    async fn branch(
        &self,
        settings: &SpawnSettings,
        from: SessionId,
        at: BranchPoint,
        new: SessionId,
    ) -> Result<MuseSession, StartError> {
        let config = crate::config::session_config(settings).await?;
        let params = crate::config::fork_params(
            settings,
            from,
            &fresh_id().to_string(),
            Some(json!({"lastTurnId":at.0})),
            config,
        );
        self.open(settings, new, "session/fork", params).await
    }
}

/// A detached correlated RPC reply retained across event poll cancellation.
type Reply = std::pin::Pin<Box<dyn Future<Output = Result<Value, SessionError>> + Send>>;
/// One detached child page and the identity needed to deliver it.
type PageReply = std::pin::Pin<
    Box<dyn Future<Output = (crate::translate::Child, Result<Value, SessionError>)> + Send>,
>;

/// A process and its correlated requests, translated events and turn queue.
pub struct MuseSession {
    id: SessionId,
    options: SessionOptions,
    process: HarnessProcess,
    stdin: mpsc::WeakUnboundedSender<String>,
    gate: Gate,
    next_id: u64,
    incoming: mpsc::UnboundedReceiver<Value>,
    waiting: Arc<Mutex<pipes::Waiting>>,
    reader: JoinHandle<()>,
    ready: VecDeque<Event>,
    translator: Translator,
    resume_cursor: Option<String>,
    turn: Option<String>,
    turn_reply: Option<Reply>,
    turn_command: Option<String>,
    child_results: HashSet<String>,
    closed_children: HashSet<String>,
    page_reply: Option<PageReply>,
    queued: VecDeque<String>,
    compact: Option<ManualCompact>,
    compacted: HashSet<String>,
    ended: bool,
    goal_scanning: bool,
    goal_cursor: Option<String>,
    goal_pages: u8,
    goal_reply: Option<Reply>,
    opening: bool,
    deferred: Vec<Value>,
    children: subagents::Children,
}

impl MuseSession {
    /// Attaches `launched` to `id` and `settings`, preserving handshake frames in order.
    fn launched(launched: launch::Launched, settings: &SpawnSettings, id: SessionId) -> Self {
        let (send, incoming) = mpsc::unbounded_channel();
        for frame in launched.unread {
            let _ = send.send(frame);
        }
        let waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let reader = tokio::spawn(pipes::read_stdout(
            launched.stdout,
            send,
            Arc::clone(&waiting),
        ));
        Self {
            id,
            options: SessionOptions::default(),
            process: launched.process,
            stdin: launched.stdin,
            gate: launched.gate,
            next_id: launched.next_id,
            incoming,
            waiting,
            reader,
            ready: VecDeque::new(),
            translator: Translator::new(
                id.to_string(),
                settings.working_directory.clone(),
                String::new(),
            ),
            resume_cursor: None,
            turn: None,
            turn_reply: None,
            turn_command: None,
            child_results: HashSet::new(),
            closed_children: HashSet::new(),
            page_reply: None,
            queued: VecDeque::new(),
            compact: None,
            compacted: HashSet::new(),
            ended: false,
            goal_scanning: false,
            goal_cursor: None,
            goal_pages: 0,
            goal_reply: None,
            opening: false,
            deferred: Vec::new(),
            children: subagents::Children::new(settings.native_subagents),
        }
    }

    /// Opens `method` with `params` under `settings`, then applies identity and replay bounds.
    async fn open_session(
        &mut self,
        settings: &SpawnSettings,
        method: &str,
        params: Value,
    ) -> Result<(), StartError> {
        self.gate.project_hooks = std::mem::take(&mut self.gate.project_hooks)
            .expecting_own_server(
                params["config"]["mcpServers"]
                    .get(crate::config::OWN_SERVER)
                    .is_some(),
            );
        self.opening = true;
        let result = self
            .call(method, params, OPEN_TIMEOUT)
            .await
            .map_err(StartError::Handshake)?;
        let named = result
            .get("sessionId")
            .or_else(|| result.pointer("/session/sessionId"))
            .and_then(Value::as_str);
        if let Some(named) = named {
            self.id = named.parse().map_err(|_| {
                StartError::Handshake(SessionError::Refused(
                    "Muse returned an invalid session id".into(),
                ))
            })?;
            self.translator = Translator::new(
                self.id.to_string(),
                settings.working_directory.clone(),
                ensemblr_harness::default_model(&self.options.models)
                    .unwrap_or_default()
                    .to_owned(),
            );
        }
        self.gate.set_session_id(&self.id.to_string());
        if method != "session/start" {
            let applied = self
                .call(
                    "session/setApprovalMode",
                    json!({"sessionId": self.id.to_string(), "mode":"allowAll"}),
                    REQUEST_TIMEOUT,
                )
                .await
                .map_err(StartError::Handshake)?;
            if applied
                .pointer("/effectiveMode/mode")
                .and_then(Value::as_str)
                != Some("allowAll")
            {
                return Err(crate::config::refused(
                    "Muse did not apply the tool approval mode required by Ensemblr's checks.",
                ));
            }
        }
        self.resume_cursor = (method != "session/start")
            .then(|| {
                result
                    .get("viewCursor")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .flatten();
        if let Some(model) = result.pointer("/session/modelId").and_then(Value::as_str) {
            self.translator.set_model(model.to_owned());
        }
        self.translator.set_previous_turn(
            result
                .pointer("/lastTurn/turnId")
                .and_then(Value::as_str)
                .map(str::to_owned),
        );
        self.opening = false;
        for frame in std::mem::take(&mut self.deferred) {
            self.receive(frame).map_err(StartError::Handshake)?;
        }
        let queued = self.incoming.len();
        for _ in 0..queued {
            if let Ok(frame) = self.incoming.try_recv() {
                self.receive(frame).map_err(StartError::Handshake)?;
            }
        }
        self.goal_scanning = method != "session/start" && self.goal_pages == 0;
        Ok(())
    }

    /// Reads the model catalogue after launch has checked sign-in.
    async fn catalogue(&mut self) -> Result<(), StartError> {
        let models = self
            .call("model/list", json!({}), REQUEST_TIMEOUT)
            .await
            .map_err(StartError::Handshake)?;
        self.options = crate::options::models(&models);
        self.translator.set_model(
            ensemblr_harness::default_model(&self.options.models)
                .unwrap_or_default()
                .to_owned(),
        );
        Ok(())
    }

    /// Lists skills and updates the offered slash commands.
    async fn load_skills(&mut self) -> Result<(), StartError> {
        let skills = self
            .call(
                "skill/list",
                json!({"sessionId":self.id.to_string()}),
                REQUEST_TIMEOUT,
            )
            .await
            .map_err(StartError::Handshake)?;
        self.options.commands = crate::skills::commands(&skills);
        Ok(())
    }

    /// Translates notification `method` with `params` into queued events.
    fn translate_notification(&mut self, method: &str, params: &Value) {
        self.ready
            .extend(self.translator.notification(method, params));
        self.sync_children();
    }

    /// Updates the Gate from a live subagent `item`, closing terminal identities permanently.
    fn child_scope(&mut self, item: &Value) {
        if item["kind"] != "subagent" {
            return;
        }
        let Some(id) = item["childSessionId"].as_str() else {
            return;
        };
        let running = item["controlStatus"] == "running" && item["status"] == "inProgress";
        if running && !self.closed_children.contains(id) {
            self.gate.child_started(id);
        } else if item["controlStatus"] == "resultReady"
            || item["status"]
                .as_str()
                .is_some_and(|status| status != "inProgress")
        {
            self.closed_children.insert(id.to_owned());
            self.gate.child_ended(id);
        }
    }

    /// Applies an accepted start `reply` only while its `command` still owns the active turn.
    fn accepted_turn(&mut self, command: &str, reply: &Value) {
        if self.turn.as_deref() == Some(command)
            && let Some(id) = reply["turnId"].as_str()
        {
            self.turn = Some(id.to_owned());
            self.gate.turn_started(id);
        }
    }

    /// Processes a frame, answering wire hooks before translating notifications.
    fn receive(&mut self, frame: Value) -> Result<(), SessionError> {
        let Some(method) = frame.get("method").and_then(Value::as_str) else {
            return Ok(());
        };
        let params = frame.get("params").cloned().unwrap_or(Value::Null);
        if method == "hook/request" {
            let result = self.gate.wire_request(&params);
            return self.send_line(crate::wire::reply(&frame["id"], result));
        }
        if self.opening {
            self.deferred.push(frame);
            return Ok(());
        }
        if params
            .get("sessionId")
            .and_then(Value::as_str)
            .is_some_and(|id| id != self.id.to_string())
        {
            return Ok(());
        }
        if let Some(cursor) = params.get("viewCursor").and_then(Value::as_str)
            && self.resume_cursor.as_deref().is_some_and(|floor| {
                subagents::cursor_sequence(cursor)
                    .zip(subagents::cursor_sequence(floor))
                    .is_some_and(|(cursor, floor)| cursor <= floor)
            })
        {
            return Ok(());
        }
        if method == "turn/started" {
            self.turn = params
                .pointer("/turn/turnId")
                .or_else(|| params.get("turnId"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(turn) = &self.turn {
                self.gate.turn_started(turn);
            }
        }

        if params.pointer("/item/kind").and_then(Value::as_str) == Some("subagentResult")
            && let Some(id) = params.pointer("/item/subagentId").and_then(Value::as_str)
        {
            self.child_results.insert(id.to_owned());
        }
        if method == "session/goalChanged" {
            self.goal_scanning = false;
            self.goal_reply = None;
            self.goal_pages = 8;
        }
        self.compact_item(method, &params["item"]);
        self.child_scope(&params["item"]);
        self.translate_notification(method, &params);
        self.finish_compact();
        if method == "turn/completed" {
            self.gate.turn_ended();
            self.turn = None;
        }
        Ok(())
    }

    /// Writes serialized `line` to the launch-provided stdin, returning a closed-pipe error.
    fn send_line(&self, line: String) -> Result<(), SessionError> {
        self.stdin
            .upgrade()
            .ok_or(SessionError::Exited)?
            .send(line)
            .map_err(|_| SessionError::Exited)
    }

    /// Starts queued `text` without an await, preserving its reply across cancelled polls.
    fn begin_queued_turn(&mut self, text: &str) {
        let command = crate::wire::command_id();
        self.translator.turn_sent(command.clone(), text.to_owned());
        self.turn = Some(command.clone());
        self.turn_command = Some(command.clone());
        let params = json!({"sessionId":self.id.to_string(),"commandId":command,"input":crate::skills::input_parts(text, &self.options.commands)});
        match self.request("turn/start", params, REQUEST_TIMEOUT) {
            Ok(reply) => self.turn_reply = Some(Box::pin(reply)),
            Err(error) => {
                self.turn = None;
                self.ready
                    .extend(self.translator.turn_rejected(&command, &error.to_string()));
            }
        }
    }

    /// Starts a turn on `text`, reserving its command id before awaiting acceptance.
    async fn start_turn(&mut self, text: &str) -> Result<(), SessionError> {
        let command = fresh_id().to_string();
        self.turn = Some(command.clone());
        self.translator.turn_sent(command.clone(), text.to_owned());
        let result = self.call("turn/start", json!({"sessionId":self.id.to_string(),"commandId":command,"input":crate::skills::input_parts(text, &self.options.commands)}), REQUEST_TIMEOUT).await;
        if let Ok(reply) = &result {
            self.accepted_turn(&command, reply);
        }
        if let Err(SessionError::Refused(error)) = &result {
            self.turn = None;
            self.ready
                .extend(self.translator.turn_rejected(&command, error));
        }
        result.map(|_| ()).map_err(SessionError::after_write)
    }
}

impl Outbox for MuseSession {
    /// Returns the queue of events not consumed by the caller.
    fn ready(&mut self) -> &mut VecDeque<Event> {
        &mut self.ready
    }
    /// Writes `message` as one MSP line.
    fn send_value(&self, message: &Value) -> Result<(), SessionError> {
        self.send_line(message.to_string())
    }
}

#[async_trait::async_trait]
impl Session for MuseSession {
    /// Returns this session's server-selected id.
    fn session_id(&self) -> SessionId {
        self.id
    }
    /// Returns the next event, polling children only while work is running.
    async fn next_event(&mut self) -> Option<Event> {
        loop {
            while let Ok(frame) = self.incoming.try_recv() {
                if let Err(error) = self.receive(frame) {
                    tracing::warn!(%error, "Muse event delivery failed");
                }
            }
            self.sync_children();
            if let Some(event) = self.ready.pop_front() {
                return Some(event);
            }
            if self.ended {
                return None;
            }
            if self.turn.is_none() && self.turn_reply.is_none() && self.compact.is_none() && let Some(mut text) = self.queued.pop_front() {
                if is_compact(&text) {
                    self.begin_queued_compact(&text);
                } else {
                    while self.queued.front().is_some_and(|next| !is_compact(next)) {
                        text.push('\n');
                        if let Some(next) = self.queued.pop_front() { text.push_str(&next); }
                    }
                    self.begin_queued_turn(&text);
                }
                continue;
            }
            self.request_goal_page();
            let child_deadline = if self.page_reply.is_none() {
                self.children.deadline()
            } else {
                None
            };
            tokio::select! {
                biased;
                goal = async { match self.goal_reply.as_mut() { Some(reply) => reply.await, None => std::future::pending().await } } => {
                    self.goal_reply = None;
                    let queued = self.incoming.len();
                    for _ in 0..queued {
                        if let Ok(frame) = self.incoming.try_recv() && let Err(error) = self.receive(frame) { tracing::warn!(%error,"Muse goal ordering failed"); }
                    }
                    self.finish_goal_page(goal);
                }
                answer = async { match self.compact.as_mut().and_then(|compact| compact.reply.as_mut()) { Some(reply) => reply.await, None => std::future::pending().await } } => {
                    if let Some(compact) = &mut self.compact { compact.reply = None; }
                    match answer {
                        Ok(_) => { if let Some(compact) = &mut self.compact { compact.accepted = true; } self.finish_compact(); }
                        Err(error) => self.reject_compact(error.to_string()),
                    }
                }
                answer = async { match self.turn_reply.as_mut() { Some(reply) => reply.await, None => std::future::pending().await } } => {
                    self.turn_reply = None;
                    let command = self.turn_command.take();
                    if let (Ok(reply), Some(command)) = (&answer, &command) { self.accepted_turn(command, reply); }
                    if let Err(SessionError::Refused(error)) = answer && let Some(command) = command {
                        self.ready.extend(self.translator.turn_rejected(&command, &error));
                        if self.turn.as_ref() == Some(&command) { self.turn = None; }
                    }
                }
                frame = self.incoming.recv() => {
                    if let Some(frame) = frame {
                        if let Err(error) = self.receive(frame) { tracing::warn!(%error,"Muse event delivery failed"); }
                    } else {
                        self.ended = true;
                        self.fail_compact("Muse stdout closed");
                        for text in std::mem::take(&mut self.queued) { self.ready.push_back(ensemblr_harness::build::untaken_replay(&self.id.to_string(), &text)); }
                        self.ready.extend(self.translator.exited("Muse stdout closed"));
                        self.ready.extend(self.gate.closed());
                    }
                }
                event = self.gate.next_event() => return Some(event),
                page = async { match self.page_reply.as_mut() { Some(reply) => reply.await, None => std::future::pending().await } } => {
                    self.page_reply = None;
                    self.finish_page(&page.0, page.1);
                }
                () = ensemblr_harness::wait_until(child_deadline) => {
                    self.poll_children();
                }
            }
        }
    }
    /// Queues `text` behind a running turn, or starts one immediately.
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        if self.ended {
            return Err(SessionError::Exited);
        }
        if self.turn.is_some() || self.compact.is_some() || !self.queued.is_empty() {
            self.queued.push_back(text.to_owned());
            Ok(())
        } else if is_compact(text) {
            self.start_compact(text).await
        } else {
            self.start_turn(text).await
        }
    }
    /// Steers `text` into the current turn, refusing when the turn has ended.
    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        if is_compact(text) {
            return Err(SessionError::Refused("Manual compaction must wait for the current turn".into()));
        }
        let turn = self
            .turn
            .clone()
            .ok_or_else(|| SessionError::Refused("The Muse turn has ended".into()))?;
        let command = crate::wire::command_id();
        self.translator.turn_sent(command.clone(), text.to_owned());
        let answer = self.call("turn/steer", json!({"commandId":command,"sessionId":self.id.to_string(),"expectedTurnId":turn,"input":crate::skills::input_parts(text, &self.options.commands)}), REQUEST_TIMEOUT).await;
        if matches!(&answer, Err(SessionError::Refused(_))) {
            self.translator.forget_sent(&command);
        }
        answer.map(|_| ()).map_err(SessionError::after_write)
    }
    /// Returns an unavailable bundled Factory command in `text`.
    fn unavailable_command<'a>(&self, text: &'a str) -> Option<&'a str> {
        let command = ensemblr_harness::factory_command(text)?;
        (!self
            .options
            .commands
            .iter()
            .any(|known| known.name == command))
        .then_some(command)
    }
    /// Interrupts the current turn and discards queued messages.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        self.queued.clear();
        let Some(turn) = self.turn.clone() else {
            return Ok(());
        };
        self.gate.turn_ended();
        self.translator.interrupt_sent();
        self.call(
            "turn/interrupt",
            json!({"sessionId":self.id.to_string(),"turnId":turn}),
            REQUEST_TIMEOUT,
        )
        .await
        .map(|_| ())
    }
    /// Stops background task or child `id`.
    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        self.stop_work(id).await
    }
    /// Requests the bounded output tail of task `id` without holding the Session.
    fn request_background_output(
        &mut self,
        id: &str,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        self.output(id)
    }
    /// Applies goal `change`, refusing token budgets Muse does not support.
    async fn change_goal(
        &mut self,
        change: ensemblr_harness::GoalChange,
    ) -> Result<(), SessionError> {
        self.goal(&change).await
    }
    /// Reports native goals and individually managed background work.
    fn capabilities(&self) -> SessionCapabilities {
        SessionCapabilities {
            goal: ensemblr_harness::GoalCapability::Native,
            goal_budget: false,
            stop_background: true,
            read_output: true,
            interrupt_spares_background: false,
        }
    }
    /// Reports that denials reach the model.
    fn refusal_reaches_model(&self) -> bool {
        true
    }
    /// Reports whether stdout has ended.
    fn retired(&self) -> bool {
        self.ended
    }
    /// Sets `model` for future turns after validating its name.
    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        if let Some(model) = model {
            Model::new(model).map_err(|error| SessionError::InvalidModel(error.to_string()))?;
        }
        let selected = model
            .or_else(|| ensemblr_harness::default_model(&self.options.models))
            .ok_or_else(|| SessionError::Refused("Muse did not advertise a default model".into()))?
            .to_owned();
        self.call(
            "session/setModel",
            json!({"sessionId":self.id.to_string(),"model":{"modelId":selected}}),
            REQUEST_TIMEOUT,
        )
        .await?;
        self.translator.set_model(selected);
        Ok(())
    }
    /// Sets reasoning effort `level` for future turns.
    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        self.call(
            "session/setReasoningEffort",
            json!({"sessionId":self.id.to_string(),"reasoningEffort":level.word()}),
            REQUEST_TIMEOUT,
        )
        .await
        .map(|_| ())
    }
    /// Returns the last advertised options.
    fn options(&self) -> &SessionOptions {
        &self.options
    }
    /// Returns no generated title for `description`: Muse only makes random names.
    fn request_title(&mut self, _description: &str) -> Result<PendingTitle, SessionError> {
        Ok(Box::pin(std::future::ready(Ok(None))))
    }
    /// Requests an independent inventory reply.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        self.mcp_status()
    }
    /// Answers gate or question `request` with `decision`.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        if self.gate.answer(request, &decision) {
            if self.gate.take_interrupt() {
                self.interrupt().await?;
            }
            return Ok(());
        }
        self.answer_question(request, decision).await
    }
    /// Reaps an exited process and returns whether it has ended.
    fn has_exited(&mut self) -> bool {
        self.process.has_exited()
    }
    /// Closes stdin and waits for the process group to end.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        self.process.stop().await
    }
    /// Terminates the process group and waits for it to end.
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
        self.process.terminate().await
    }
}

impl std::fmt::Debug for MuseSession {
    /// Formats the Session identity without exposing pending request payloads.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MuseSession")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Drop for MuseSession {
    /// Stops the stdout task when the Session is dropped.
    fn drop(&mut self) {
        self.reader.abort();
        ensemblr_harness::lock(&self.waiting).take();
    }
}

#[cfg(test)]
#[path = "fake_muse.rs"]
mod tests;
