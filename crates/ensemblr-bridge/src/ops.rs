//! The operations only the Bridge token may call (ADRs 0124, 0126 and 0220), served only
//! over `POST /invoke` as `{"op": <name>, "args": {…}}` with
//! `Authorization: Bearer <Bridge token>`, and answered in the control
//! layer's envelope: `{"ok": true, "result": …}` or `{"ok": false, "code":
//! <kebab-case>, "error": <sentence>}`, always with HTTP 200. A token
//! Ensemblr doesn't know gets 401.
//!
//! - [`MINT`]: a Concierge Task token for one Harness process of one
//!   Concierge Task. It stands for the Concierge Origin, scoped to the
//!   Ensemblr Projects the Task links, and replaces the Task's earlier one,
//!   so a Task holds one at a time.
//! - [`LIST_PROJECTS`]: Ensemblr's Projects, by id and name, for
//!   Concierge's picker of the Projects a Task links.
//! - [`LIST_MEMORIES`]: what Ensemblr's Shared memory holds for all
//!   repositories, for a starting Task's prompt (ADR 0318).
//! - [`RELEASE`]: that token goes, when the process stops.
//! - [`TAKE`]: the long poll that takes `message_concierge`'s messages and
//!   acknowledges the last ones. While one is open, or ended less than
//!   [`GRACE_MS`] ago, a Concierge is connected.
//! - [`APPROVE_SETTINGS`]: one exact app-settings input may run once for
//!   the named Concierge Task token.
//! - [`RENEW`]: a live Concierge Task token's short lease starts again.
//! - [`EXCHANGE_UPDATES`]: the daemons exchange optional available and restarting versions.
//!
//! The arguments are strict (an unknown key is `invalid-args`); the
//! results are read tolerantly, so Ensemblr can add to them.

use std::fmt;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::file::is_token;

/// `mintConciergeToken`.
pub const MINT: &str = "mintConciergeToken";
/// `releaseConciergeToken`.
pub const RELEASE: &str = "releaseConciergeToken";
/// `takeConciergeMessages`.
pub const TAKE: &str = "takeConciergeMessages";
/// `approveConciergeSettings`.
pub const APPROVE_SETTINGS: &str = "approveConciergeSettings";
/// `renewConciergeToken`.
pub const RENEW: &str = "renewConciergeToken";
/// Exchange the two daemons’ available and restarting versions.
pub const EXCHANGE_UPDATES: &str = "exchangeUpdates";
/// `listConciergeProjects`: `listProjects` is the agents' own op.
pub const LIST_PROJECTS: &str = "listConciergeProjects";
/// `listSharedMemories`.
pub const LIST_MEMORIES: &str = "listSharedMemories";

/// The most memories one [`SharedMemories`] holds.
pub const MEMORIES_MAX: usize = 200;
/// The bytes of memory text one [`SharedMemories`] carries: a memory that
/// would pass them, and every one after it, comes without its text.
pub const MEMORY_TEXTS_MAX: usize = 64 * 1024;
/// The longest Task id, in characters.
pub const TASK_MAX: usize = 64;
/// The longest title, in characters.
pub const TITLE_MAX: usize = 120;
/// The most Ensemblr Projects one mint names.
pub const PROJECTS_MAX: usize = 64;
/// The longest Ensemblr Project id, in characters.
pub const PROJECT_ID_MAX: usize = 64;
/// The most Concierge Task tokens live at once: the next mint is
/// `denied-quota`.
pub const LIVE_TOKENS_MAX: usize = 64;
/// How long a Concierge Task token remains live without renewal.
pub const CONCIERGE_LEASE_MS: u64 = 120_000;
/// How long an approved settings input may be consumed once.
pub const SETTINGS_PERMIT_MS: u64 = 120_000;
/// The shortest wait a poll may ask for, in milliseconds.
pub const WAIT_MS_MIN: u32 = 1_000;
/// The longest, which keeps a poll inside the dispatch deadline.
pub const WAIT_MS_MAX: u32 = 60_000;
/// The wait of a poll that names none.
pub const WAIT_MS_DEFAULT: u32 = 25_000;
/// The most acknowledgements one poll carries.
pub const ACKS_MAX: usize = 32;
/// The longest reason an acknowledgement gives, in characters.
pub const ACK_REASON_MAX: usize = 500;
/// The most messages one poll's answer hands over.
pub const TAKE_MAX: usize = 8;
/// The most messages waiting or handed over without acknowledgement: one
/// more is `denied-rate`.
pub const PENDING_MAX: usize = 16;
/// How long after a poll ends a Concierge still counts as connected, in
/// milliseconds: its next poll is on its way.
pub const GRACE_MS: u64 = 5_000;
/// How long a message waits to be acknowledged before its sender is told
/// it failed, in milliseconds.
pub const ACK_TIMEOUT_MS: u64 = 30_000;

