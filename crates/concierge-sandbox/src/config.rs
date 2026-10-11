//! The user's sandbox settings: extra hosts for Folder access, and the
//! exceptions an MCP server needs to start inside the sandbox.
//!
//! They live in `sandbox.json` in Concierge's configuration directory:
//!
//! ```json
//! {
//!   "network": { "allow": ["pypi.org", "*.example.com"] },
//!   "mcpServers": {
//!     "notes": { "read": ["~/Notes"], "write": ["~/Notes/Inbox"], "hosts": ["api.notes.app"] }
//!   }
//! }
//! ```
//!
//! An MCP server runs in the same sandbox as `claude`, so its exception
//! widens the whole sandbox of every Task below Full access. Claude Code's
//! own file tools still can't reach an exception's paths.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::network::HostPattern;

/// The user's sandbox settings. The default has no extra hosts and no
/// exceptions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Hosts a Task at Folder access may reach on top of the defaults.
    pub allow: Vec<HostPattern>,
    /// Exceptions for MCP servers that need more than a sandbox gives.
    pub servers: Vec<ServerException>,
}

/// What one MCP server may reach on top of what the sandbox gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerException {
    /// The server's name, as Claude Code knows it.
    pub name: String,
    /// Paths it may read.
    pub read: Vec<PathBuf>,
    /// Paths it may read and write.
    pub write: Vec<PathBuf>,
    /// Hosts it may reach at every level below Full access.
    pub hosts: Vec<HostPattern>,
}

/// Why the sandbox settings couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file is there but couldn't be read.
    #[error("couldn't read {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The file isn't valid.
    #[error("{} isn't valid: {source}", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// What's wrong with it.
        source: serde_json::Error,
    },
    /// A path in it is neither absolute nor under `~/`.
    #[error("{}: the path `{text}` must be absolute or start with `~/`", path.display())]
    RelativePath {
        /// The file.
        path: PathBuf,
        /// The path as written.
        text: String,
    },
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    network: Network,
    #[serde(default, rename = "mcpServers")]
    servers: BTreeMap<String, Server>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Network {
    #[serde(default, deserialize_with = "host_patterns")]
    allow: Vec<HostPattern>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Server {
    #[serde(default)]
    read: Vec<String>,
    #[serde(default)]
    write: Vec<String>,
    #[serde(default, deserialize_with = "host_patterns")]
    hosts: Vec<HostPattern>,
}

/// Reads a list of hosts, refusing the first that isn't a [`HostPattern`].
fn host_patterns<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<HostPattern>, D::Error> {
    Vec::<String>::deserialize(deserializer)?
        .into_iter()
        .map(|text| text.parse().map_err(D::Error::custom))
        .collect()
}

impl Config {
    /// Reads the settings from `path`, with `~/` meaning `home`. A file that
    /// isn't there gives the default.
    ///
    /// # Errors
    ///
    /// A [`ConfigError`] when the file can't be read or isn't valid.
    pub async fn load(path: &Path, home: &Path) -> Result<Self, ConfigError> {
        match tokio::fs::read_to_string(path).await {
            Ok(text) => Self::parse(&text, path, home),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Read {
                path: path.to_owned(),
                source,
            }),
        }
    }

    /// Reads the settings from `text`, the contents of the file at `path`.
    ///
    /// # Errors
    ///
    /// A [`ConfigError`] when the text isn't valid.
    pub fn parse(text: &str, path: &Path, home: &Path) -> Result<Self, ConfigError> {
        let file: File = serde_json::from_str(text).map_err(|source| ConfigError::Invalid {
            path: path.to_owned(),
            source,
        })?;
        let expand = |texts: Vec<String>| -> Result<Vec<PathBuf>, ConfigError> {
            texts
                .into_iter()
                .map(|text| {
                    expand_home(&text, home).ok_or_else(|| ConfigError::RelativePath {
                        path: path.to_owned(),
                        text,
                    })
                })
                .collect()
        };
        let servers = file
            .servers
            .into_iter()
            .map(|(name, server)| {
                Ok(ServerException {
                    name,
                    read: expand(server.read)?,
                    write: expand(server.write)?,
                    hosts: server.hosts,
                })
            })
            .collect::<Result<_, ConfigError>>()?;
        Ok(Self {
            allow: file.network.allow,
            servers,
        })
    }
}

/// `text` as an absolute path, with a leading `~` meaning `home`, or `None`
/// for a relative path.
fn expand_home(text: &str, home: &Path) -> Option<PathBuf> {
    let path = if text == "~" {
        home.to_owned()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(text)
    };
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Config, ConfigError};

    fn parse(text: &str) -> Result<Config, ConfigError> {
        Config::parse(text, Path::new("/cfg/sandbox.json"), Path::new("/home/ada"))
    }

    #[test]
    fn an_empty_object_is_the_default() {
        assert_eq!(parse("{}").unwrap(), Config::default());
    }

    #[test]
    fn hosts_and_server_exceptions_are_read_with_the_home_directory_expanded() {
        let config = parse(
            r#"{
                "network": { "allow": ["pypi.org", "*.Example.com"] },
                "mcpServers": {
                    "notes": { "read": ["~/Notes", "/srv/notes"], "write": ["~"], "hosts": ["api.notes.app"] }
                }
            }"#,
        )
        .unwrap();

        let allow: Vec<String> = config.allow.iter().map(ToString::to_string).collect();
        assert_eq!(allow, ["pypi.org", "*.example.com"]);
        let notes = &config.servers[0];
        assert_eq!(notes.name, "notes");
        assert_eq!(
            notes.read,
            [
                PathBuf::from("/home/ada/Notes"),
                PathBuf::from("/srv/notes")
            ]
        );
        assert_eq!(notes.write, [PathBuf::from("/home/ada")]);
        assert_eq!(notes.hosts[0].to_string(), "api.notes.app");
    }

    #[test]
    fn a_relative_path_is_refused_and_named() {
        let error = parse(r#"{ "mcpServers": { "x": { "read": ["Notes"] } } }"#).unwrap_err();

        assert!(matches!(error, ConfigError::RelativePath { ref text, .. } if text == "Notes"));
        assert!(error.to_string().contains("`Notes`"));
    }

    #[test]
    fn a_misspelled_key_or_a_bad_host_is_refused() {
        assert!(matches!(
            parse(r#"{ "netwrok": {} }"#),
            Err(ConfigError::Invalid { .. })
        ));
        assert!(matches!(
            parse(r#"{ "network": { "allow": ["a b"] } }"#),
            Err(ConfigError::Invalid { .. })
        ));
    }

    #[tokio::test]
    async fn a_missing_file_is_the_default() {
        let directory = tempfile::tempdir().unwrap();

        let config = Config::load(
            &directory.path().join("sandbox.json"),
            Path::new("/home/ada"),
        )
        .await
        .unwrap();

        assert_eq!(config, Config::default());
    }
}
