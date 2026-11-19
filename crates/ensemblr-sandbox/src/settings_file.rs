//! The user's sandbox settings file as Settings edits it (ADR 0048): where
//! it is, whether the daemon may change it, and replacing the hosts under
//! `network.allow` and in MCP servers' exceptions while everything else in
//! it stays as the user wrote it.

use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt as _;

use crate::config::{Config, ConfigError};
use crate::network::HostPattern;

/// Where Nix keeps what it builds. Nothing in it ever changes, and a file
/// linked into it is written by Nix or home-manager.
const NIX_STORE: &str = "/nix/store";

/// The mode of a settings file the daemon makes. It names hosts, not
/// secrets, but nobody else needs to read it.
const NEW_FILE_MODE: u32 = 0o600;

/// The settings file, as Settings shows it.
#[derive(Debug)]
pub struct SettingsFile {
    /// Where Concierge reads it.
    pub path: PathBuf,
    /// Where `path` leads when it is a link, such as into the Nix store.
    pub link: Option<PathBuf>,
    /// Why the daemon can't change it, or `None` when it can.
    pub read_only: Option<String>,
    /// What it says, or why it can't be read. A file that isn't there says
    /// nothing, which is the default.
    pub config: Result<Config, ConfigError>,
}

/// Why the hosts in the settings file couldn't be replaced.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    /// The daemon can't change the file; the reason says why.
    #[error("{reason}")]
    ReadOnly {
        /// Why, in words for the user.
        reason: String,
    },
    /// No MCP server has an exception by that name.
    #[error("sandbox.json has no exception for an MCP server called \"{name}\"")]
    UnknownServer {
        /// The name asked for.
        name: String,
    },
    /// The file is there but can't be read, or isn't valid. Writing over
    /// it would lose what the user wrote.
    #[error("{source}. Fix the file first: Concierge doesn't write over settings it can't read.")]
    Unreadable {
        /// What's wrong with it.
        source: ConfigError,
    },
    /// The new file couldn't be written. The old one is still there.
    #[error("couldn't write {}: {source}", path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

impl SettingsFile {
    /// Reads the settings file at `path`, with `~/` meaning `home`.
    pub async fn read(path: &Path, home: &Path) -> Self {
        let place = Place::of(path).await;
        Self {
            path: path.to_owned(),
            read_only: place.read_only(path).await,
            link: place.link,
            config: Config::load(path, home).await,
        }
    }
}

/// New hosts for the settings file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostsEdit {
    /// The hosts under `network.allow`, for Folder access.
    pub allow: Vec<HostPattern>,
    /// The hosts of MCP servers' exceptions, by the server's name. A server
    /// left out keeps its hosts.
    pub servers: Vec<(String, Vec<HostPattern>)>,
}

/// Replaces the hosts in the settings file at `path` with what `edit`
/// says, keeping everything else in it, a server's paths included, and the
/// order of its keys. A host listed twice is kept once. The new file
/// replaces the old one in a single step, so a reader never sees half of
/// it, and a link stays a link: the file it leads to is replaced. Returns
/// the settings as they now are.
///
/// # Errors
///
/// An [`EditError`] when the file is read-only, can't be read or isn't
/// valid, names no exception for one of `edit`'s servers, or the new one
/// can't be written.
pub async fn replace_hosts(
    path: &Path,
    home: &Path,
    edit: &HostsEdit,
) -> Result<Config, EditError> {
    let place = Place::of(path).await;
    if let Some(reason) = place.read_only(path).await {
        return Err(EditError::ReadOnly { reason });
    }
    let text = match fs::read_to_string(&place.target).await {
        Ok(text) => Some(text),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(source) => {
            return Err(EditError::Unreadable {
                source: ConfigError::Read {
                    path: path.to_owned(),
                    source,
                },
            });
        }
    };
    let mut root = match &text {
        Some(text) => {
            Config::parse(text, path, home).map_err(|source| EditError::Unreadable { source })?;
            // `Config::parse` reads a positional array too; written back as
            // an object, it would lose what it held.
            match serde_json::from_str::<Value>(text) {
                Ok(Value::Object(root)) => root,
                _ => return Err(not_an_object(path, "the settings aren't a JSON object")),
            }
        }
        None if edit.allow.is_empty() && edit.servers.is_empty() => {
            return Ok(Config::default());
        }
        None => Map::new(),
    };
    for (name, hosts) in &edit.servers {
        let server = root
            .get_mut("mcpServers")
            .and_then(Value::as_object_mut)
            .and_then(|servers| servers.get_mut(name))
            .and_then(Value::as_object_mut)
            .ok_or_else(|| EditError::UnknownServer { name: name.clone() })?;
        set_hosts(server, "hosts", hosts);
    }
    let network = root
        .entry("network")
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(network) = network else {
        return Err(not_an_object(path, "`network` isn't a JSON object"));
    };
    set_hosts(network, "allow", &edit.allow);
    if root
        .get("network")
        .and_then(Value::as_object)
        .is_some_and(Map::is_empty)
    {
        root.shift_remove("network");
    }
    let mut contents =
        serde_json::to_string_pretty(&Value::Object(root)).map_err(|error| EditError::Write {
            path: path.to_owned(),
            source: io::Error::other(error),
        })?;
    contents.push('\n');
    let config =
        Config::parse(&contents, path, home).map_err(|source| EditError::Unreadable { source })?;
    write_atomically(&place.target, contents.as_bytes())
        .await
        .map_err(|source| EditError::Write {
            path: place.target.clone(),
            source,
        })?;
    Ok(config)
}

