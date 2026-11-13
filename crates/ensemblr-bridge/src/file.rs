//! `control.json`: where Ensemblr's control server listens and the Bridge
//! token, which Ensemblr's daemon mints at each start and writes with mode
//! 0600 beside its socket ([`crate::release`] says where for the Release
//! channel). It names the app's version, which must be Concierge's, and
//! Ensemblr's root, which a Task with the Bridge only reads. It removes the
//! file on a clean exit. Concierge's daemon reads it, and trusts it only
//! once [`ControlFile::parse`] and its own checks of the file's owner and
//! mode pass.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The file's name, beside the daemon's socket.
pub const FILE_NAME: &str = "control.json";

/// The version this crate writes and the only one it reads.
pub const VERSION: u32 = 2;

/// The most bytes a reader takes: a larger file is refused unread.
pub const FILE_MAX_BYTES: u64 = 4_096;

/// What every URL in the file starts with: the control server binds this
/// computer's IPv4 loopback alone.
const LOOPBACK: &str = "http://127.0.0.1:";

/// The digits a token has: 128 bits in lowercase hex, as
/// `Authorization: Bearer` carries it.
const TOKEN_DIGITS: usize = 32;

/// The most characters an app version has.
const APP_VERSION_MAX: usize = 64;

/// The file's content: `{"version": 2, "url": "http://127.0.0.1:<port>",
/// "token": "<32 lowercase hex>", "appVersion": "<Ensemblr's version>",
/// "root": "<absolute path>"}`, and nothing else. No pid and no time:
/// `GET /health` with the token says whether Ensemblr is there.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlFile {
    /// [`VERSION`].
    pub version: u32,
    /// `http://127.0.0.1:<port>`, with no path.
    pub url: String,
    /// The Bridge token.
    pub token: String,
    /// The version of the Ensemblr that wrote it: both apps ship together,
    /// and Concierge connects only to its own version.
    #[serde(rename = "appVersion")]
    pub app_version: String,
    /// Ensemblr's root, which holds its Projects' clones and Workspaces:
    /// an absolute path.
    pub root: String,
}

impl fmt::Debug for ControlFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ControlFile")
            .field("version", &self.version)
            .field("url", &self.url)
            .field("token", &"…")
            .field("app_version", &self.app_version)
            .field("root", &self.root)
            .finish()
    }
}

impl ControlFile {
    /// The file for a server on `port` of the loopback, reached with
    /// `token`, written by Ensemblr `app_version` whose root is `root`.
    #[must_use]
    pub fn new(
        port: u16,
        token: impl Into<String>,
        app_version: impl Into<String>,
        root: impl Into<String>,
    ) -> Self {
        Self {
            version: VERSION,
            url: format!("{LOOPBACK}{port}"),
            token: token.into(),
            app_version: app_version.into(),
            root: root.into(),
        }
    }

    /// The bytes Ensemblr writes: one JSON object and a newline.
    #[must_use]
    pub fn to_json(&self) -> String {
        let value = json!({
            "version": self.version,
            "url": self.url,
            "token": self.token,
            "appVersion": self.app_version,
            "root": self.root,
        });
        format!("{value}\n")
    }

    /// `bytes` as a control file, once every check passes: at most
    /// [`FILE_MAX_BYTES`], JSON with exactly these five keys, version 2,
    /// a URL on the loopback with a port and nothing after it, a token of
    /// 32 lowercase hex digits, an app version of 1 to 64 printable ASCII
    /// characters and an absolute root with no control character.
    ///
    /// # Errors
    ///
    /// The first check that failed. Its message never quotes the file.
    pub fn parse(bytes: &[u8]) -> Result<Self, FileProblem> {
        if !u64::try_from(bytes.len()).is_ok_and(|length| length <= FILE_MAX_BYTES) {
            return Err(FileProblem::TooLarge);
        }
        let value: Value = serde_json::from_slice(bytes).map_err(|_| FileProblem::Malformed)?;
        match value.get("version").and_then(Value::as_u64) {
            Some(found) if u64::from(VERSION) == found => {}
            Some(found) => {
                return Err(FileProblem::Version {
                    found: u32::try_from(found).unwrap_or(u32::MAX),
                });
            }
            None => return Err(FileProblem::Malformed),
        }
        let file: Self = serde_json::from_value(value).map_err(|_| FileProblem::Malformed)?;
        if port_of(&file.url).is_none() {
            return Err(FileProblem::Url);
        }
        if !is_token(&file.token) {
            return Err(FileProblem::Token);
        }
        if !is_app_version(&file.app_version) {
            return Err(FileProblem::AppVersion);
        }
        if !Path::new(&file.root).is_absolute() || file.root.chars().any(char::is_control) {
            return Err(FileProblem::Root);
        }
        Ok(file)
    }

