//! `POST /invoke` (phase 12's §3.4): `{op, args}` → `{ok: true, result}`
//! or the envelope, both 200. A body that isn't JSON, or names no op of
//! the table, is 400 before anything runs. A blocking op holds the answer
//! with no heartbeat: the Pi extension's request has no timeout.

use std::sync::Arc;
use std::time::Instant;

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::Value;

use super::{App, bad_request, json, run};
use crate::args;
use crate::envelope::wire;
use crate::op::Op;
use crate::origin::Origin;
use crate::policy;

/// Answers one `/invoke` call from `origin` on `app`, reading JSON `body`.
/// Returns the HTTP response, including argument or dispatch refusals.
pub(super) async fn answer(app: &App, origin: Arc<Origin>, body: &[u8]) -> Response {
    let read = Instant::now();
    let Ok(Value::Object(mut call)) = serde_json::from_slice::<Value>(body) else {
        return bad_request("The body must be a JSON object: {\"op\": …, \"args\": {…}}.");
    };
    let Some(op) = call
        .get("op")
        .and_then(Value::as_str)
        .and_then(Op::from_name)
    else {
        return bad_request("`op` must name a control op, in camelCase.");
    };
    let arguments = call.remove("args").unwrap_or(Value::Null);
    let parsed = policy::withheld(&app.dispatch.audience(&origin), op, origin.spelling)
        .and_then(|()| args::parse(op, arguments.clone()));
    let reply = match parsed {
        Ok(parsed) => run(app, origin, parsed, arguments).await,
        Err(refused) => Err(refused),
    };
    let response = json(StatusCode::OK, &wire(&reply));
    app.stats.answered(op, read.elapsed());
    response
}
