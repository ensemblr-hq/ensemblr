//! What goes between the daemon and its Sync server (ADR 0070).
//!
//! The server speaks JSON over plain HTTP, with TLS from the reverse proxy
//! in front of it. Every path starts with `/v1/`, and every request names
//! [`API_VERSION`] by its path alone: a server that drops a version stops
//! answering its paths.
//!
//! | Request | Body | Answer |
//! | --- | --- | --- |
//! | `GET` [`SERVER_PATH`] | | [`ServerInfo`] |
//! | `POST` [`CODES_PATH`] | [`CodeRequest`] | [`CodeSent`] |
//! | `POST` [`SIGN_IN_PATH`] | [`SignInRequest`] | [`SignedIn`] |
//! | `GET` [`ACCOUNT_PATH`] | | [`AccountState`] |
//! | `DELETE` [`MACHINES_PATH`]`/{machine}` | | `204 No Content` |
//! | `POST` [`EVENTS_PATH`] | [`EventBatch`] | [`EventsStored`] |
//! | `POST` [`PULL_PATH`] | [`PullRequest`] | [`Pulled`] |
//! | `PUT` [`BLOBS_PATH`]`/{hash}` | the bytes | `204 No Content` |
//! | `GET` [`BLOBS_PATH`]`/{hash}[?task=]` | | the bytes |
//! | `POST` [`MISSING_BLOBS_PATH`] | [`BlobList`] | [`BlobList`] of the hashes the Account lacks |
//! | `GET` [`TURNS_PATH`] | | [`Turns`] |
//! | `POST` [`TURNS_PATH`]`/{task}` | | [`TurnClaim`] |
//! | `PUT` [`TURNS_PATH`]`/{task}` | [`TurnRenewal`] | [`TurnClaim`] |
//! | `DELETE` [`TURNS_PATH`]`/{task}?lease=` | | `204 No Content` |
//! | `POST` [`RUNS_PATH`] | [`RunRequest`] | [`RunRequested`] |
//! | `GET` [`RUNS_PATH`] | | [`RunRequests`] |
//! | `DELETE` [`RUNS_PATH`]`/{id}` | | `204 No Content` |
//! | `POST` [`FIND_ACCOUNT_PATH`] | [`FindAccount`] | [`AccountInfo`] |
//! | `POST` [`TYPING_PATH`]`/{task}` | [`Typing`] | `204 No Content` |
//! | `POST` [`PUBLISHED_PATH`] | [`PublishedCopy`] | [`PublishedCopyInfo`] |
//! | `GET` [`PUBLISHED_PATH`]`?task=` | | [`PublishedCopies`] |
//! | `DELETE` [`PUBLISHED_PATH`]`/{id}` | | `204 No Content` |
//! | `DELETE` [`TASKS_PATH`]`/{task}` | | `204 No Content` |
//! | `GET` [`PUSH_PATH`], a WebSocket | | [`Push`] messages |
//!
//! Every request after the first three needs `Authorization: Bearer <token>`, with the
//! [`MachineToken`] the Machine got when it signed in. Deleting a Machine
//! signs it out of the Account, and deleting the Machine's own id is how it
//! signs itself out. Every other answer, from any path, is an [`ErrorBody`]
//! with a status that matches its [`ErrorKind`].
//!
//! There is no separate sign-up. A code goes to any address the server
//! allows; [`CodeSent::new_account`] says whether signing in with it will
//! make the Account, and the server makes it then, if sign-ups are still
//! open.

use std::fmt;
use std::time::Duration;

use concierge_core::{AccountId, EmailAddress, MachineId, SignInCode, TaskId};
use serde::{Deserialize, Serialize};

mod blobs;
mod events;
mod published;
mod runs;
mod sharing;
mod turns;

