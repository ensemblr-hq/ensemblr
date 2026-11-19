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
//! | `POST` [`SIGN_IN_PATH`] | [`AppSignIn`] | [`SignedIn`] |
//! | `GET` [`ACCOUNT_PATH`] | | [`AccountState`] |
//! | `PUT` [`ACCOUNT_KEY_PATH`] | [`AccountKeyReplacement`] | `204 No Content` |
//! | `DELETE` [`MACHINES_PATH`]`/{machine}` | | [`MachineSignedOut`] |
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
//! | `POST` [`REMOVALS_PATH`] | [`ScopeRemovals`] | `204 No Content` |
//! | `GET` [`PUSH_PATH`], a WebSocket | | [`Push`] messages |
//!
//! Every request after the first three needs `Authorization: Bearer <token>`, with the
//! [`MachineToken`] the Machine got when it signed in. Deleting a Machine
//! signs it out of the Account, and deleting the Machine's own id is how it
//! signs itself out. Every other answer, from any path, is an [`ErrorBody`]
//! with a status that matches its [`ErrorKind`].
//!
//! The server keeps each [`App`]'s Machines apart (phase 16): a Machine
//! pulls only events of its own app's Machines and Tasks shared from them,
//! sees only its app's turns, and hears only their pushes. A Machine says
//! which app it runs when it signs in, and one that doesn't runs Concierge,
//! so a Concierge from before sends and gets what it always did.
//!
//! There is no separate sign-up. A code goes to any address the server
//! allows; [`CodeSent::new_account`] says whether signing in with it will
//! make the Account, and the server makes it then, if sign-ups are still
//! open.

use std::fmt;
use std::time::Duration;

use ensemblr_base::{AccountId, EmailAddress, MachineId, SignInCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod aad;
mod blobs;
mod events;
mod keys;
mod published;
mod runs;
mod sharing;
mod turns;

pub use aad::ENVELOPE_LABEL;
pub use blobs::{
    BLOBS_PATH, BlobList, MAX_BLOB_BYTES, MISSING_BLOBS_PATH, blob_path, task_blob_path,
};
pub use events::{
    EVENTS_PATH, EventBatch, EventsStored, Held, MAX_BATCH_BLOBS, MAX_CLOCK_AHEAD, MAX_EVENT_BLOBS,
    MAX_EVENTS_BODY, MAX_KEY_BYTES, MAX_PULL_EVENTS, MAX_SEALED_KEY_BYTES, MAX_SEALED_KEYS,
    PULL_PATH, PullRequest, Pulled, Removed, SealedKeyFor, SharedEvent, WireEvent,
};
pub use keys::{
    ACCOUNT_KEY_PATH, AccountKeyReplacement, MAX_REMOVED_SCOPES, NewAccountKeys, REMOVALS_PATH,
    ScopeRemovals,
};
pub use published::{
    MAX_PUBLISHED_BODY, MAX_PUBLISHED_DOCUMENT, MAX_PUBLISHED_TEXT, PUBLISHED_ID_LENGTH,
    PUBLISHED_PAGE_PREFIX, PUBLISHED_PATH, PublishedCopies, PublishedCopy, PublishedCopyInfo,
    PublishedEntry, PublishedEntryKind, PublishedFile, PublishedQuestion, PublishedUpload,
    PublishedUploadFile, TASKS_PATH, published_copy_path, published_list_path, published_page_path,
    task_path,
};
pub use runs::{
    RUNS_PATH, RunRequest, RunRequestId, RunRequestInfo, RunRequested, RunRequests,
    run_request_path,
};
pub use sharing::{
    ACCOUNTS_PATH, FIND_ACCOUNT_PATH, FindAccount, TYPING_EVERY, TYPING_EXPIRES, TYPING_PATH,
    Typing, account_key_path, typing_path,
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

/// The app a Machine runs. The server keeps each app's events, turns and
/// pushes apart by it (phase 16). A Machine that doesn't say runs
/// Concierge, so the field is left out for Concierge everywhere.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum App {
    /// Concierge.
    #[default]
    Concierge,
    /// Ensemblr.
    Ensemblr,
}

impl App {
    /// Every app, in the order [`ServerInfo::apps`] lists them.
    pub const ALL: [Self; 2] = [Self::Concierge, Self::Ensemblr];

    /// Whether it is Concierge, which the wire leaves out. By reference,
    /// as serde's `skip_serializing_if` hands it over.
    #[must_use]
    pub const fn is_concierge(&self) -> bool {
        matches!(self, Self::Concierge)
    }

    /// Its name, as the wire and the server's database spell it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Concierge => "concierge",
            Self::Ensemblr => "ensemblr",
        }
    }
}