    /// The port its URL names, if the URL is one the file may hold.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        port_of(&self.url)
    }
}

/// Whether `text` is spelled as a token is: exactly 32 lowercase hex
/// digits.
#[must_use]
pub fn is_token(text: &str) -> bool {
    text.len() == TOKEN_DIGITS
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Whether `text` could be an app version: 1 to 64 printable ASCII
/// characters, no space.
fn is_app_version(text: &str) -> bool {
    (1..=APP_VERSION_MAX).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic())
}

/// The port of `http://127.0.0.1:<port>`, written as `u16` writes it (no
/// sign, no leading zero, not 0), with nothing after it.
fn port_of(url: &str) -> Option<u16> {
    let digits = url.strip_prefix(LOOPBACK)?;
    let port: u16 = digits.parse().ok()?;
    (port != 0 && port.to_string() == digits).then_some(port)
}

/// Why a control file isn't trusted. The messages are Concierge's to show
/// and name no content of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FileProblem {
    /// It is larger than [`FILE_MAX_BYTES`].
    #[error("Ensemblr's control file is larger than a control file can be")]
    TooLarge,
    /// It isn't JSON with exactly `version`, `url`, `token`, `appVersion`
    /// and `root`.
    #[error("Ensemblr's control file isn't the JSON Concierge reads")]
    Malformed,
    /// Another version wrote it.
    #[error(
        "Ensemblr's control file is version {found}, and this Concierge reads version {}",
        VERSION
    )]
    Version {
        /// The version it says.
        found: u32,
    },
    /// Its URL isn't `http://127.0.0.1:<port>`.
    #[error("Ensemblr's control file names an address that isn't this computer's loopback")]
    Url,
    /// Its token isn't 32 lowercase hex digits.
    #[error("Ensemblr's control file holds a token that isn't 32 lowercase hex digits")]
    Token,
    /// Its app version is empty, too long, or not printable ASCII.
    #[error("Ensemblr's control file names a version that isn't one")]
    AppVersion,
    /// Its root isn't an absolute path.
    #[error("Ensemblr's control file names a root that isn't an absolute path")]
    Root,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ControlFile, FILE_MAX_BYTES, FileProblem, is_token};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    const ROOT: &str = "/home/ada/Ensemblr";

    fn file(port: u16) -> ControlFile {
        ControlFile::new(port, TOKEN, "0.3.0", ROOT)
    }

    fn with(url: &str, token: &str) -> Vec<u8> {
        json!({"version": 2, "url": url, "token": token, "appVersion": "0.3.0", "root": ROOT})
            .to_string()
            .into_bytes()
    }

    fn parse(value: &serde_json::Value) -> Result<ControlFile, FileProblem> {
        ControlFile::parse(value.to_string().as_bytes())
    }

    #[test]
    fn the_file_ensemblr_writes_is_the_file_concierge_reads() {
        let file = file(43_127);
        let written = file.to_json();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&written).ok(),
            Some(json!({
                "version": 2,
                "url": "http://127.0.0.1:43127",
                "token": TOKEN,
                "appVersion": "0.3.0",
                "root": ROOT,
            }))
        );
        assert!(written.ends_with('\n'));
        let read = ControlFile::parse(written.as_bytes());
        assert_eq!(read.as_ref().ok(), Some(&file));
        assert_eq!(read.ok().and_then(|file| file.port()), Some(43_127));
    }

    #[test]
    fn debug_never_shows_the_token() {
        let shown = format!("{:?}", file(1));
        assert!(!shown.contains(TOKEN), "{shown}");
    }

    #[test]
    fn only_the_loopback_with_a_bare_port_is_trusted() {
        for url in ["http://127.0.0.1:1", "http://127.0.0.1:65535"] {
            assert!(ControlFile::parse(&with(url, TOKEN)).is_ok(), "{url}");
        }
        for url in [
            "http://10.0.0.1:43127",
            "http://localhost:43127",
            "https://127.0.0.1:43127",
            "http://127.0.0.1",
            "http://127.0.0.1:",
            "http://127.0.0.1:0",
            "http://127.0.0.1:065",
            "http://127.0.0.1:+65",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:43127/",
            "http://127.0.0.1:43127/mcp",
            "http://127.0.0.1:43127?x=1",
            "http://user@127.0.0.1:43127",
            "http://127.0.0.1.evil:43127",
        ] {
            assert_eq!(
                ControlFile::parse(&with(url, TOKEN)).err(),
                Some(FileProblem::Url),
                "{url}"
            );
        }
    }

    #[test]
    fn a_token_is_32_lowercase_hex_digits() {
        assert!(is_token(TOKEN));
        for bad in [
            "",
            &TOKEN[1..],
            &format!("{TOKEN}0"),
            &TOKEN.to_uppercase(),
            "0123456789abcdef0123456789abcdeg",
        ] {
            assert!(!is_token(bad), "{bad}");
            assert_eq!(
                ControlFile::parse(&with("http://127.0.0.1:1", bad)).err(),
                Some(FileProblem::Token),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_app_version_is_short_printable_ascii() {
        for good in ["0.3.0", "0.3.0-rc.1+abc"] {
            let value = json!({"version": 2, "url": "http://127.0.0.1:1", "token": TOKEN, "appVersion": good, "root": ROOT});
            assert_eq!(
                parse(&value).ok().map(|file| file.app_version),
                Some(good.to_owned())
            );
        }
        for bad in ["", "0.3 .0", "0.3.0\n", "ö", &"9".repeat(65)] {
            let value = json!({"version": 2, "url": "http://127.0.0.1:1", "token": TOKEN, "appVersion": bad, "root": ROOT});
            assert_eq!(
                parse(&value).err(),
                Some(FileProblem::AppVersion),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_root_is_an_absolute_path_without_control_characters() {
        for bad in ["", "Ensemblr", "./Ensemblr", "/home/ada/Ens\nemblr"] {
            let value = json!({"version": 2, "url": "http://127.0.0.1:1", "token": TOKEN, "appVersion": "0.3.0", "root": bad});
            assert_eq!(parse(&value).err(), Some(FileProblem::Root), "{bad:?}");
        }
    }

    #[test]
    fn anything_but_the_five_keys_of_version_2_is_refused() {
        let unknown = json!({"version": 2, "url": "http://127.0.0.1:1", "token": TOKEN, "appVersion": "0.3.0", "root": ROOT, "pid": 7});
        let missing = json!({"version": 2, "url": "http://127.0.0.1:1", "token": TOKEN, "appVersion": "0.3.0"});
        let earlier = json!({"version": 1, "url": "http://127.0.0.1:1", "token": TOKEN});
        let later = json!({"version": 3, "url": "http://127.0.0.1:1", "token": TOKEN, "more": 1});
        assert_eq!(parse(&unknown).err(), Some(FileProblem::Malformed));
        assert_eq!(parse(&missing).err(), Some(FileProblem::Malformed));
        assert_eq!(parse(&json!([])).err(), Some(FileProblem::Malformed));
        assert_eq!(
            parse(&earlier).err(),
            Some(FileProblem::Version { found: 1 })
        );
        assert_eq!(parse(&later).err(), Some(FileProblem::Version { found: 3 }));
        assert_eq!(
            FileProblem::Version { found: 1 }.to_string(),
            "Ensemblr's control file is version 1, and this Concierge reads version 2"
        );
        assert_eq!(
            ControlFile::parse(b"not json").err(),
            Some(FileProblem::Malformed)
        );
        let huge = vec![b' '; usize::try_from(FILE_MAX_BYTES).unwrap_or(4_096) + 1];
        assert_eq!(ControlFile::parse(&huge).err(), Some(FileProblem::TooLarge));
    }
}