/// `mintConciergeToken`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MintConciergeToken {
    /// The Concierge Task's id, as text: 1 to 64 letters, digits or
    /// hyphens. Opaque to Ensemblr.
    pub task: String,
    /// The Task's title as `fit_title` leaves it: one line, trimmed, at
    /// most 120 characters. What Ensemblr shows of who asked.
    pub title: String,
    /// The ids of the Ensemblr Projects the Task links, 1 to 64: the
    /// token reaches only them. Ids Ensemblr doesn't know are dropped.
    pub projects: Vec<String>,
}

impl MintConciergeToken {
    /// The arguments for `task`, its title fitted, scoped to `projects`.
    #[must_use]
    pub fn new(task: impl Into<String>, title: &str, projects: Vec<String>) -> Self {
        Self {
            task: task.into(),
            title: fit_title(title),
            projects,
        }
    }

    /// Whether they keep to the limits.
    ///
    /// # Errors
    ///
    /// The rule broken, as `invalid-args` says it.
    pub fn check(&self) -> Result<(), &'static str> {
        if !is_id(&self.task, TASK_MAX) {
            return Err("`task` must be 1 to 64 letters, digits or hyphens.");
        }
        if fit_title(&self.title) != self.title {
            return Err("`title` must be one trimmed line of at most 120 characters.");
        }
        if !(1..=PROJECTS_MAX).contains(&self.projects.len()) {
            return Err("`projects` must name 1 to 64 Ensemblr Projects.");
        }
        if !self.projects.iter().all(|id| is_id(id, PROJECT_ID_MAX)) {
            return Err("Each of `projects` must be 1 to 64 letters, digits or hyphens.");
        }
        Ok(())
    }
}

/// Whether `id` is 1 to `max` ASCII letters, digits or hyphens.
fn is_id(id: &str, max: usize) -> bool {
    (1..=max).contains(&id.chars().count())
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

/// One Ensemblr Project, as the Bridge names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnsemblrProject {
    /// Normalised repository origin, without credentials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Its id on this Machine.
    pub project_id: String,
    /// Its name.
    pub name: String,
    /// Its clone on this Machine, which a mint names so the Task can read
    /// it (ADR 0187).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkout: Option<PathBuf>,
    /// The directory its Workspaces' worktrees go in, which a mint names
    /// so the Task can read them (ADR 0187).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<PathBuf>,
}

/// `mintConciergeToken`'s result.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Minted {
    /// The Concierge Task token, 32 lowercase hex digits.
    pub token: String,
    /// The Projects it reaches: those of the mint's that Ensemblr knows.
    pub projects: Vec<EnsemblrProject>,
}

impl fmt::Debug for Minted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Minted")
            .field("token", &"…")
            .field("projects", &self.projects)
            .finish()
    }
}

/// `listConciergeProjects`' arguments: none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListConciergeProjects {}

/// `listConciergeProjects`' result: every Project Ensemblr has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projects {
    /// The Projects, by name.
    pub projects: Vec<EnsemblrProject>,
}

/// `listSharedMemories`' arguments: none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSharedMemories {}

/// `listSharedMemories`' result: the all-repositories memories, newest
/// first, and none while Shared memory is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedMemories {
    /// The memories, at most [`MEMORIES_MAX`].
    #[serde(default)]
    pub memories: Vec<SharedMemory>,
}

