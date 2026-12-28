//! [`FakeSession`]: one session playing one script on its schedule.
//!
//! The player ([`crate::player`]) says what happens and at which offset
//! from the turn's start; the session waits for each offset and hands the
//! event out. [`Session::next_event`] changes nothing before its only
//! waits end, and an event leaves `ready` only when it is returned, so a
//! caller may drop that future at any point and lose nothing.

use std::collections::VecDeque;
use std::future::{pending, ready};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::{
    Event, Exit, Goal, GoalCapability, GoalChange, GoalStatus, ModelOption, Output,
    PendingMcpStatus, PendingTitle, PermissionDecision, PermissionRequestId, RateLimit, Session,
    SessionCapabilities, SessionError, SessionOptions, SpawnSettings, Turns, build,
    factory_command,
};
use serde_json::Map;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, sleep_until};

use crate::player::{Item, Player};
use crate::script::Script;
use crate::script::errors::ControlFailure;
use crate::stamp::monotonic_nanos;
use crate::{FakeCall, FakeConfig};

/// Slow mode's lock, one for the whole process: while a session holds it
/// for its stall, no other session hands out an event.
static STALL: Mutex<()> = Mutex::const_new(());

/// How a session that didn't crash exits.
const EXITED: Exit = Exit {
    code: Some(0),
    stderr: String::new(),
};

/// How many words of a description a title keeps.
const TITLE_WORDS: usize = 5;

/// A session playing one script. Dropping it ends it.
#[derive(Debug)]
pub struct FakeSession {
    /// What settings requests fail with for this script.
    control_failure: Option<ControlFailure>,
    /// The Factory commands this script says it can't run.
    unavailable_commands: Vec<String>,
    id: SessionId,
    options: SessionOptions,
    config: Arc<FakeConfig>,
    player: Player,
    /// The current goal, set by scripted events or native changes.
    goal: Option<Goal>,
    /// Events due and not handed out yet.
    ready: VecDeque<Event>,
    /// The player's next item, taken from it and not due yet.
    upcoming: Option<Item>,
    /// When the turn that plays started.
    start: Instant,
    /// Messages sent while a turn runs.
    waiting: Vec<String>,
    /// How the Harness exited, once it has.
    exit: Option<Exit>,
    /// The turns its conversation holds that a branch could fork after;
    /// a resumed or branched session starts with one.
    turns: u64,
    /// The control call in flight (`FakeConfig::control_calls`), cut off
    /// when the session goes or the turn is interrupted.
    control: Option<ControlCall>,
}

/// Returns the usage window's `status` with its absolute reset `resets_in_s` seconds from now.
fn rate_window(status: String, window: String, resets_in_s: u64) -> Event {
    let resets_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|now| now.checked_add(Duration::from_secs(resets_in_s)))
        .and_then(|reset| i64::try_from(reset.as_millis()).ok());
    Event::RateLimit(RateLimit {
        status,
        resets_at,
        window: Some(window),
        utilization: None,
        extra: Map::new(),
    })
}

/// A control call on its own task: dropping it hangs up, as a Harness's
/// MCP client does when its process ends.
#[derive(Debug)]
struct ControlCall(JoinHandle<(String, bool)>);

impl Drop for ControlCall {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl FakeSession {
    /// `id` playing `script` as `settings` start it: in their working
    /// directory, its tool calls gated when they ask for it.
    pub(crate) fn new(
        id: SessionId,
        script: &Script,
        settings: &SpawnSettings,
        config: Arc<FakeConfig>,
        history: bool,
    ) -> Self {
        let player = Player::new(
            id.to_string(),
            Arc::new(script.clone()),
            settings.working_directory.display().to_string(),
            &config,
            settings.gate_tool_calls,
        )
        .with_environment(settings.environment.clone());
        Self {
            control_failure: script.control_failure.clone(),
            unavailable_commands: script.unavailable_commands.clone(),
            id,
            options: SessionOptions {
                models: vec![ModelOption {
                    value: script.name.clone(),
                    display_name: script.name.clone(),
                    description: String::new(),
                    extra: Map::new(),
                }],
                commands: Vec::new(),
            },
            config,
            player,
            goal: None,
            ready: VecDeque::new(),
            upcoming: None,
            start: Instant::now(),
            waiting: Vec::new(),
            exit: None,
            turns: u64::from(history),
            control: None,
        }
    }

    /// Queues `warning`, when present, before the first output of this branch.
    pub(crate) fn with_startup_warning(
        mut self,
        warning: Option<ensemblr_harness::HarnessWarning>,
    ) -> Self {
        if let Some(warning) = warning {
            self.ready.push_back(Event::Warning(warning));
        }
        self
    }

    /// Writes `call` down, if the config keeps a journal.
    fn note(&self, call: FakeCall) {
        if let Some(journal) = &self.config.journal {
            journal.push(call);
        }
    }

