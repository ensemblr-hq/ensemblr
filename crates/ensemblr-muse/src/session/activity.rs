//! Goals, task control and detached output requests.

use ensemblr_harness::{
    BackgroundOutput, GoalChange, PendingBackgroundOutput, PermissionDecision, PermissionRequestId,
    SessionError,
};
use serde_json::json;

use super::{MuseSession, REQUEST_TIMEOUT};
use crate::wire::with;

impl MuseSession {
    /// Applies goal `change`, rejecting unsupported budgets before writing.
    pub(super) async fn goal(&mut self, change: &GoalChange) -> Result<(), SessionError> {
        let mut params = json!({"sessionId":self.id.to_string()});
        let method = match change {
            GoalChange::Set {
                token_budget: Some(_),
                ..
            } => {
                return Err(SessionError::Refused(
                    "Muse goals do not support token budgets".into(),
                ));
            }
            GoalChange::Set { objective, .. } => {
                params = with(params, "objective", objective.as_str());
                "goal/set"
            }
            GoalChange::Pause => "goal/pause",
            GoalChange::Resume => "goal/resume",
            GoalChange::Clear => "goal/clear",
        };
        self.call(method, params, REQUEST_TIMEOUT).await?;
        Ok(())
    }

    /// Stops task or child `id`, selecting the corresponding MSP operation.
    pub(super) async fn stop_work(&mut self, id: &str) -> Result<(), SessionError> {
        let params = if let Some(child) = self.translator.subagent_id(id) {
            (
                "subagent/stop",
                json!({"sessionId":self.id.to_string(),"subagentId":child}),
            )
        } else {
            (
                "task/stop",
                json!({"sessionId":self.id.to_string(),"taskId":id}),
            )
        };
        self.call(params.0, params.1, REQUEST_TIMEOUT)
            .await
            .map(|_| ())
    }

    /// Requests up to 128 KiB from task `id`, returning an independent reply.
    pub(super) fn output(&mut self, id: &str) -> Result<PendingBackgroundOutput, SessionError> {
        let reply = self.request(
            "task/readTail",
            json!({"sessionId":self.id.to_string(),"taskId":id}),
            REQUEST_TIMEOUT,
        )?;
        Ok(Box::pin(async move {
            let answer = reply.await?;
            let text = answer
                .get("tail")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let start = text.len().saturating_sub(131_072);
            let start = (start..=text.len())
                .find(|&at| text.is_char_boundary(at))
                .unwrap_or(text.len());
            Ok(BackgroundOutput {
                text: text.get(start..).unwrap_or_default().to_owned(),
                total_bytes: answer
                    .get("totalBytes")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(text.len() as u64),
                truncated: start > 0
                    || answer
                        .get("truncated")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false),
            })
        }))
    }

    /// Schedules a bounded backward goal lookup without holding Session opening or event delivery.
    pub(super) fn request_goal_page(&mut self) {
        if !self.goal_scanning || self.goal_reply.is_some() {
            return;
        }
        if self.goal_pages >= 8 {
            self.goal_scanning = false;
            return;
        }
        let mut params =
            json!({"sessionId":self.id.to_string(),"direction":"backward","limit":1000});
        if let Some(cursor) = &self.goal_cursor {
            params = with(params, "cursor", cursor.as_str());
        }
        self.goal_pages += 1;
        match self.request("view/page", params, std::time::Duration::from_secs(5)) {
            Ok(reply) => self.goal_reply = Some(Box::pin(reply)),
            Err(error) => {
                self.goal_scanning = false;
                tracing::warn!(%error,"Muse goal lookup failed");
            }
        }
    }

    /// Applies only the newest historical goal in `reply`; live goal notifications always win.
    pub(super) fn finish_goal_page(&mut self, reply: Result<serde_json::Value, SessionError>) {
        if !self.goal_scanning {
            return;
        }
        let reply = match reply {
            Ok(reply) => reply,
            Err(error) => {
                self.goal_scanning = false;
                tracing::warn!(%error,"Muse goal lookup failed");
                return;
            }
        };
        if let Some(goal) = reply
            .get("events")
            .and_then(serde_json::Value::as_array)
            .and_then(|events| {
                events.iter().rev().find(|event| {
                    event.get("method").and_then(serde_json::Value::as_str)
                        == Some("session/goalChanged")
                })
            })
        {
            self.goal_scanning = false;
            if let Some(params) = goal.get("params") {
                self.translate_notification("session/goalChanged", params);
            }
            return;
        }
        self.goal_cursor = reply
            .get("nextCursor")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        if self.goal_cursor.is_none() {
            self.goal_scanning = false;
        }
    }

    /// Answers question `request` with `decision`, or refuses an unknown id.
    pub(super) async fn answer_question(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let (method, params) = self
            .translator
            .answer(request, &decision)
            .ok_or_else(|| SessionError::UnknownPermissionRequest(request.clone()))?;
        self.call(method, params, REQUEST_TIMEOUT).await?;
        self.translator.acknowledge_answer(request);
        Ok(())
    }
}
