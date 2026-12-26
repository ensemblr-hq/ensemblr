//! The Fleet's domain (ADR 0190, 0192): a Machine's key, the list of the
//! Machines in one Fleet, and where an Environment listens.
//!
//! Pure: no I/O. The handshake and the list's merge are `ensemblr-fleet`'s.

pub mod automations;
pub mod refresh;
pub mod sync;

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

use crate::EnvironmentId;

/// A Machine's public X25519 key: its identity in a Fleet (ADR 0192).
/// Lowercase hex in JSON.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MachineKey(pub [u8; 32]);

impl MachineKey {
    /// The key as 64 lowercase hex digits.
    #[must_use]
    pub fn to_hex(&self) -> String {
        let digit = |nibble: u8| char::from_digit(u32::from(nibble), 16).unwrap_or('0');
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            out.push(digit(byte >> 4));
            out.push(digit(byte & 0x0f));
        }
        out
    }

    /// Reads 64 hex digits, upper or lower case.
    ///
    /// # Errors
    ///
    /// When the text isn't exactly 64 hex digits.
    pub fn from_hex(text: &str) -> Result<Self, KeyProblem> {
        let bytes = text.as_bytes();
        if bytes.len() != 64 {
            return Err(KeyProblem::Length(bytes.len()));
        }
        let mut key = [0_u8; 32];
        let (pairs, _) = bytes.as_chunks::<2>();
        for (slot, [high, low]) in key.iter_mut().zip(pairs) {
            *slot = (nibble(*high).ok_or(KeyProblem::NotHex)? << 4)
                | nibble(*low).ok_or(KeyProblem::NotHex)?;
        }
        Ok(Self(key))
    }

    /// The first 16 hex digits in groups of four, for people:
    /// `3f9a 01c2 77de 9b40`.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let digits: Vec<char> = self.to_hex().chars().take(16).collect();
        let groups: Vec<String> = digits.chunks(4).map(|c| c.iter().collect()).collect();
        groups.join(" ")
    }
}

const fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

/// Why a key's text isn't a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyProblem {
    /// A key is 64 hex digits.
    #[error("a key is 64 hex digits, not {0} characters")]
    Length(usize),
    /// A character isn't a hex digit.
    #[error("a key holds only the hex digits 0-9 and a-f")]
    NotHex,
}

impl fmt::Debug for MachineKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MachineKey({})", self.fingerprint())
    }
}

impl fmt::Display for MachineKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for MachineKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for MachineKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text).map_err(de::Error::custom)
    }
}

/// One member of a Fleet. `key` and `added_by` never change; the rest only
/// its own Machine writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetMember {
    /// Its Machine's public key.
    pub key: MachineKey,
    /// Its Environment of this Channel.
    pub environment: EnvironmentId,
    /// Its Machine's name.
    pub name: String,
    /// Who added it: itself, for the first two members of a Fleet.
    pub added_by: MachineKey,
    /// Raised by its own Machine on every change of the fields below.
    pub revision: u64,
    /// What it listens on: interface addresses, loopback and link-local left
    /// out.
    pub addresses: Vec<IpAddr>,
    /// Hostnames added by hand.
    pub hostnames: Vec<String>,
    /// The TCP port it listens on.
    pub port: u16,
}

/// A removed key, which stays removed (ADR 0192).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removal {
    /// The removed key.
    pub key: MachineKey,
    /// Who removed it.
    pub removed_by: MachineKey,
}

/// The Machines of one Fleet, as one Environment knows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetList {
    /// Members by key.
    pub members: BTreeMap<MachineKey, FleetMember>,
    /// Tombstones by key.
    pub removed: BTreeMap<MachineKey, Removal>,
    /// Which Machine runs automations, and which have stopped (ADR 0276).
    #[serde(default)]
    pub automations: automations::Duties,
}

/// Where an Environment listens once its Machine has joined (ADR 0190).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenSetting {
    /// On which addresses.
    pub mode: Listen,
    /// `None`: the Channel's default port.
    pub port: Option<u16>,
}

/// Which addresses an Environment listens on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "addresses", rename_all = "snake_case")]
pub enum Listen {
    /// Every interface, IPv4 and IPv6.
    #[default]
    All,
    /// Only these addresses.
    Addresses(Vec<IpAddr>),
    /// Nowhere.
    Off,
}