    /// Checks whether the fixture should report an exit for the next delivery.
    fn delivery_exited(&self) -> bool {
        self.config
            .journal
            .as_ref()
            .is_some_and(crate::FakeJournal::take_delivery_exit)
    }

    /// When the next thing happens: the next item, or a permission request
    /// timing out. `None` while no turn plays.
    fn deadline(&mut self) -> Option<Instant> {
        if self.upcoming.is_none() {
            self.upcoming = self.player.next();
        }
        let at = match &self.upcoming {
            Some(item) => item.at(),
            None => self.player.asking_until()?,
        };
        self.start.checked_add(at)
    }

    /// The deadline has come: the upcoming item happens, or the permission
    /// request times out. Goal events update the current goal. A turn that
    /// ends starts the messages that waited.
    fn arrive(&mut self) {
        match self.upcoming.take() {
            Some(Item::Event(_, event)) => {
                if let Event::Goal(goal) = &event {
                    self.goal.clone_from(goal);
                }
                self.ready.push_back(event);
                if self.is_idle() {
                    self.start_waiting(&mut Vec::new());
                }
            }
            Some(Item::RateWindow {
                status,
                window,
                resets_in_s,
                ..
            }) => {
                self.ready
                    .push_back(rate_window(status, window, resets_in_s));
            }
            Some(Item::Exit(_, exit)) => self.exit = Some(exit),
            None => self.player.time_out(),
        }
    }
}

/// Slow mode: holds the process-wide lock for `stall`.
async fn hold(stall: Duration) {
    let _held = STALL.lock().await;
    sleep(stall).await;
}

impl Turns for FakeSession {
    fn is_idle(&self) -> bool {
        self.exit.is_none() && self.upcoming.is_none() && self.player.is_idle()
    }

    fn waiting(&mut self) -> &mut Vec<String> {
        &mut self.waiting
    }

    fn start_turn(&mut self, text: String, _out: &mut Vec<Output>) {
        // Taken together, so stamps and deadlines count from one moment.
        self.start = Instant::now();
        // Where a branch at this prompt forks, when the fake branches: after
        // the turn before it.
        let point =
            (self.config.branches && self.turns > 0).then(|| format!("{}/{}", self.id, self.turns));
        self.turns += 1;
        self.player
            .start_turn(&text, monotonic_nanos(), point.as_deref());
    }
}

#[async_trait::async_trait]
impl Session for FakeSession {
    /// Returns whether denial text reaches this driver's model.
    fn refusal_reaches_model(&self) -> bool {
        true
    }

    /// Returns whether this process has been retired and must start no turn.
    fn retired(&self) -> bool {
        false
    }

    /// Returns the conversation id this Session holds.
    fn session_id(&self) -> SessionId {
        self.id
    }

    /// Returns the next event, or `None` after the process ends; cancellation loses no event.
    async fn next_event(&mut self) -> Option<Event> {
        loop {
            if !self.ready.is_empty() {
                if let Some(stall) = self.config.stall {
                    hold(stall).await;
                }
                return self.ready.pop_front();
            }
            if self.exit.is_some() {
                return None;
            }
            if let Some(call) = &mut self.control {
                let answered = (&mut call.0).await;
                self.control = None;
                let (text, failed) = answered.unwrap_or_else(|_| {
                    (
                        r#"{"ok":false,"code":"internal","error":"The call was lost."}"#.to_owned(),
                        true,
                    )
                });
                self.player
                    .control_answered(text, failed, self.start.elapsed());
                continue;
            }
            let Some(deadline) = self.deadline() else {
                if let Some((endpoint, request)) = self.player.control_request() {
                    let task = tokio::spawn(crate::control::invoke(endpoint, request));
                    self.control = Some(ControlCall(task));
                    continue;
                }
                return pending().await;
            };
            if deadline > Instant::now() {
                sleep_until(deadline).await;
            }
            self.arrive();
        }
    }

    /// Records `text` and starts a fixture turn unless delivery reports an exit.
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        self.note(FakeCall::Send {
            session: self.id,
            text: text.to_owned(),
        });
        if self.exit.is_some() || self.delivery_exited() {
            Err(SessionError::Exited)
        } else {
            let _nothing_to_write = self.user_message(text);
            Ok(())
        }
    }