/// One memory, as the Bridge gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedMemory {
    /// Its name.
    pub name: String,
    /// Its type's word.
    pub kind: String,
    /// Its one-line description.
    pub description: String,
    /// Its whole text, or `None` past [`MEMORY_TEXTS_MAX`].
    #[serde(default)]
    pub text: Option<String>,
}

/// `releaseConciergeToken`'s arguments.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseConciergeToken {
    /// A Concierge Task token `mintConciergeToken` gave.
    pub token: String,
}

impl fmt::Debug for ReleaseConciergeToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ReleaseConciergeToken { token: … }")
    }
}

impl ReleaseConciergeToken {
    /// Whether the token is spelled as one.
    ///
    /// # Errors
    ///
    /// The rule broken, as `invalid-args` says it.
    pub fn check(&self) -> Result<(), &'static str> {
        if is_token(&self.token) {
            Ok(())
        } else {
            Err("`token` must be 32 lowercase hex digits.")
        }
    }
}

/// `releaseConciergeToken`'s result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Released {
    /// Whether the token was live until now; `false` when it had gone
    /// already.
    pub released: bool,
}

/// `approveConciergeSettings`'s arguments.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveConciergeSettings {
    /// The live Concierge Task token whose next matching settings call is
    /// approved once.
    pub token: String,
    /// The exact `updateAppSettings` arguments the user approved. Ensemblr
    /// parses them through that operation's normal strict parser.
    pub input: Value,
}

impl fmt::Debug for ApproveConciergeSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApproveConciergeSettings { token: …, input: … }")
    }
}

impl ApproveConciergeSettings {
    /// Whether the token and nested input have their wire shapes. The
    /// nested input's operation-specific rules are Ensemblr's to parse.
    ///
    /// # Errors
    ///
    /// The rule broken, as `invalid-args` says it.
    pub fn check(&self) -> Result<(), &'static str> {
        if !is_token(&self.token) {
            return Err("`token` must be 32 lowercase hex digits.");
        }
        if !self.input.is_object() {
            return Err("`input` must be an app-settings patch object.");
        }
        Ok(())
    }
}

/// `approveConciergeSettings`'s result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approved {
    /// The exact input has one permit now.
    pub approved: bool,
}

/// `renewConciergeToken`'s arguments.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenewConciergeToken {
    /// The live Concierge Task token whose lease starts again.
    pub token: String,
}

impl fmt::Debug for RenewConciergeToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RenewConciergeToken { token: … }")
    }
}

impl RenewConciergeToken {
    /// Whether the token is spelled as one.
    ///
    /// # Errors
    ///
    /// The rule broken, as `invalid-args` says it.
    pub fn check(&self) -> Result<(), &'static str> {
        if is_token(&self.token) {
            Ok(())
        } else {
            Err("`token` must be 32 lowercase hex digits.")
        }
    }
}

/// `renewConciergeToken`'s result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renewed {
    /// The token has a fresh lease now.
    pub renewed: bool,
}

/// `takeConciergeMessages`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TakeConciergeMessages {
    /// How long to wait when no message is pending, in milliseconds: 1000
    /// to 60000, 25000 when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u32>,
    /// What became of the messages the last answer handed over, at most
    /// 32.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acks: Vec<Ack>,
}

impl TakeConciergeMessages {
    /// How long the poll waits, in milliseconds.
    #[must_use]
    pub fn wait_ms(&self) -> u32 {
        self.wait_ms.unwrap_or(WAIT_MS_DEFAULT)
    }

    /// Whether they keep to the limits.
    ///
    /// # Errors
    ///
    /// The rule broken, as `invalid-args` says it.
    pub fn check(&self) -> Result<(), &'static str> {
        if !(WAIT_MS_MIN..=WAIT_MS_MAX).contains(&self.wait_ms()) {
            return Err("`waitMs` must be 1000 to 60000.");
        }
        if self.acks.len() > ACKS_MAX {
            return Err("`acks` holds at most 32.");
        }
        let long = |ack: &Ack| {
            ack.reason
                .as_ref()
                .is_some_and(|reason| reason.chars().count() > ACK_REASON_MAX)
        };
        if self.acks.iter().any(|ack| ack.id.is_empty() || long(ack)) {
            return Err(
                "Each ack names its message's `id`, and a `reason` of 500 characters at most.",
            );
        }
        Ok(())
    }
}