pub use blobs::{BLOBS_PATH, BlobList, MISSING_BLOBS_PATH, blob_path, task_blob_path};
pub use events::{
    EVENTS_PATH, EventBatch, EventsStored, Held, MAX_CLOCK_AHEAD, MAX_EVENTS_BODY, MAX_PULL_EVENTS,
    NegativeHlc, PULL_PATH, PullRequest, Pulled, SharedEvent, WireEvent,
};
pub use published::{
    MAX_PUBLISHED_BODY, MAX_PUBLISHED_TEXT, PUBLISHED_PAGE_PREFIX, PUBLISHED_PATH, PublishedCopies,
    PublishedCopy, PublishedCopyInfo, PublishedEntry, PublishedEntryKind, PublishedFile,
    PublishedQuestion, TASKS_PATH, published_copy_path, published_list_path, published_page_path,
    task_path,
};
pub use runs::{
    RUNS_PATH, RunRequest, RunRequestId, RunRequestInfo, RunRequested, RunRequests,
    run_request_path,
};
pub use sharing::{
    FIND_ACCOUNT_PATH, FindAccount, TYPING_EVERY, TYPING_EXPIRES, TYPING_PATH, Typing, typing_path,
};
pub use turns::{
    MachineRef, TURN_LEASE, TURN_RENEW_EVERY, TURNS_PATH, TurnClaim, TurnInfo, TurnRelease,
    TurnRenewal, Turns, turn_path, turn_release_path,
};

/// The version of the API this crate describes, in every path.
pub const API_VERSION: u32 = 1;

/// What the server is: `GET` answers [`ServerInfo`].
pub const SERVER_PATH: &str = "/v1/server";
/// Mails a code: `POST` a [`CodeRequest`], answered with [`CodeSent`].
pub const CODES_PATH: &str = "/v1/codes";
/// Trades a code for a token: `POST` a [`SignInRequest`], answered with
/// [`SignedIn`].
pub const SIGN_IN_PATH: &str = "/v1/sign-in";
/// The Account and its Machines: `GET` answers [`AccountState`].
pub const ACCOUNT_PATH: &str = "/v1/account";
/// The Account's Machines: `DELETE` on `/v1/machines/{machine}` signs one
/// out.
pub const MACHINES_PATH: &str = "/v1/machines";
/// The WebSocket the server pushes [`Push`] messages down, one per Machine.
pub const PUSH_PATH: &str = "/v1/push";

/// How long a code works after the server mails it.
pub const CODE_LIFETIME: Duration = Duration::from_mins(10);

/// The longest Machine name the server keeps, in characters. Longer names
/// are cut.
pub const MAX_MACHINE_NAME: usize = 64;

/// The path that signs `machine` out.
#[must_use]
pub fn machine_path(machine: MachineId) -> String {
    format!("{MACHINES_PATH}/{machine}")
}

/// What a Sync server says about itself, so the daemon can tell it is one
/// before it sends an email address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// The [`API_VERSION`] it speaks.
    pub api: u32,
    /// The version of `concierge-server` it runs.
    pub version: String,
    /// The most bytes the server keeps of one file. A bigger file stays on
    /// its Machine, which can tell without uploading it. Absent from a
    /// server that doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file: Option<u64>,
}

/// Asks the server to mail a code to `email`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeRequest {
    /// Where the code goes.
    #[serde(with = "email")]
    pub email: EmailAddress,
}

/// The server mailed a code. Any code it mailed to the address before
/// stops working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSent {
    /// Whether the address has no Account yet, so signing in makes one.
    pub new_account: bool,
    /// How long the code works, in seconds.
    pub expires_in_seconds: u32,
}

/// Signs a Machine in with the code the server mailed to `email`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInRequest {
    /// The address the code went to.
    #[serde(with = "email")]
    pub email: EmailAddress,
    /// The code.
    #[serde(with = "code")]
    pub code: SignInCode,
    /// The Machine signing in, as its store knows it (ADR 0011). The server
    /// refuses an id that is already signed in with another token.
    #[serde(with = "id")]
    pub machine: MachineId,
    /// What the Account's other Machines call it: its host name.
    pub machine_name: String,
}

