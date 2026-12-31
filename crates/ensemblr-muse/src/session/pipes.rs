//! Correlated replies and cancel-safe stdout delivery.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_harness::{Forget, Lines, SessionError, await_reply, lock};
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};

use super::MuseSession;

/// Outstanding RPC replies; `None` means stdout has closed.
pub(super) type Waiting = Option<HashMap<u64, oneshot::Sender<Result<Value, SessionError>>>>;

/// Routes replies from `stdout` to `waiting`, preserving other frames in `incoming`.
pub(super) async fn read_stdout(
    mut stdout: Lines<ChildStdout>,
    incoming: mpsc::UnboundedSender<Value>,
    waiting: Arc<Mutex<Waiting>>,
) {
    while let Some(line) = stdout.next_line().await {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            tracing::warn!("skipping malformed Muse frame");
            continue;
        };
        if message.get("method").is_none()
            && let Some(id) = message.get("id").and_then(Value::as_u64)
            && let Some(sender) = lock(&waiting).as_mut().and_then(|map| map.remove(&id))
        {
            let answer = match message.get("error") {
                Some(error) => Err(SessionError::Refused(error.to_string())),
                None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
            };
            drop(sender.send(answer));
        } else if incoming.send(message).is_err() {
            break;
        }
    }
    lock(&waiting).take();
}

impl MuseSession {
    /// Sends `method` with `params` and returns a detached reply bounded by `timeout`.
    pub(super) fn request(
        &mut self,
        method: &str,
        mut params: Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let id = self.next_id;
        self.next_id += 1;
        if params.get("commandId").is_none() {
            params = crate::wire::command(params);
        }
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting)
            .as_mut()
            .ok_or(SessionError::Exited)?
            .insert(id, sender);
        let forget = Forget::new(Arc::clone(&self.waiting), id);
        self.send_line(crate::wire::request(id, method, params))?;
        Ok(async move {
            let _forget = forget;
            await_reply(answer, timeout).await?
        })
    }

    /// Sends `method` and `params`, servicing wire hooks and notifications until `timeout`.
    pub(crate) async fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
        let reply = self.request(method, params, timeout)?;
        tokio::pin!(reply);
        loop {
            tokio::select! {
                biased;
                frame = self.incoming.recv() => {
                    let Some(frame) = frame else { return reply.await; };
                    self.receive(frame)?;
                }
                answer = &mut reply => return answer,
                event = self.gate.next_event() => self.ready.push_back(event),
            }
        }
    }
}