/// The refusal of settings `Config::parse` reads positionally: written back
/// as an object, they would lose what they held, or keep it unedited.
fn not_an_object(path: &Path, why: &'static str) -> EditError {
    EditError::Unreadable {
        source: ConfigError::Invalid {
            path: path.to_owned(),
            source: <serde_json::Error as serde::de::Error>::custom(why),
        },
    }
}

/// Puts `hosts` under `key` in `object`, each once, in order. An empty list
/// leaves no `key`.
fn set_hosts(object: &mut Map<String, Value>, key: &str, hosts: &[HostPattern]) {
    let mut values: Vec<Value> = Vec::with_capacity(hosts.len());
    for host in hosts {
        let host = Value::String(host.to_string());
        if !values.contains(&host) {
            values.push(host);
        }
    }
    if values.is_empty() {
        object.shift_remove(key);
    } else {
        object.insert(key.to_owned(), Value::Array(values));
    }
}

/// Where the settings file's contents are.
struct Place {
    /// What `path` links to, as the link says it, made absolute, when
    /// `path` itself is a link.
    link: Option<PathBuf>,
    /// The file whose contents a write replaces, with every link on the
    /// way resolved: in a directory linked elsewhere too, such as one
    /// home-manager links whole into the Nix store.
    target: PathBuf,
}

impl Place {
    async fn of(path: &Path) -> Self {
        let link = match fs::symlink_metadata(path).await {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                fs::read_link(path).await.ok().map(|link| {
                    path.parent()
                        .map_or_else(|| link.clone(), |parent| parent.join(&link))
                })
            }
            _ => None,
        };
        let target = if let Ok(target) = fs::canonicalize(path).await {
            target
        } else {
            // Not there yet, or a link to nothing: resolve what leads to it.
            let named = link.clone().unwrap_or_else(|| path.to_owned());
            match (named.parent(), named.file_name()) {
                (Some(parent), Some(name)) => fs::canonicalize(parent)
                    .await
                    .map_or_else(|_| named.clone(), |parent| parent.join(name)),
                _ => named,
            }
        };
        Self { link, target }
    }

    /// Why the daemon can't change the file at `path`, or `None` when it can.
    async fn read_only(&self, path: &Path) -> Option<String> {
        if self.target.starts_with(NIX_STORE) {
            return Some(
                "The file leads into the Nix store, where Nix or home-manager put it, so \
                 Concierge can't change it. Change the hosts where you configure it."
                    .to_owned(),
            );
        }
        match fs::metadata(&self.target).await {
            Ok(metadata) if metadata.permissions().readonly() => {
                return Some(format!("{} is read-only.", self.target.display()));
            }
            Err(error) if error.kind() == ErrorKind::NotFound && self.link.is_some() => {
                return Some(format!(
                    "{} links to {}, which isn't there.",
                    path.display(),
                    self.target.display()
                ));
            }
            _ => {}
        }
        let directory = self.target.parent()?;
        match fs::metadata(directory).await {
            Ok(metadata) if metadata.permissions().readonly() => Some(format!(
                "Concierge can't write in {}, where the file is.",
                directory.display()
            )),
            _ => None,
        }
    }
}

