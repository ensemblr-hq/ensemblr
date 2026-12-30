//! The Fleet's wire (ADR 0190, 0192, 0195): the requests an Environment
//! answers about its Fleet, and the tunnel socket's one line each way.
//!
//! The requests ride [`crate::Request::Fleet`]
//! (`{"type":"fleet","op":"view"}`), on the Unix socket and over the Fleet's
//! connection alike; the answers are [`crate::Response::Fleet`]
//! (`{"type":"fleet","answer":…}`) and a refusal is [`crate::Failure::Fleet`].
//!
//! The tunnel is how an app reaches a member (ADR 0195). The app never holds
//! its Machine's key: it opens `fleet.sock` of its own Environment, sends one
//! [`TunnelRequest`] line, reads one [`TunnelAnswer`] line, and from then on
//! the daemon copies bytes both ways between that socket and the member's
//! Fleet connection. The app runs ADR 0105's `Hello` through it.

use std::fmt;
use std::net::SocketAddr;

use ensemblr_core::fleet::sync::{ItemKey, Stamp};
use ensemblr_core::fleet::{FleetList, FleetMember, HostnameProblem, ListenSetting, MachineKey};
use ensemblr_core::integrations::IssueLink;
use ensemblr_core::memory::{MemoryId, MemoryRow};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::memory::MemorySwitch;

use crate::{KaneoAccountInfo, KaneoCredentialKind, SecretValue};

/// What the tunnel socket's first line says it is, so a stray connection to
/// `fleet.sock` is told apart from a request.
pub const TUNNEL_MAGIC: &str = "ensemblr-tunnel/1";

/// The longest line the tunnel socket reads: a request names a member's
/// addresses and hostnames, which fit far below this.
pub const TUNNEL_LINE_MAX: usize = 16 * 1024;

/// A request about the Fleet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FleetRequest {
    /// This Environment's view: its own entry, the list, where it listens
    /// and the setting → `View`.
    View,
    /// Makes the Machine's key if it has none, adds its entry and starts
    /// listening → `Joined`, with its own entry.
    Join,
    /// Merges `list` into this Environment's, passes the result on when it
    /// changed, and answers the merged list → `View`.
    Merge {
        /// The other side's list.
        list: FleetList,
    },
    /// Removes `key`: a tombstone, its live connections closed, the list
    /// passed on → `View`. Removing its own key is leaving.
    Remove {
        /// The Machine to remove.
        key: MachineKey,
    },
    /// Where this Environment listens → `View`.
    SetListen {
        /// The setting.
        setting: ListenSetting,
    },
    /// This Environment's own hand-added hostnames, each checked by
    /// [`ensemblr_core::fleet::check_hostname`] → `View`.
    SetHostnames {
        /// The hostnames, replacing the old ones.
        hostnames: Vec<String>,
    },
    /// What the caller holds of the shared accounts, rows and Issue links, with
    /// no values (ADR 0259) → `Exchanged`. Refused on the daemon's own socket, and by a
    /// Machine whose keyring doesn't answer.
    Exchange {
        /// The name and stamp of every item it can send.
        stamps: Vec<(ItemKey, Stamp)>,
        /// Rows it has and can't send: their value is gone.
        left_out: Vec<ItemKey>,
    },
    /// What `Exchanged` asked for, which ends the exchange; the list may be
    /// empty → `Given`. Refused as `Exchange` is.
    Give {
        /// The items.
        items: Vec<FleetItem>,
    },
    /// The ids of the shared memories and tombstones the other side holds,
    /// 5,000 a page in id order → `MemoryMarks`. Each side also says its
    /// Shared memory switch and takes the other's when that one wins. Refused
    /// as `Exchange` is on the daemon's own socket.
    MemoryMarks {
        /// The last id of the page before.
        after: Option<MemoryId>,
        /// The caller's switch.
        switch: MemorySwitch,
    },
    /// Memories both ways, at most 1 MiB of text each → `MemoryRows`.
    /// Refused as `MemoryMarks` is.
    MemoryRows {
        /// The ids the caller lacks, at most 500.
        want: Vec<MemoryId>,
        /// The rows the other side lacks.
        give: Vec<MemoryRow>,
    },
}