/// What became of one message a poll handed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ack {
    /// The message's `id`.
    pub id: String,
    /// Whether its Concierge Task took it: sent it, or holds it until it is
    /// free.
    pub delivered: bool,
    /// Why not, when it wasn't: what its sender is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `takeConciergeMessages`'s result: at most [`TAKE_MAX`] messages, oldest
/// first; none when the wait ran out, or a newer poll took over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    /// The messages.
    pub messages: Vec<ConciergeMessage>,
    /// The Concierge Tasks Ensemblr is asking the user about. Empty when it
    /// asks about none.
    #[serde(
        default,
        rename = "confirmingTasks",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub confirming_tasks: Vec<String>,
}

/// One `message_concierge` call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConciergeMessage {
    /// Its id, which the next poll acknowledges.
    pub id: String,
    /// The Concierge Task whose orchestrator wrote it: the one whose token
    /// started the root of the sender's tree, or last sent it a follow-up. `None` from any other tree,
    /// which Concierge hands to its Bridge Task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Whether only `task` may take it, never the Bridge Task.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub task_only: bool,
    /// Whether Ensemblr wrote it, not an agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    /// Why the agent wrote: `need_decision`, `blocked`, `brief_wrong`,
    /// `progress` or `done`. A word Concierge doesn't know is shown as it
    /// is.
    pub reason: String,
    /// What it wrote, at most 4000 characters.
    pub message: String,
    /// Who wrote it, from its token, never from its arguments.
    pub sender: Sender,
}

/// The agent that called `message_concierge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sender {
    /// Its Workspace's id.
    pub workspace_id: String,
    /// Its Workspace's name.
    pub workspace_name: String,
    /// Its Project's id.
    pub project_id: String,
    /// Its Project's name.
    pub project_name: String,
    /// Its Session's id; `None` for a Workspace's terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// That Session's title, as its chat tab shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_title: Option<String>,
}

/// `title` as a mint carries it: control characters made spaces, trimmed,
/// cut to [`TITLE_MAX`] characters.
#[must_use]
pub fn fit_title(title: &str) -> String {
    let one_line = title.replace(char::is_control, " ");
    let cut: String = one_line.trim().chars().take(TITLE_MAX).collect();
    cut.trim_end().to_owned()
}

/// The body of `POST /invoke` for `op` with `args`.
#[must_use]
pub fn invoke_body(op: &str, args: &impl Serialize) -> Value {
    json!({"op": op, "args": args})
}

/// Why an `/invoke` answer gave no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnswerError {
    /// Ensemblr refused or failed the call.
    #[error("Ensemblr answered {code}: {error}")]
    Refused {
        /// The envelope's code: `invalid-args`, `denied-quota`, ….
        code: String,
        /// Its sentence.
        error: String,
    },
    /// The body isn't an envelope with a result of the type asked for.
    #[error("Ensemblr's answer isn't one Concierge reads")]
    Malformed,
}

/// The envelope as this crate reads it.
#[derive(Deserialize)]
struct Envelope {
    ok: bool,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    code: String,
    #[serde(default)]
    error: String,
}

/// The result an `/invoke` answer's `body` holds.
///
/// # Errors
///
/// [`AnswerError::Refused`] with the envelope's code and sentence, or
/// [`AnswerError::Malformed`].
pub fn answer<T: DeserializeOwned>(body: &[u8]) -> Result<T, AnswerError> {
    let envelope: Envelope = serde_json::from_slice(body).map_err(|_| AnswerError::Malformed)?;
    if envelope.ok {
        serde_json::from_value(envelope.result).map_err(|_| AnswerError::Malformed)
    } else {
        Err(AnswerError::Refused {
            code: envelope.code,
            error: envelope.error,
        })
    }
}

#[cfg(test)]
mod tests;
