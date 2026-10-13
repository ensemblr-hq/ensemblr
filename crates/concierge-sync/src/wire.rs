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
//! | `GET` [`PUSH_PATH`], a WebSocket | | [`Push`] messages |
//!
//! The last three need `Authorization: Bearer <token>`, with the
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

use concierge_core::{AccountId, EmailAddress, MachineId, SignInCode};
use serde::{Deserialize, Serialize};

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
            Self::InvalidRequest | Self::WrongCode | Self::CodeExpired => 400,
            Self::SignedOut => 401,
            Self::DomainNotAllowed | Self::SignUpsClosed => 403,
            Self::NotFound => 404,
            Self::MachineSignedIn => 409,
            Self::RateLimited => 429,
            Self::Internal | Self::Unknown => 500,
            Self::MailFailed => 502,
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

    use super::{
        CodeRequest, ErrorBody, ErrorKind, MachineToken, Push, SignInRequest, machine_path,
    };

    const MACHINE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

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
        let push: Push = serde_json::from_value(json!({ "type": "events" })).unwrap();
        assert_eq!(push, Push::Unknown);
        let signed_out: Push = serde_json::from_value(json!({ "type": "signed_out" })).unwrap();
        assert_eq!(signed_out, Push::SignedOut);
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
    fn a_machine_has_its_own_path() {
        let machine: MachineId = MACHINE.parse().unwrap();
        assert_eq!(machine_path(machine), format!("/v1/machines/{MACHINE}"));
    }
}
