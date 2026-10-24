//! [`FakeSession`]: one session playing one script.
//!
//! Step 0 of phase 5 ships a stand-in that answers every message at once
//! with the same short turn (the replay, `Init`, a text block "ok" and a
//! `Result`), so the daemon can be built against it. Part A replaces it
//! with the player: the script's steps on their schedule.

use std::collections::VecDeque;
use std::future::{Future, ready};
use std::path::Path;
use std::sync::Arc;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::build::{self, Ending};
use ensemblr_harness::{
    AssistantMessage, ContentBlock, Delta, Event, Exit, Init, Message, MessageDelta, ModelOption,
    PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode, PermissionRequestId,
    Session, SessionError, SessionOptions, StreamEvent,
};
use serde_json::Map;

use crate::FakeConfig;
use crate::script::Script;

/// How the stand-in's process ends.
const EXITED: Exit = Exit {
    code: Some(0),
    stderr: String::new(),
};

/// A session playing one script. Dropping it ends it.
#[derive(Debug)]
pub struct FakeSession {
    id: SessionId,
    /// The script's name, which is also the model it reports.
    script: String,
    cwd: String,
    options: SessionOptions,
    /// Events made but not handed out yet.
    ready: VecDeque<Event>,
    #[expect(dead_code, reason = "step 0: part A's player plays from it")]
    config: Arc<FakeConfig>,
}

impl FakeSession {
    pub(crate) fn new(id: SessionId, script: &Script, cwd: &Path, config: Arc<FakeConfig>) -> Self {
        Self {
            id,
            script: script.name.clone(),
            cwd: cwd.display().to_string(),
            options: SessionOptions {
                models: vec![ModelOption {
                    value: script.name.clone(),
                    display_name: script.name.clone(),
                    description: String::new(),
                    extra: Map::new(),
                }],
                commands: Vec::new(),
            },
            ready: VecDeque::new(),
            config,
        }
    }

    /// The stand-in's turn on `text`.
    fn play(&mut self, text: &str) {
        let session = self.id.to_string();
        let partial = |event| build::partial(&session, event);
        let turn = [
            build::replay(&session, text),
            Event::Init(Init {
                session_id: session.clone(),
                cwd: self.cwd.clone(),
                model: self.script.clone(),
                permission_mode: "default".to_owned(),
                claude_code_version: String::new(),
                tools: Vec::new(),
                mcp_servers: Vec::new(),
                slash_commands: Vec::new(),
                extra: Map::new(),
            }),
            partial(StreamEvent::MessageStart {
                message: self.message(Vec::new()),
                extra: Map::new(),
            }),
            partial(StreamEvent::ContentBlockStart {
                index: 0,
                content_block: ContentBlock::text(""),
                extra: Map::new(),
            }),
            partial(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: Delta::Text {
                    text: "ok".to_owned(),
                    extra: Map::new(),
                },
                extra: Map::new(),
            }),
            Event::Assistant(AssistantMessage {
                message: self.message(vec![ContentBlock::text("ok")]),
                parent_tool_use_id: None,
                session_id: session.clone(),
                error: None,
                extra: Map::new(),
            }),
            partial(StreamEvent::ContentBlockStop {
                index: 0,
                extra: Map::new(),
            }),
            partial(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason: Some("end_turn".to_owned()),
                    extra: Map::new(),
                },
                extra: Map::new(),
            }),
            partial(StreamEvent::MessageStop { extra: Map::new() }),
            build::result(
                &session,
                Ending {
                    completed: true,
                    error: None,
                    text: Some("ok".to_owned()),
                    duration_ms: 0,
                    model: &self.script,
                    window: None,
                },
            ),
        ];
        self.ready.extend(turn);
    }

    fn message(&self, content: Vec<ContentBlock>) -> Message {
        Message {
            id: "msg-1".to_owned(),
            model: self.script.clone(),
            content,
            stop_reason: None,
            extra: Map::new(),
        }
    }
}

impl Session for FakeSession {
    fn session_id(&self) -> SessionId {
        self.id
    }

    async fn next_event(&mut self) -> Option<Event> {
        match self.ready.pop_front() {
            Some(event) => Some(event),
            None => std::future::pending().await,
        }
    }

    fn send_user_message(
        &mut self,
        text: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.play(text);
        ready(Ok(()))
    }

    fn interrupt(&mut self) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    fn stop_background(
        &mut self,
        _id: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    fn set_permission_mode(
        &mut self,
        _mode: PermissionMode,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    fn set_model(
        &mut self,
        _model: Option<&str>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    fn set_thinking_level(
        &mut self,
        _level: ThinkingLevel,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    fn options(&self) -> &SessionOptions {
        &self.options
    }

    fn request_title(&mut self, _description: &str) -> Result<PendingTitle, SessionError> {
        Ok(Box::pin(ready(Ok(None))))
    }

    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        Ok(Box::pin(ready(Ok(Vec::new()))))
    }

    fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        _decision: PermissionDecision,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Err(SessionError::UnknownPermissionRequest(request.clone())))
    }

    fn has_exited(&mut self) -> bool {
        false
    }

    fn stop(self) -> impl Future<Output = Result<Exit, SessionError>> + Send {
        ready(Ok(EXITED))
    }

    fn terminate(self) -> impl Future<Output = Result<Exit, SessionError>> + Send {
        ready(Ok(EXITED))
    }
}