/// Why a hostname can't be added by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum HostnameProblem {
    /// Nothing was typed.
    #[error("the hostname is empty")]
    Empty,
    /// A name is at most 253 bytes.
    #[error("the hostname is longer than 253 bytes")]
    TooLong,
    /// A label is 1-63 characters.
    #[error("a label of the hostname is empty or longer than 63 characters")]
    Label,
    /// Only letters, digits and hyphens, and a label doesn't start or end
    /// with a hyphen.
    #[error(
        "a hostname holds only letters, digits, hyphens and dots, and no label starts or ends with a hyphen"
    )]
    Character,
    /// A scheme, a port, a path or an address's brackets.
    #[error("give the hostname alone: no scheme, port or path")]
    NotAHostname,
}

/// A hostname the user may add: a DNS name (labels of 1-63 letters, digits
/// and hyphens, at most 253 bytes) or an IP literal; no scheme, no port, no
/// path.
///
/// # Errors
///
/// Why the text isn't one.
pub fn check_hostname(host: &str) -> Result<(), HostnameProblem> {
    if host.is_empty() {
        return Err(HostnameProblem::Empty);
    }
    if host.len() > 253 {
        return Err(HostnameProblem::TooLong);
    }
    if host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    if host.contains(['/', ':', '@', '[', ']', '?', '#', ' ']) {
        return Err(HostnameProblem::NotAHostname);
    }
    // One trailing dot, the root, is a valid way to write a name.
    let name = host.strip_suffix('.').unwrap_or(host);
    for label in name.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(HostnameProblem::Label);
        }
        let hyphen_edge = label.starts_with('-') || label.ends_with('-');
        if hyphen_edge
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(HostnameProblem::Character);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(first: u8) -> MachineKey {
        let mut bytes = [0_u8; 32];
        bytes[0] = first;
        bytes[31] = 0xab;
        MachineKey(bytes)
    }

    #[test]
    fn a_key_is_lowercase_hex_in_json_and_reads_back() {
        let k = key(0x3f);
        let json = serde_json::to_string(&k).unwrap_or_default();
        assert_eq!(json, format!("\"3f{}ab\"", "00".repeat(30)));
        assert_eq!(serde_json::from_str::<MachineKey>(&json).ok(), Some(k));
    }

    #[test]
    fn a_key_reads_upper_case_but_refuses_other_lengths_and_characters() {
        let upper = key(0xff).to_hex().to_uppercase();
        assert_eq!(MachineKey::from_hex(&upper), Ok(key(0xff)));
        assert_eq!(MachineKey::from_hex("ab"), Err(KeyProblem::Length(2)));
        assert_eq!(
            MachineKey::from_hex(&"g".repeat(64)),
            Err(KeyProblem::NotHex)
        );
        assert!(serde_json::from_str::<MachineKey>("\"abc\"").is_err());
    }

    #[test]
    fn the_fingerprint_is_sixteen_digits_in_fours() {
        let mut bytes = [0_u8; 32];
        bytes[..8].copy_from_slice(&[0x3f, 0x9a, 0x01, 0xc2, 0x77, 0xde, 0x9b, 0x40]);
        assert_eq!(MachineKey(bytes).fingerprint(), "3f9a 01c2 77de 9b40");
    }

    #[test]
    fn a_listen_setting_defaults_to_every_address() {
        assert_eq!(ListenSetting::default().mode, Listen::All);
        let json = serde_json::to_string(&Listen::Off).unwrap_or_default();
        assert_eq!(
            serde_json::from_str::<Listen>(&json).ok(),
            Some(Listen::Off)
        );
    }

    #[test]
    fn hostnames_are_names_or_ip_literals_and_nothing_else() {
        for fine in [
            "host",
            "host.example.com",
            "a-b.c1",
            "host.",
            "192.0.2.7",
            "::1",
        ] {
            assert_eq!(check_hostname(fine), Ok(()), "{fine}");
        }
        assert_eq!(check_hostname(""), Err(HostnameProblem::Empty));
        assert_eq!(
            check_hostname(&"a".repeat(254)),
            Err(HostnameProblem::TooLong)
        );
        assert_eq!(check_hostname("a..b"), Err(HostnameProblem::Label));
        assert_eq!(
            check_hostname(&format!("{}.com", "a".repeat(64))),
            Err(HostnameProblem::Label)
        );
        assert_eq!(check_hostname("-a.com"), Err(HostnameProblem::Character));
        assert_eq!(check_hostname("a_b.com"), Err(HostnameProblem::Character));
        for bad in ["ssh://host", "host:7362", "host/path", "[::1]", "user@host"] {
            assert_eq!(
                check_hostname(bad),
                Err(HostnameProblem::NotAHostname),
                "{bad}"
            );
        }
    }
}