    /// The Factory command `text` opens with, when the script names it in
    /// `unavailable_commands`; `None` otherwise.
    fn unavailable_command<'a>(&self, text: &'a str) -> Option<&'a str> {
        factory_command(text)
            .filter(|command| self.unavailable_commands.iter().any(|name| name == command))
    }

    /// Takes `text` into the turn that runs, as Claude Code does: its
    /// replay comes next, and the turn goes on. With `steers` off, a turn
    /// that runs refuses it; with none running it starts one.
    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        self.note(FakeCall::Steer {
            session: self.id,
            text: text.to_owned(),
        });
        if self
            .config
            .journal
            .as_ref()
            .is_some_and(crate::FakeJournal::take_lost_reply)
        {
            let (sender, answer) = tokio::sync::oneshot::channel::<()>();
            drop(sender);
            return ensemblr_harness::await_reply(answer, Duration::from_secs(1)).await;
        }
        if self.exit.is_some() || self.delivery_exited() {
            Err(SessionError::Exited)
        } else if self.is_idle() {
            let _nothing_to_write = self.user_message(text);
            Ok(())
        } else if self.config.steers {
            self.ready
                .push_back(build::replay(&self.id.to_string(), text));
            Ok(())
        } else {
            Err(SessionError::Refused(
                "this turn can't be steered".to_owned(),
            ))
        }
    }

    /// Interrupts the current or not-yet-started turn, or returns the control failure.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        if self.exit.is_some() {
            Err(SessionError::Exited)
        } else {
            if self.player.plays() {
                self.upcoming = None;
                self.control = None;
                self.player.interrupt(self.start.elapsed());
            }
            Ok(())
        }
    }

    /// Stops background work identified by `id`, or returns the control failure.
    async fn stop_background(&mut self, _id: &str) -> Result<(), SessionError> {
        Ok(())
    }

    /// Reports the goal control selected for this fake session.
    fn capabilities(&self) -> SessionCapabilities {
        SessionCapabilities {
            goal: self.config.goal,
            ..SessionCapabilities::default()
        }
    }

    /// Applies a native goal change and schedules its confirmation.
    ///
    /// # Errors
    ///
    /// Returns an error if the Harness exited, native control is disabled,
    /// or a pause or resume has no current goal.
    async fn change_goal(&mut self, change: GoalChange) -> Result<(), SessionError> {
        if self.exit.is_some() {
            return Err(SessionError::Exited);
        }
        if self.config.goal != GoalCapability::Native {
            return Err(SessionError::Refused(
                "native goal changes are unsupported".to_owned(),
            ));
        }
        let goal = match change {
            GoalChange::Set {
                objective,
                token_budget,
            } => Some(Goal {
                objective,
                status: GoalStatus::Active,
                iterations: None,
                last_reason: None,
                tokens_used: None,
                token_budget,
                elapsed_secs: None,
            }),
            GoalChange::Clear => None,
            GoalChange::Pause | GoalChange::Resume => {
                let Some(current) = self.goal.clone() else {
                    return Err(SessionError::Refused("there is no active goal".to_owned()));
                };
                let status = if matches!(change, GoalChange::Pause) {
                    GoalStatus::Paused
                } else {
                    GoalStatus::Active
                };
                Some(Goal { status, ..current })
            }
        };
        self.goal.clone_from(&goal);
        self.ready.push_back(Event::Goal(goal));
        Ok(())
    }

    /// Applies `_model` or returns the scripted control failure.
    async fn set_model(&mut self, _model: Option<&str>) -> Result<(), SessionError> {
        self.control_failure
            .as_ref()
            .map_or(Ok(()), |failure| Err(failure.error()))
    }

    /// Applies `_level` or returns the scripted control failure.
    async fn set_thinking_level(&mut self, _level: ThinkingLevel) -> Result<(), SessionError> {
        self.control_failure
            .as_ref()
            .map_or(Ok(()), |failure| Err(failure.error()))
    }

    /// Returns the models and commands offered by this Session.
    fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Requests a title for `description`, returning a detached reply or a request failure.
    fn request_title(&mut self, description: &str) -> Result<PendingTitle, SessionError> {
        let words: Vec<&str> = description.split_whitespace().take(TITLE_WORDS).collect();
        let title = (!words.is_empty()).then(|| words.join(" "));
        Ok(Box::pin(ready(Ok(title))))
    }

    /// Requests the loaded MCP servers, returning a detached reply or a request failure.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let disconnected = self
            .config
            .journal
            .as_ref()
            .is_some_and(crate::FakeJournal::plan_disconnected);
        Ok(Box::pin(ready(Ok(vec![
            ensemblr_harness::McpServerStatus {
                name: "ensemblr".to_owned(),
                state: if disconnected {
                    ensemblr_harness::McpServerState::Failed
                } else {
                    ensemblr_harness::McpServerState::Connected
                },
                error: None,
                error_code: None,
                scope: None,
                source: None,
                config: ensemblr_harness::McpServerConfig::Other { kind: None },
                tools: Vec::new(),
            },
        ]))))
    }

    /// Answers `request` with `decision`, or returns an unknown-request or transport failure.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        if self.player.permission() == Some(request) {
            self.player.answer(&decision, self.start.elapsed());
            Ok(())
        } else {
            Err(SessionError::UnknownPermissionRequest(request.clone()))
        }
    }

    /// Returns whether this Session's process has exited.
    fn has_exited(&mut self) -> bool {
        self.exit.is_some()
    }

    /// Stops the process and returns its exit or a process failure; the caller drops the Session next.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        Ok(self.exit.clone().unwrap_or(EXITED))
    }

    /// Terminates the process group and returns its exit or a failure; the caller drops the Session next.
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
        self.stop().await
    }
}

#[cfg(test)]
mod tests;