/// The Machine is signed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedIn {
    /// The Account it signed in to, made just now if the address had none.
    pub account: AccountInfo,
    /// What the Machine sends with every request from now on.
    pub token: MachineToken,
}

/// An Account, as the server knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    /// The Account.
    #[serde(with = "id")]
    pub id: AccountId,
    /// The address it is known by.
    #[serde(with = "email")]
    pub email: EmailAddress,
}

/// The Account a token belongs to and every Machine signed in to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountState {
    /// The Account.
    pub account: AccountInfo,
    /// Its signed-in Machines, the one asking included, the earliest signed
    /// in first.
    pub machines: Vec<MachineInfo>,
}

/// One Machine signed in to an Account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineInfo {
    /// The Machine.
    #[serde(with = "id")]
    pub id: MachineId,
    /// Its name, as it gave it when it signed in.
    pub name: String,
    /// When it signed in, in milliseconds since the Unix epoch.
    pub signed_in: i64,
    /// When the server last heard from it, in milliseconds since the Unix
    /// epoch.
    pub last_seen: i64,
}

/// What the server pushes down a Machine's WebSocket, one JSON text message
/// each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Push {
    /// The Machine was signed out, by another of the Account's Machines or
    /// on the server's host. Its token no longer works, and the server
    /// closes the socket after this.
    SignedOut,
    /// The server holds events the Machine lacks: pull them.
    Events,
    /// Another Machine started a turn.
    TurnStarted {
        /// The turn.
        turn: TurnInfo,
    },
    /// A turn ended: its Machine released it, or lost it.
    TurnEnded {
        /// The Task.
        #[serde(with = "id")]
        task: TaskId,
        /// The Machine that ran the turn.
        #[serde(with = "id")]
        machine: MachineId,
        /// Whether the Machine lost the turn because its lease ran out,
        /// instead of releasing it.
        cut_off: bool,
    },
    /// Another Machine asks this one, a Run machine of an Automation, to
    /// start a Run.
    RunRequested {
        /// The request, which the Machine acknowledges once it has seen it.
        request: RunRequestInfo,
    },
    /// Someone in another Account that shares the Task is typing in it, or
    /// stopped (ADR 0086). Nothing keeps it: a Machine that hears nothing
    /// more stops showing it after [`TYPING_EXPIRES`].
    Typing {
        /// The Task.
        #[serde(with = "id")]
        task: TaskId,
        /// The Account of the person typing.
        #[serde(with = "email")]
        email: EmailAddress,
        /// The Machine they type on.
        #[serde(with = "id")]
        machine: MachineId,
        /// `true` while they type, `false` once they stopped or sent it.
        typing: bool,
    },
    /// Something a newer server pushes that this crate doesn't know.
    /// Ignore it.
    #[serde(other)]
    Unknown,
}

/// Why the server refused a request: the body of every answer that isn't a
/// success.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// What kind of refusal it is.
    pub kind: ErrorKind,
    /// What went wrong, in words a person can act on.
    pub message: String,
    /// For [`ErrorKind::RateLimited`], how long to wait before asking
    /// again, in seconds. The answer's `Retry-After` header says the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u32>,
}