/// Replaces `target` with `contents` in one step: a file beside it takes
/// them first, then takes its name. It keeps `target`'s mode, or gets
/// [`NEW_FILE_MODE`] when there was none.
async fn write_atomically(target: &Path, contents: &[u8]) -> io::Result<()> {
    let directory = target
        .parent()
        .ok_or_else(|| io::Error::other("the settings file has no directory"))?;
    fs::create_dir_all(directory).await?;
    let name = target
        .file_name()
        .map_or_else(|| "sandbox.json".into(), |name| name.to_string_lossy());
    let temporary = directory.join(format!(".{name}.{}.tmp", std::process::id()));
    let mode = fs::metadata(target)
        .await
        .map_or(NEW_FILE_MODE, |metadata| {
            metadata.permissions().mode() & 0o7777
        });
    // Left by a daemon that stopped halfway; nothing else uses the name.
    let _stale = fs::remove_file(&temporary).await;
    let written = async {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)
            .await?;
        file.write_all(contents).await?;
        file.sync_all().await?;
        drop(file);
        // The mode `open` was given is narrowed by the umask.
        fs::set_permissions(&temporary, std::fs::Permissions::from_mode(mode)).await?;
        fs::rename(&temporary, target).await
    }
    .await;
    if let Err(error) = written {
        let _cleanup = fs::remove_file(&temporary).await;
        return Err(error);
    }
    if let Ok(directory) = fs::File::open(directory).await {
        let _synced = directory.sync_all().await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::path::Path;

    use serde_json::{Value, json};

    use super::{EditError, HostsEdit, SettingsFile, replace_hosts};
    use crate::config::ConfigError;
    use crate::network::HostPattern;

    const HOME: &str = "/home/ada";

    fn hosts(texts: &[&str]) -> Vec<HostPattern> {
        texts.iter().map(|text| text.parse().unwrap()).collect()
    }

    fn allow(texts: &[&str]) -> HostsEdit {
        HostsEdit {
            allow: hosts(texts),
            servers: Vec::new(),
        }
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn replacing_the_hosts_keeps_the_servers_and_the_order_of_the_keys() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        std::fs::write(
            &path,
            r#"{
              "network": { "allow": ["pypi.org"] },
              "mcpServers": {
                "notes": { "write": ["~/Notes"], "read": ["~/Notes"], "hosts": ["api.notes.app"] }
              }
            }"#,
        )
        .unwrap();

        let config = replace_hosts(
            &path,
            Path::new(HOME),
            &allow(&["mcp.linear.app", "*.Example.com", "mcp.linear.app"]),
        )
        .await
        .unwrap();

        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            read_json(&path),
            json!({
                "network": { "allow": ["mcp.linear.app", "*.example.com"] },
                "mcpServers": {
                    "notes": { "write": ["~/Notes"], "read": ["~/Notes"], "hosts": ["api.notes.app"] }
                }
            })
        );
        assert!(written.find("network") < written.find("mcpServers"));
        assert!(written.find("\"write\"") < written.find("\"read\""));
        assert!(written.ends_with("}\n"));
        assert_eq!(config.allow.len(), 2);
        assert_eq!(config.servers[0].name, "notes");
    }

    #[tokio::test]
    async fn a_file_that_isnt_an_object_is_refused_and_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        let positional =
            r#"[{ "allow": ["a.example"] }, { "notes": { "hosts": ["api.notes.app"] } }]"#;
        std::fs::write(&path, positional).unwrap();

        let refused = replace_hosts(&path, Path::new(HOME), &allow(&["b.example"])).await;

        assert!(matches!(
            refused,
            Err(EditError::Unreadable {
                source: ConfigError::Invalid { .. }
            })
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), positional);
    }

    #[tokio::test]
    async fn a_network_that_isnt_an_object_is_refused_and_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        let positional = r#"{ "network": [["a.example"]] }"#;
        std::fs::write(&path, positional).unwrap();

        let refused = replace_hosts(&path, Path::new(HOME), &allow(&[])).await;

        assert!(matches!(
            refused,
            Err(EditError::Unreadable {
                source: ConfigError::Invalid { .. }
            })
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), positional);
    }

    #[tokio::test]
    async fn the_first_host_makes_the_file_and_removing_the_last_keeps_the_rest() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("concierge").join("sandbox.json");

        replace_hosts(&path, Path::new(HOME), &allow(&["mcp.linear.app"]))
            .await
            .unwrap();
        assert_eq!(
            read_json(&path),
            json!({ "network": { "allow": ["mcp.linear.app"] } })
        );
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        std::fs::write(
            &path,
            r#"{ "network": { "allow": ["a.example"] }, "mcpServers": {} }"#,
        )
        .unwrap();
        replace_hosts(&path, Path::new(HOME), &HostsEdit::default())
            .await
            .unwrap();
        assert_eq!(read_json(&path), json!({ "mcpServers": {} }));
    }

    #[tokio::test]
    async fn a_servers_hosts_are_replaced_and_its_paths_and_the_other_servers_stay() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        std::fs::write(
            &path,
            r#"{ "mcpServers": {
                "linear": { "read": ["~/Linear"] },
                "notes": { "hosts": ["api.notes.app"], "write": ["~/Notes"] }
            } }"#,
        )
        .unwrap();
        let edit = HostsEdit {
            allow: Vec::new(),
            servers: vec![
                ("linear".to_owned(), hosts(&["mcp.linear.app"])),
                ("notes".to_owned(), Vec::new()),
            ],
        };

        let config = replace_hosts(&path, Path::new(HOME), &edit).await.unwrap();

        assert_eq!(
            read_json(&path),
            json!({ "mcpServers": {
                "linear": { "read": ["~/Linear"], "hosts": ["mcp.linear.app"] },
                "notes": { "write": ["~/Notes"] }
            } })
        );
        assert_eq!(config.servers[0].hosts, hosts(&["mcp.linear.app"]));
        let unknown = HostsEdit {
            allow: Vec::new(),
            servers: vec![("ledger".to_owned(), hosts(&["ledger.app"]))],
        };
        let error = replace_hosts(&path, Path::new(HOME), &unknown)
            .await
            .unwrap_err();
        assert!(matches!(error, EditError::UnknownServer { ref name } if name == "ledger"));
    }

    #[tokio::test]
    async fn no_hosts_and_no_file_writes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");

        replace_hosts(&path, Path::new(HOME), &HostsEdit::default())
            .await
            .unwrap();

        assert!(!path.exists());
    }

    #[tokio::test]
    async fn an_invalid_file_is_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        let text = r#"{ "netwrok": { "allow": ["pypi.org"] } }"#;
        std::fs::write(&path, text).unwrap();

        let error = replace_hosts(&path, Path::new(HOME), &allow(&["mcp.linear.app"]))
            .await
            .unwrap_err();

        assert!(matches!(
            error,
            EditError::Unreadable {
                source: ConfigError::Invalid { .. }
            }
        ));
        assert!(error.to_string().contains("Fix the file first"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        let file = SettingsFile::read(&path, Path::new(HOME)).await;
        assert!(file.config.is_err());
        assert_eq!(file.read_only, None);
    }

    #[tokio::test]
    async fn a_link_stays_a_link_and_its_file_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let dotfiles = directory.path().join("dotfiles");
        std::fs::create_dir(&dotfiles).unwrap();
        let real = dotfiles.join("sandbox.json");
        std::fs::write(&real, "{}").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
        let path = directory.path().join("sandbox.json");
        symlink(&real, &path).unwrap();

        replace_hosts(&path, Path::new(HOME), &allow(&["mcp.linear.app"]))
            .await
            .unwrap();

        assert!(
            std::fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            read_json(&real),
            json!({ "network": { "allow": ["mcp.linear.app"] } })
        );
        let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        let file = SettingsFile::read(&path, Path::new(HOME)).await;
        assert_eq!(file.link, Some(real));
        assert_eq!(file.read_only, None);
    }

    #[tokio::test]
    async fn a_read_only_file_is_reported_and_not_written() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        std::fs::write(&path, r#"{ "network": { "allow": ["pypi.org"] } }"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();

        let file = SettingsFile::read(&path, Path::new(HOME)).await;
        let error = replace_hosts(&path, Path::new(HOME), &HostsEdit::default())
            .await
            .unwrap_err();

        assert!(file.read_only.unwrap().ends_with("is read-only."));
        assert!(file.config.is_ok());
        assert!(matches!(error, EditError::ReadOnly { .. }));
        assert_eq!(read_json(&path)["network"]["allow"], json!(["pypi.org"]));
    }

    #[tokio::test]
    async fn a_new_file_in_a_linked_directory_is_written_where_the_link_leads() {
        let directory = tempfile::tempdir().unwrap();
        let real = directory.path().join("dotfiles");
        std::fs::create_dir(&real).unwrap();
        let linked = directory.path().join("concierge");
        symlink(&real, &linked).unwrap();
        let path = linked.join("sandbox.json");

        replace_hosts(&path, Path::new(HOME), &allow(&["mcp.linear.app"]))
            .await
            .unwrap();

        assert!(
            std::fs::symlink_metadata(&linked)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            read_json(&real.join("sandbox.json")),
            json!({ "network": { "allow": ["mcp.linear.app"] } })
        );
        assert_eq!(SettingsFile::read(&path, Path::new(HOME)).await.link, None);
    }

    #[tokio::test]
    async fn a_link_into_the_nix_store_is_read_only() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sandbox.json");
        symlink("/nix/store/0000-home-manager-files/sandbox.json", &path).unwrap();

        let file = SettingsFile::read(&path, Path::new(HOME)).await;

        assert_eq!(
            file.link.as_deref(),
            Some(Path::new("/nix/store/0000-home-manager-files/sandbox.json"))
        );
        assert!(file.read_only.unwrap().contains("Nix store"));
        assert!(matches!(
            replace_hosts(&path, Path::new(HOME), &HostsEdit::default()).await,
            Err(EditError::ReadOnly { .. })
        ));
    }
}
