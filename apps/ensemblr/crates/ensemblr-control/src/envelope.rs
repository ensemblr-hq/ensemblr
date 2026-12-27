//! What an op answers (ADR 0111): `{ok: true, result}`, or the envelope
//! `{ok: false, code, error}` with one of nine codes; a refused merge adds
//! its `refusal`, for the app's own card. Every envelope is an
//! HTTP 200 (Q2); only the transport answers otherwise. `error` is English
//! for the model (ADR 0115: model-facing text stays English) and ends with
//! what to do instead.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Why an op failed, as the agent reads it (kebab-case on the wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    /// The arguments don't fit the op's schema or its cross-field rules.
    InvalidArgs,
    /// The caller may not use this op, or not on this target.
    DeniedScope,
    /// The Permission mode refused it, or the user declined.
    DeniedPermission,
    /// A lifetime or open-at-once budget is spent.
    DeniedQuota,
    /// A per-minute budget is spent.
    DeniedRate,
    /// What it names doesn't exist, or isn't available in this build.
    NotFound,
    /// It collides with something already there.
    Conflict,
    /// It outlasted the dispatch deadline; its effect may still land.
    Timeout,
    /// Ensemblr failed.
    Internal,
}

/// A refusal or failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// Why, as a code.
    pub code: Code,
    /// What the agent is told.
    pub error: String,
    /// The refusal as data, its own code and what it names, which the app
    /// words in the user's language.
    pub refusal: Option<Value>,
}

impl Envelope {
    /// `code`, telling the agent `error`.
    #[must_use]
    pub fn new(code: Code, error: impl Into<String>) -> Self {
        Self {
            code,
            error: error.into(),
            refusal: None,
        }
    }

    /// Returns the envelope with `refusal`, the same refusal as data.
    #[must_use]
    pub fn with_refusal(self, refusal: Value) -> Self {
        Self {
            refusal: Some(refusal),
            ..self
        }
    }

    /// The envelope as it goes on the wire: `{ok: false, code, error}`, with
    /// its `refusal` when it has one.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match &self.refusal {
            None => json!({"ok": false, "code": self.code, "error": self.error}),
            Some(refusal) => json!({
                "ok": false, "code": self.code, "error": self.error, "refusal": refusal,
            }),
        }
    }
}

/// What a handler answers: its result, or why not.
pub type Reply = Result<Value, Envelope>;

/// `reply` as it goes on the wire: `{ok: true, result}` or the envelope.
#[must_use]
pub fn wire(reply: &Reply) -> Value {
    match reply {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(envelope) => envelope.to_json(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Code, Envelope, wire};

    #[test]
    fn the_envelope_is_ok_false_with_a_kebab_code() {
        let refused = Envelope::new(Code::DeniedScope, "Not yours.");
        assert_eq!(
            wire(&Err(refused)),
            json!({"ok": false, "code": "denied-scope", "error": "Not yours."})
        );
        let merge = Envelope::new(Code::Conflict, "Clashes.");
        let why = json!({"code": "conflicts", "files": ["a.rs"]});
        assert_eq!(
            wire(&Err(merge.with_refusal(why.clone()))),
            json!({"ok": false, "code": "conflict", "error": "Clashes.", "refusal": why})
        );
        assert_eq!(
            wire(&Ok(json!({"focused": true}))),
            json!({"ok": true, "result": {"focused": true}})
        );
    }
}