/// The kinds of [`ErrorBody`], each with the HTTP status it comes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorKind {
    /// `400`: the request is malformed, such as a body that isn't the JSON
    /// the path takes.
    InvalidRequest,
    /// `403`: the address is outside the domains the server allows.
    DomainNotAllowed,
    /// `403`: the address has no Account and the server takes no new ones.
    SignUpsClosed,
    /// `400`: the code isn't the one the server mailed. The code still
    /// works until it expires or is tried too often.
    WrongCode,
    /// `400`: no code is waiting for the address: it expired, was tried too
    /// often, was used, or was never sent.
    CodeExpired,
    /// `429`: too many codes or sign-ins for this address or from this
    /// address on the network. See [`ErrorBody::retry_after_seconds`].
    RateLimited,
    /// `409`: a Machine with this id is already signed in with another
    /// token, which is what a copied database looks like (ADR 0011).
    MachineSignedIn,
    /// `401`: the token is missing, unknown, or belonged to a Machine that
    /// was signed out. The Machine is not signed in.
    SignedOut,
    /// `404`: nothing is at that path, or the Machine isn't signed in to
    /// this Account.
    NotFound,
    /// `502`: the server couldn't mail the code.
    MailFailed,
    /// `400`: an event is stamped later than the server's clock plus
    /// [`MAX_CLOCK_AHEAD`].
    ClockAhead,
    /// `409`: the first event of a Machine in the batch doesn't follow the
    /// last one the server holds, so events are missing in between.
    EventGap,
    /// `409`: the server holds an event with that id and a different
    /// payload.
    EventConflict,
    /// `413`: a blob is over the limit on one file.
    TooLarge,
    /// `507`: storing it would take the Account over its limit.
    AccountFull,
    /// `403`: the server doesn't allow it: its config turns publishing
    /// off, the Task was removed from it for good, or only the Account that
    /// started the Task may do this (ADR 0095).
    NotAllowed,
    /// `500`: something went wrong on the server.
    Internal,
    /// A kind a newer server sends that this crate doesn't know.
    #[serde(other)]
    Unknown,
}

impl ErrorKind {
    /// The HTTP status the server answers this kind with.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::InvalidRequest | Self::WrongCode | Self::CodeExpired | Self::ClockAhead => 400,
            Self::SignedOut => 401,
            Self::DomainNotAllowed | Self::SignUpsClosed | Self::NotAllowed => 403,
            Self::NotFound => 404,
            Self::MachineSignedIn | Self::EventGap | Self::EventConflict => 409,
            Self::TooLarge => 413,
            Self::RateLimited => 429,
            Self::Internal | Self::Unknown => 500,
            Self::MailFailed => 502,
            Self::AccountFull => 507,
        }
    }
}

/// The long-lived secret a Machine signs its requests with. The server
/// keeps only its SHA-256, and the daemon keeps it out of the log.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MachineToken(String);

impl MachineToken {
    /// Wraps a token the server made or the daemon read back.
    #[must_use]
    pub const fn new(token: String) -> Self {
        Self(token)
    }

    /// The token, for the `Authorization` header.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Keeps the token out of logs.
impl fmt::Debug for MachineToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MachineToken(..)")
    }
}

/// An id as its hyphenated UUID string.
mod id {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<T: Display, S: Serializer>(
        id: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(id)
    }

    pub(super) fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

/// An optional id as its hyphenated UUID string, or absent.
mod opt_id {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(super) fn serialize<T: Display, S: Serializer>(
        id: &Option<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => serializer.collect_str(id),
            None => serializer.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        Option::<String>::deserialize(deserializer)?
            .map(|id| id.parse().map_err(de::Error::custom))
            .transpose()
    }
}

/// A list of values that go on the wire as their text, such as hashes or
/// ids, each checked when it is read.
mod texts {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<T: Display, S: Serializer>(
        values: &[T],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(values.len()))?;
        for value in values {
            seq.serialize_element(&value.to_string())?;
        }
        seq.end()
    }

    pub(super) fn deserialize<'de, T, D>(deserializer: D) -> Result<Vec<T>, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        Vec::<String>::deserialize(deserializer)?
            .iter()
            .map(|value| value.parse().map_err(de::Error::custom))
            .collect()
    }
}