/// What a [`FleetRequest`] answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum FleetResponse {
    /// The Fleet as this Environment sees it.
    View(FleetView),
    /// This Machine's own entry, once it has joined.
    Joined(FleetMember),
    /// The other half of an exchange.
    Exchanged {
        /// The items the caller lacks or holds in an older version.
        items: Vec<FleetItem>,
        /// The names of those the caller has newer.
        want: Vec<ItemKey>,
        /// Items it has, some of them newer than the caller's, whose value it
        /// couldn't read.
        left_out: Vec<ItemKey>,
    },
    /// The items of a `Give` were taken in.
    Given,
    /// A page of ids.
    MemoryMarks {
        /// Each id, and whether it lives.
        marks: Vec<(MemoryId, bool)>,
        /// Whether another page follows.
        more: bool,
        /// Its Shared memory switch.
        switch: MemorySwitch,
    },
    /// The wanted rows.
    MemoryRows {
        /// Them.
        rows: Vec<MemoryRow>,
    },
}

/// One shared account, row or list of Issue links as it crosses between two members.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetItem {
    /// What it is.
    pub key: ItemKey,
    /// Which version of it, at `revision` 1 or higher.
    pub stamp: Stamp,
    /// What it holds; `None` for a tombstone.
    pub value: Option<ItemValue>,
}

impl fmt::Debug for FleetItem {
    /// Writes the item's kind and stamp to `f`, and neither its name nor its
    /// value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FleetItem")
            .field("kind", &self.key.kind())
            .field("stamp", &self.stamp)
            .finish_non_exhaustive()
    }
}

/// What an item holds. Each secret is a [`SecretValue`], which `Debug` hides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "item", rename_all = "snake_case")]
pub enum ItemValue {
    /// A Secret row.
    Row {
        /// The variable's value.
        value: SecretValue,
        /// When it was set, RFC 3339.
        updated_at: String,
    },
    /// An Infisical account.
    Infisical {
        /// What the user calls it.
        label: String,
        /// When it was added, in milliseconds since the epoch.
        added_at: i64,
        /// Its client secret.
        client_secret: SecretValue,
    },
    /// A Kaneo account.
    Kaneo {
        /// The account as the sender holds it; its `id` is the sender's and
        /// means nothing to the receiver.
        account: Box<KaneoAccountInfo>,
        /// What kind of credential it is.
        credential_kind: KaneoCredentialKind,
        /// The API key or session token.
        credential: SecretValue,
    },
    /// A shared Linear authorization and its newest token pair.
    Linear {
        /// The organization's name.
        organization_name: String,
        /// Its URL key.
        url_key: String,
        /// The signed-in person's id.
        viewer_id: String,
        /// Their name.
        viewer_name: String,
        /// The OAuth client id the authorization was made with.
        client_id: String,
        /// When the access token expires, in milliseconds since the epoch.
        access_expires_at: i64,
        /// The access token.
        access_token: SecretValue,
        /// The refresh token.
        refresh_token: SecretValue,
    },
    /// The Issue links picked for a repository, which are no secret
    /// (ADR 0278).
    IssueLinks {
        /// The whole list, an empty one taking every issue; `None` follows each
        /// checkout's settings file.
        links: Option<Vec<IssueLink>>,
    },
}

/// An Environment's view of its Fleet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetView {
    /// Its own entry; `None` until its Machine joins.
    pub me: Option<FleetMember>,
    /// The list it holds, with the removed keys.
    pub list: FleetList,
    /// The addresses it is listening on now.
    pub listening: Vec<SocketAddr>,
    /// What the user set.
    pub setting: ListenSetting,
    /// The last error binding a listener, in words, while there is one.
    pub listen_problem: Option<String>,
}