impl fmt::Display for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for App {
    type Err = UnknownApp;

    fn from_str(text: &str) -> Result<Self, UnknownApp> {
        Self::ALL
            .into_iter()
            .find(|app| app.as_str() == text)
            .ok_or_else(|| UnknownApp(text.to_owned()))
    }
}

/// A name that is no [`App`]'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownApp(pub String);

impl fmt::Display for UnknownApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" isn't an app", self.0)
    }
}

impl std::error::Error for UnknownApp {}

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
    /// The apps whose Machines the server keeps apart. Empty from a server
    /// before 0.2.0, which hands every Machine of an Account every event:
    /// Ensemblr doesn't sync with one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<App>,
    /// Whether the server takes a thing it removed for good back into the
    /// Account when a move brings it ([`WireEvent::moved_in`], ADR 0133).
    /// False from a server from before, which keeps the copies only as
    /// tombstones: a Machine doesn't move a thing back there.
    #[serde(default, skip_serializing_if = "is_false")]
    pub takes_back: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` hands the value over by reference"
)]
const fn is_false(flag: &bool) -> bool {
    !*flag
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
    /// The keys the server keeps for the Account, when the Machine expects
    /// this sign-in to make it ([`CodeSent::new_account`]). The server
    /// stores them only if it does; an Account that exists already keeps
    /// the ones it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_account_keys: Option<NewAccountKeys>,
}

/// A [`SignInRequest`] and the app the Machine runs: what `POST`
/// [`SIGN_IN_PATH`] takes. Concierge's is the bare request, so a Machine
/// from before sends one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSignIn {
    /// The sign-in.
    #[serde(flatten)]
    pub request: SignInRequest,
    /// The app. A Machine id that is signed in keeps the app it signed in
    /// with.
    #[serde(default, skip_serializing_if = "App::is_concierge")]
    pub app: App,
}

/// The Machine is signed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedIn {
    /// The Account it signed in to, made just now if the address had none.
    pub account: AccountInfo,
    /// What the Machine sends with every request from now on.
    pub token: MachineToken,
    /// The Account key wrapped with the Recovery key, in standard base64, if
    /// the Account has one (ADR 0098).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapped_key: Option<String>,
    /// The Account's public key for Collaborators, in standard base64, if
    /// it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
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
    /// Its public key for Collaborators, in standard base64, in the answer
    /// to [`FIND_ACCOUNT_PATH`] when it has one. The Account that invites
    /// it seals the Task's keys to it (ADR 0098).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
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

/// The answer to signing a Machine out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineSignedOut {
    /// Whether the Machine was the Account's last, so the server deleted the
    /// Account and everything it started.
    pub account_deleted: bool,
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
    /// The app it runs, so each app's Settings can label the other's.
    #[serde(default, skip_serializing_if = "App::is_concierge")]
    pub app: App,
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
        task: Uuid,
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
        task: Uuid,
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
    /// `413`: an event's envelope is over a limit: its key, the keys it
    /// seals or the blobs it names (`MAX_KEY_BYTES`, `MAX_SEALED_KEYS`,
    /// `MAX_SEALED_KEY_BYTES`, `MAX_EVENT_BLOBS`, `MAX_BATCH_BLOBS`). The
    /// message names the event.
    EnvelopeTooLarge,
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
            Self::TooLarge | Self::EnvelopeTooLarge => 413,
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
    use ensemblr_base::EmailAddress;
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
    use ensemblr_base::EmailAddress;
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
    use ensemblr_base::SignInCode;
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
mod tests;