/// An [`EmailAddress`] as its text, checked when it is read.
mod email {
    use concierge_core::EmailAddress;
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<S: Serializer>(
        address: &EmailAddress,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(address.as_str())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<EmailAddress, D::Error> {
        EmailAddress::parse(&String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

/// An optional [`EmailAddress`] as its text, or absent.
mod opt_email {
    use concierge_core::EmailAddress;
    use serde::{Deserialize, Deserializer, Serializer, de};

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(super) fn serialize<S: Serializer>(
        address: &Option<EmailAddress>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match address {
            Some(address) => serializer.serialize_str(address.as_str()),
            None => serializer.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<EmailAddress>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|address| EmailAddress::parse(&address).map_err(de::Error::custom))
            .transpose()
    }
}

/// A [`SignInCode`] as its six digits, checked when it is read.
mod code {
    use concierge_core::SignInCode;
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<S: Serializer>(
        code: &SignInCode,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(code.as_str())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<SignInCode, D::Error> {
        SignInCode::parse(&String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{EmailAddress, MachineId, SignInCode};
    use serde_json::json;

    use concierge_core::{AccountId, AutomationId, TaskId};
    use concierge_event::{BlobHash, EventId, Hlc, Replicated};

    use super::{
        BlobList, CodeRequest, ErrorBody, ErrorKind, EventBatch, EventsStored, FindAccount, Held,
        MachineRef, MachineToken, NegativeHlc, PullRequest, Pulled, Push, RunRequest, RunRequestId,
        RunRequestInfo, RunRequested, RunRequests, ServerInfo, SharedEvent, SignInRequest,
        TurnClaim, TurnInfo, TurnRelease, TurnRenewal, Turns, WireEvent, blob_path, machine_path,
        run_request_path, task_blob_path, turn_path, typing_path,
    };

    const MACHINE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";
    const TASK: &str = "00000000-0000-0000-0000-000000000001";
    const AUTOMATION: &str = "00000000-0000-0000-0000-000000000002";
    const REQUEST: &str = "00000000-0000-0000-0000-000000000003";
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn machine() -> MachineId {
        MACHINE.parse().unwrap()
    }

    fn task() -> TaskId {
        TASK.parse().unwrap()
    }

    fn turn() -> TurnInfo {
        TurnInfo {
            task: task(),
            machine: machine(),
            machine_name: "workstation".to_owned(),
            since: 1_700_000_000_000,
            email: None,
        }
    }

    fn request() -> RunRequestInfo {
        RunRequestInfo {
            id: REQUEST.parse().unwrap(),
            automation: AUTOMATION.parse().unwrap(),
            requested_by: MachineRef {
                id: machine(),
                name: "laptop".to_owned(),
            },
            requested_at: 1_700_000_000_001,
        }
    }

    /// `value` as JSON must be `expected`, and read back as `value`.
    fn pins<T>(value: &T, expected: &serde_json::Value)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        assert_eq!(&json, expected);
        assert_eq!(&serde_json::from_value::<T>(json).unwrap(), value);
    }

    #[test]
    fn a_sign_in_goes_on_the_wire_as_plain_strings() {
        let request = SignInRequest {
            email: EmailAddress::parse("ada@example.com").unwrap(),
            code: SignInCode::parse("012345").unwrap(),
            machine: MACHINE.parse().unwrap(),
            machine_name: "workstation".to_owned(),
        };
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(
            value,
            json!({
                "email": "ada@example.com",
                "code": "012345",
                "machine": MACHINE,
                "machine_name": "workstation",
            })
        );
        let back: SignInRequest = serde_json::from_value(value).unwrap();
        assert_eq!(back, request);
    }

    #[test]
    fn an_address_that_isnt_one_is_refused_when_read() {
        let error = serde_json::from_value::<CodeRequest>(json!({ "email": "ada" })).unwrap_err();
        assert!(
            error.to_string().contains("isn't an email address"),
            "{error}"
        );
    }

    #[test]
    fn a_kind_or_push_from_a_newer_server_still_reads() {
        let body: ErrorBody =
            serde_json::from_value(json!({ "kind": "account_frozen", "message": "Frozen." }))
                .unwrap();
        assert_eq!(body.kind, ErrorKind::Unknown);
        assert_eq!(body.retry_after_seconds, None);
        let push: Push = serde_json::from_value(json!({ "type": "account_frozen" })).unwrap();
        assert_eq!(push, Push::Unknown);
        let signed_out: Push = serde_json::from_value(json!({ "type": "signed_out" })).unwrap();
        assert_eq!(signed_out, Push::SignedOut);
        // What this version added reads, and what a still newer one adds
        // doesn't.
        let events: Push = serde_json::from_value(json!({ "type": "events" })).unwrap();
        assert_eq!(events, Push::Events);
        let clock: ErrorBody =
            serde_json::from_value(json!({ "kind": "clock_ahead", "message": "Late." })).unwrap();
        assert_eq!(clock.kind, ErrorKind::ClockAhead);
        let newer: Push = serde_json::from_value(json!({ "type": "quota_changed" })).unwrap();
        assert_eq!(newer, Push::Unknown);
    }

    #[test]
    fn each_kind_has_its_status() {
        assert_eq!(ErrorKind::RateLimited.status(), 429);
        assert_eq!(ErrorKind::MachineSignedIn.status(), 409);
        assert_eq!(ErrorKind::SignedOut.status(), 401);
    }

    #[test]
    fn a_token_stays_out_of_debug_output() {
        let token = MachineToken::new("secret".to_owned());
        assert!(!format!("{token:?}").contains("secret"));
        assert_eq!(serde_json::to_value(&token).unwrap(), json!("secret"));
    }

    #[test]
    fn the_servers_limit_on_a_file_is_optional() {
        let with: ServerInfo =
            serde_json::from_value(json!({ "api": 1, "version": "0.1.0", "max_file": 1024 }))
                .unwrap();
        assert_eq!(with.max_file, Some(1024));
        let without: ServerInfo =
            serde_json::from_value(json!({ "api": 1, "version": "0.1.0" })).unwrap();
        assert_eq!(without.max_file, None);
        let json = serde_json::to_value(&without).unwrap();
        assert!(json.get("max_file").is_none(), "{json}");
    }

    #[test]
    fn a_machine_has_its_own_path() {
        let machine: MachineId = MACHINE.parse().unwrap();
        assert_eq!(machine_path(machine), format!("/v1/machines/{MACHINE}"));
    }

    #[test]
    fn each_new_kind_has_its_status() {
        assert_eq!(ErrorKind::ClockAhead.status(), 400);
        assert_eq!(ErrorKind::EventGap.status(), 409);
        assert_eq!(ErrorKind::EventConflict.status(), 409);
        assert_eq!(ErrorKind::TooLarge.status(), 413);
        assert_eq!(ErrorKind::AccountFull.status(), 507);
    }

    #[test]
    fn the_pushes_about_turns_and_runs_go_on_the_wire_as_plain_strings() {
        pins(
            &Push::TurnStarted { turn: turn() },
            &json!({
                "type": "turn_started",
                "turn": {
                    "task": TASK,
                    "machine": MACHINE,
                    "machine_name": "workstation",
                    "since": 1_700_000_000_000_i64,
                },
            }),
        );
        pins(
            &Push::TurnEnded {
                task: task(),
                machine: machine(),
                cut_off: true,
            },
            &json!({ "type": "turn_ended", "task": TASK, "machine": MACHINE, "cut_off": true }),
        );
        pins(
            &Push::RunRequested { request: request() },
            &json!({
                "type": "run_requested",
                "request": {
                    "id": REQUEST,
                    "automation": AUTOMATION,
                    "requested_by": { "id": MACHINE, "name": "laptop" },
                    "requested_at": 1_700_000_000_001_i64,
                },
            }),
        );
    }

    #[test]
    fn events_go_on_the_wire_with_their_payload_untouched() {
        let payload = r#"{"group":"task",  "kind":"archived","task":"x"}"#;
        let replicated = Replicated {
            id: EventId {
                machine: machine(),
                sequence: 7,
            },
            at: Hlc::new(1_700_000_000_000, 3),
            task: Some(task()),
            payload: payload.to_owned(),
        };
        let wire = WireEvent::from(&replicated);

        pins(
            &EventBatch {
                events: vec![wire.clone()],
            },
            &json!({
                "events": [{
                    "machine": MACHINE,
                    "sequence": 7,
                    "hlc": replicated.at.to_packed(),
                    "task": TASK,
                    "payload": payload,
                }],
            }),
        );
        assert_eq!(Replicated::try_from(wire).unwrap(), replicated);
        pins(&EventsStored { held: 7 }, &json!({ "held": 7 }));
    }

    #[test]
    fn an_event_without_a_task_reads_with_none() {
        let wire: WireEvent = serde_json::from_value(
            json!({ "machine": MACHINE, "sequence": 1, "hlc": 5, "payload": "{}" }),
        )
        .unwrap();

        assert_eq!(wire.task, None);
        let json = serde_json::to_value(&wire).unwrap();
        assert!(json.get("task").is_none(), "{json}");
    }

    #[test]
    fn an_event_with_a_negative_clock_reading_is_refused() {
        let wire = WireEvent {
            machine: machine(),
            sequence: 1,
            hlc: -1,
            task: None,
            payload: "{}".to_owned(),
        };

        assert_eq!(Replicated::try_from(wire), Err(NegativeHlc(-1)));
    }

    #[test]
    fn a_pull_says_what_the_machine_holds_and_the_answer_says_whether_to_ask_again() {
        pins(
            &PullRequest {
                holds: vec![Held {
                    machine: machine(),
                    sequence: 12,
                }],
                shared_applied: None,
                removed_after: None,
            },
            &json!({ "holds": [{ "machine": MACHINE, "sequence": 12 }] }),
        );
        pins(
            &Pulled {
                events: Vec::new(),
                more: true,
                yours: 9,
                shared: Vec::new(),
                shared_through: None,
                removed: Vec::new(),
                removed_through: None,
            },
            &json!({ "events": [], "more": true, "yours": 9 }),
        );
    }

    #[test]
    fn a_pull_carries_the_events_of_shared_tasks_with_their_account_and_a_cursor_to_send_back() {
        let account: AccountId = "00000000-0000-0000-0000-0000000000a1".parse().unwrap();
        let event = WireEvent {
            machine: machine(),
            sequence: 40,
            hlc: 7,
            task: Some(task()),
            payload: "{}".to_owned(),
        };
        pins(
            &PullRequest {
                holds: Vec::new(),
                shared_applied: Some(812),
                removed_after: None,
            },
            &json!({ "holds": [], "shared_applied": 812 }),
        );
        pins(
            &Pulled {
                events: Vec::new(),
                more: false,
                yours: 0,
                shared: vec![SharedEvent {
                    event,
                    account,
                    email: EmailAddress::parse("bo@example.com").unwrap(),
                }],
                shared_through: Some(900),
                removed: Vec::new(),
                removed_through: None,
            },
            &json!({
                "events": [],
                "more": false,
                "yours": 0,
                "shared": [{
                    "event": {
                        "machine": MACHINE,
                        "sequence": 40,
                        "hlc": 7,
                        "task": TASK,
                        "payload": "{}"
                    },
                    "account": "00000000-0000-0000-0000-0000000000a1",
                    "email": "bo@example.com"
                }],
                "shared_through": 900
            }),
        );
    }

    #[test]
    fn a_turn_in_a_shared_task_names_whose_it_is_and_one_without_reads_as_nobodys() {
        let mut shared = turn();
        shared.email = Some(EmailAddress::parse("bo@example.com").unwrap());
        let json = serde_json::to_value(&shared).unwrap();
        assert_eq!(json["email"], "bo@example.com");
        assert_eq!(serde_json::from_value::<TurnInfo>(json).unwrap(), shared);
        let without = serde_json::to_value(turn()).unwrap();
        assert!(without.get("email").is_none());
    }

    #[test]
    fn typing_is_pushed_with_the_task_the_person_and_their_machine() {
        let push = Push::Typing {
            task: task(),
            email: EmailAddress::parse("bo@example.com").unwrap(),
            machine: machine(),
            typing: true,
        };
        pins(
            &push,
            &json!({
                "type": "typing",
                "task": TASK,
                "email": "bo@example.com",
                "machine": MACHINE,
                "typing": true
            }),
        );
        assert_eq!(typing_path(task()), format!("/v1/typing/{TASK}"));
        pins(
            &FindAccount {
                email: EmailAddress::parse("bo@example.com").unwrap(),
            },
            &json!({ "email": "bo@example.com" }),
        );
    }

    #[test]
    fn blobs_go_by_their_hex_hash() {
        let hash: BlobHash = ABC.parse().unwrap();

        assert_eq!(blob_path(&hash), format!("/v1/blobs/{ABC}"));
        assert_eq!(
            task_blob_path(&hash, task()),
            format!("/v1/blobs/{ABC}?task={TASK}")
        );
        pins(
            &BlobList { hashes: vec![hash] },
            &json!({ "hashes": [ABC] }),
        );
        assert!(serde_json::from_value::<BlobList>(json!({ "hashes": ["abc"] })).is_err());
    }

    #[test]
    fn turns_and_run_requests_have_their_own_paths() {
        assert_eq!(turn_path(task()), format!("/v1/turns/{TASK}"));
        let id: RunRequestId = REQUEST.parse().unwrap();
        assert_eq!(run_request_path(id), format!("/v1/runs/{REQUEST}"));
        assert_eq!(id.to_string(), REQUEST);
        assert!("nope".parse::<RunRequestId>().is_err());
    }

    #[test]
    fn a_turn_claim_is_granted_or_taken() {
        pins(
            &TurnClaim::Granted {
                lease: 7,
                lease_seconds: 90,
                cut_off: None,
            },
            &json!({ "result": "granted", "lease": 7, "lease_seconds": 90 }),
        );
        pins(&TurnClaim::Lost, &json!({ "result": "lost" }));
        pins(&TurnRenewal { lease: 7 }, &json!({ "lease": 7 }));
        pins(&TurnRelease { lease: 7 }, &json!({ "lease": 7 }));
        pins(
            &TurnClaim::Granted {
                lease: 8,
                lease_seconds: 90,
                cut_off: Some(MachineRef {
                    id: machine(),
                    name: "laptop".to_owned(),
                }),
            },
            &json!({
                "result": "granted",
                "lease": 8,
                "lease_seconds": 90,
                "cut_off": { "id": MACHINE, "name": "laptop" },
            }),
        );
        pins(
            &TurnClaim::Taken { holder: turn() },
            &json!({
                "result": "taken",
                "holder": {
                    "task": TASK,
                    "machine": MACHINE,
                    "machine_name": "workstation",
                    "since": 1_700_000_000_000_i64,
                },
            }),
        );
        pins(
            &Turns {
                turns: vec![turn()],
            },
            &json!({
                "turns": [{
                    "task": TASK,
                    "machine": MACHINE,
                    "machine_name": "workstation",
                    "since": 1_700_000_000_000_i64,
                }],
            }),
        );
    }

    #[test]
    fn run_requests_go_on_the_wire_as_plain_strings() {
        let automation: AutomationId = AUTOMATION.parse().unwrap();
        pins(
            &RunRequest {
                automation,
                home: machine(),
            },
            &json!({ "automation": AUTOMATION, "home": MACHINE }),
        );
        pins(
            &RunRequested {
                id: REQUEST.parse().unwrap(),
            },
            &json!({ "id": REQUEST }),
        );
        pins(
            &RunRequests {
                requests: vec![request()],
            },
            &json!({
                "requests": [{
                    "id": REQUEST,
                    "automation": AUTOMATION,
                    "requested_by": { "id": MACHINE, "name": "laptop" },
                    "requested_at": 1_700_000_000_001_i64,
                }],
            }),
        );
    }
}