/// Why a [`FleetRequest`] was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum FleetFailure {
    /// This Machine hasn't joined a Fleet.
    #[error("this Machine isn't in a Fleet")]
    NotJoined,
    /// The keyring can't hold the Machine's key; the Integrations pane's
    /// file store fixes it (ADR 0191).
    #[error("the keyring can't hold this Machine's key: {reason}")]
    Keyring {
        /// What the keyring said.
        reason: String,
    },
    /// A hostname the user may not add.
    #[error("{host} isn't a hostname Ensemblr can use")]
    BadHostname {
        /// The text.
        host: String,
        /// What is wrong with it.
        reason: HostnameProblem,
    },
    /// No member of the list has this key.
    #[error("no such member of the Fleet")]
    UnknownMember {
        /// The key.
        key: MachineKey,
    },
}

/// The tunnel socket's first line, from the app: the member it wants, and
/// where it may be. The daemon tries `addresses`, then `hostnames`, as ADR
/// 0195 says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelRequest {
    /// [`TUNNEL_MAGIC`].
    pub tunnel: String,
    /// The member's key, which the Noise handshake is keyed to.
    pub key: MachineKey,
    /// Tried in this order, staggered.
    pub addresses: Vec<SocketAddr>,
    /// Resolved and tried after the addresses: a name and its port.
    pub hostnames: Vec<(String, u16)>,
}

impl TunnelRequest {
    /// A request for `key` at these places, with the magic set.
    #[must_use]
    pub fn new(key: MachineKey, addresses: Vec<SocketAddr>, hostnames: Vec<(String, u16)>) -> Self {
        Self {
            tunnel: TUNNEL_MAGIC.to_owned(),
            key,
            addresses,
            hostnames,
        }
    }

    /// Whether the line named this version of the tunnel.
    #[must_use]
    pub fn is_tunnel(&self) -> bool {
        self.tunnel == TUNNEL_MAGIC
    }
}

/// The tunnel socket's answer line. After an `Open` the socket carries the
/// Fleet connection's bytes and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum TunnelAnswer {
    /// Connected and past the handshake.
    Open {
        /// The address that answered, for errors and logs.
        via: String,
    },
    /// Not connected.
    Failed {
        /// Why.
        failure: TunnelFailure,
    },
}

/// Why the tunnel didn't open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum TunnelFailure {
    /// The app's own Machine isn't in a Fleet, so it has no key.
    #[error("this Machine isn't in a Fleet")]
    NotJoined,
    /// Nothing answered on TCP.
    #[error("nothing answered at {}", tried.join(", "))]
    Unreachable {
        /// What was tried, as `address:port` or `host:port`.
        tried: Vec<String>,
    },
    /// Every address that answered closed the connection at the handshake:
    /// the member doesn't know this Machine any more, or another Machine
    /// answers there.
    #[error("the Fleet didn't admit this Machine")]
    NotAdmitted,
    /// The other side speaks another version of the Fleet's wire.
    #[error("the other side speaks Fleet version {theirs}, this one {ours}")]
    FleetVersion {
        /// This side's.
        ours: u16,
        /// The other side's.
        theirs: u16,
    },
    /// The handshake or the connect took too long.
    #[error("the Fleet connection took too long")]
    Timeout,
}

/// One line of the tunnel's wire: `value` as JSON and a newline.
///
/// # Errors
///
/// [`serde_json::Error`] when `value` can't be written as JSON.
pub fn tunnel_line<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    Ok(line)
}

/// The value one line of the tunnel's wire holds; its newline may be
/// there or not.
///
/// # Errors
///
/// [`serde_json::Error`] when `line` isn't JSON of the type.
pub fn parse_tunnel_line<T: DeserializeOwned>(line: &[u8]) -> Result<T, serde_json::Error> {
    serde_json::from_slice(line.strip_suffix(b"\n").unwrap_or(line))
}
