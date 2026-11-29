//! Where Ensemblr keeps its state (ADR 0106). Every place comes from
//! [`resolve`]; anything that builds one from a default path of its own is
//! a bug.
//!
//! The product owns one set of defaults and exact environment variables
//! (ADR 0218). [`forbidden`] refuses Concierge's places to every run, and the
//! installed app's own defaults to scratch runs ([`Isolation`]).
//!
//! Path resolution takes the environment as an [`Env`] and the
//! [`Platform`] whose defaults apply.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::product::{Channel, Product};
use crate::root::ManagedDir;

/// Moves every place under one directory, for tests and `just bench`.
pub const DIRS: &str = "ENSEMBLR_DIRS";
/// Replaces the root.
pub const ROOT: &str = "ENSEMBLR_ROOT";
/// Replaces the config directory.
pub const CONFIG_DIR: &str = "ENSEMBLR_CONFIG_DIR";
/// Replaces the data directory.
pub const DATA_DIR: &str = "ENSEMBLR_DATA_DIR";
/// Replaces the daemon's socket.
pub const SOCKET: &str = "ENSEMBLR_SOCKET";

/// Every variable that moves a place, most specific last.
pub const VARIABLES: [&str; 5] = [DIRS, ROOT, CONFIG_DIR, DATA_DIR, SOCKET];

/// Every place variable for `channel`, most specific last.
#[must_use]
pub const fn variables(channel: Channel) -> [&'static str; 5] {
    let environment = channel.spec().environment;
    [
        environment.dirs,
        environment.root,
        environment.config_dir,
        environment.data_dir,
        environment.socket,
    ]
}

/// The platform whose defaults apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// XDG directories.
    Linux,
    /// `~/Library/Application Support/Ensemblr`.
    Macos,
}

/// The variables the places depend on, as the process has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// `HOME`.
    pub home: Option<OsString>,
    /// `XDG_CONFIG_HOME`.
    pub xdg_config_home: Option<OsString>,
    /// `XDG_DATA_HOME`.
    pub xdg_data_home: Option<OsString>,
    /// `XDG_STATE_HOME`.
    pub xdg_state_home: Option<OsString>,
    /// `TMPDIR`.
    pub tmpdir: Option<OsString>,
    /// `XDG_RUNTIME_DIR`.
    pub xdg_runtime_dir: Option<OsString>,
    /// [`DIRS`].
    pub dirs: Option<OsString>,
    /// [`ROOT`].
    pub root: Option<OsString>,
    /// [`CONFIG_DIR`].
    pub config_dir: Option<OsString>,
    /// [`DATA_DIR`].
    pub data_dir: Option<OsString>,
    /// [`SOCKET`].
    pub socket: Option<OsString>,
}

impl Env {
    /// The variables as `lookup` reads them, such as `std::env::var_os`.
    #[must_use]
    pub fn from_vars(channel: Channel, lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let environment = channel.spec().environment;
        Self {
            home: lookup("HOME"),
            xdg_config_home: lookup("XDG_CONFIG_HOME"),
            xdg_data_home: lookup("XDG_DATA_HOME"),
            xdg_state_home: lookup("XDG_STATE_HOME"),
            tmpdir: lookup("TMPDIR"),
            xdg_runtime_dir: lookup("XDG_RUNTIME_DIR").or_else(runtime_dir_fallback),
            dirs: lookup(environment.dirs),
            root: lookup(environment.root),
            config_dir: lookup(environment.config_dir),
            data_dir: lookup(environment.data_dir),
            socket: lookup(environment.socket),
        }
    }
}

/// `/run/user/<uid>` when `XDG_RUNTIME_DIR` is unset, as in an `ssh`
/// session without PAM, and that folder is there and this user's. Linux
/// only: the one place this crate looks at the file system, so that
/// `ensemblr daemon pipe` finds the daemon's socket over `ssh` (ADR 0193).
#[cfg(target_os = "linux")]
fn runtime_dir_fallback() -> Option<OsString> {
    use std::os::unix::fs::MetadataExt as _;
    let (uid, dir) = runtime_dir_for_user()?;
    let meta = std::fs::metadata(&dir).ok()?;
    (meta.is_dir() && meta.uid() == uid).then(|| dir.into_os_string())
}

/// The current Linux user's conventional runtime directory, even before it exists.
#[cfg(target_os = "linux")]
fn runtime_dir_for_user() -> Option<(u32, PathBuf)> {
    use std::os::unix::fs::MetadataExt as _;
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    Some((uid, PathBuf::from(format!("/run/user/{uid}"))))
}

/// Other platforms have no Linux runtime directory fallback.
#[cfg(not(target_os = "linux"))]
const fn runtime_dir_fallback() -> Option<OsString> {
    None
}

/// Where everything is. Every path is absolute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places {
    /// The root: one folder per [`ManagedDir`].
    pub root: PathBuf,
    /// Where `config.json` is.
    pub config_dir: PathBuf,
    /// The store, logs and the daemon's other files.
    pub data_dir: PathBuf,
    /// The daemon's socket.
    pub socket: PathBuf,
}

impl Places {
    /// Every place under `dir`, as [`DIRS`] lays them out: `root/`,
    /// `config/`, `data/` and `run/daemon.sock`. Short, so the socket's path
    /// fits in `sun_path` even under a deep temporary directory.
    #[must_use]
    pub fn under(dir: &Path) -> Self {
        Self {
            root: dir.join("root"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            socket: dir.join("run").join("daemon.sock"),
        }
    }

    /// Where cloned Projects go: `<root>/repos/<repo-slug>`.
    #[must_use]
    pub fn repos(&self) -> PathBuf {
        self.root.join(ManagedDir::Repos.name())
    }

    /// Where worktrees go: `<root>/workspaces/<repo-slug>/<workspace-slug>`.
    #[must_use]
    pub fn workspaces(&self) -> PathBuf {
        self.root.join(ManagedDir::Workspaces.name())
    }

    /// Where Child worktrees go (ADR 0205):
    /// `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`.
    #[must_use]
    pub fn worktrees(&self) -> PathBuf {
        self.root.join(ManagedDir::Worktrees.name())
    }

    /// Where archived `.context/` folders go:
    /// `<root>/archived-contexts/<repo-slug>/<workspace-slug>-<timestamp>`.
    #[must_use]
    pub fn archived_contexts(&self) -> PathBuf {
        self.root.join(ManagedDir::ArchivedContexts.name())
    }

    /// `config.json`.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join(crate::config::FILE)
    }

    /// The SQLite file of the log and the local tables.
    #[must_use]
    pub fn database(&self) -> PathBuf {
        self.data_dir.join("store.sqlite3")
    }

    /// The daemon's own log, when it runs detached.
    #[must_use]
    pub fn log_file(&self) -> PathBuf {
        self.data_dir.join("daemon.log")
    }

    /// The Environment's id, one line its daemon mints the first time it
    /// starts and keeps (ADR 0193).
    #[must_use]
    pub fn environment_id_file(&self) -> PathBuf {
        self.data_dir.join("environment-id")
    }

    /// Where the app keeps what it fetched from other Environments, such as
    /// pictures (ADR 0193): beside the app's own view state.
    #[must_use]
    pub fn app_cache_dir(&self) -> PathBuf {
        self.data_dir.join("app-cache")
    }

    /// Why the daemon last refused to start, which it writes as it stops
    /// and removes once it starts: under launchd a client can't read the
    /// daemon's exit status, so it reads this instead.
    #[must_use]
    pub fn refusal_file(&self) -> PathBuf {
        self.data_dir.join("daemon-refusal")
    }

    /// The app's own view state: what is open, the sidebar's order and
    /// collapse, the window's size (ADR 0105: the app keeps only view
    /// state).
    #[must_use]
    pub fn app_layout(&self) -> PathBuf {
        self.data_dir.join("app").join("layout.json")
    }

    /// The directory of the app's single-instance socket and lock, beside
    /// the daemon's socket (phase 7 Q15).
    #[must_use]
    pub fn app_instance_dir(&self) -> PathBuf {
        self.socket
            .parent()
            .map_or_else(|| self.data_dir.clone(), Path::to_path_buf)
    }

    /// The tunnel socket the app's Fleet route connects to (ADR 0195),
    /// `fleet.sock` beside the daemon's socket.
    #[must_use]
    pub fn fleet_tunnel_socket(&self) -> PathBuf {
        self.app_instance_dir().join("fleet.sock")
    }

    /// The Concierge Bridge's `control.json` (ADR 0112, ADR 0124), beside
    /// the daemon's socket in its private directory. Its name is
    /// `ensemblr_bridge::file::FILE_NAME`.
    #[must_use]
    pub fn control_file(&self) -> PathBuf {
        self.app_instance_dir().join("control.json")
    }
}

/// Why the places couldn't be worked out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlacesError {
    /// A variable holds a relative path.
    #[error("{variable} is not an absolute path")]
    Relative {
        /// The variable.
        variable: &'static str,
    },
    /// A scratch process tried to use an installed app's place.
    #[error("protected place: {}", path.display())]
    Forbidden {
        /// The refused place.
        path: PathBuf,
    },
    /// A variable a default needs isn't set, such as `HOME`, or
    /// `XDG_RUNTIME_DIR` for the socket on Linux.
    #[error("{variable} is not set")]
    Unset {
        /// The variable.
        variable: &'static str,
    },
}

/// The places, from the variables in `env`. Per place, its own variable
/// wins, then [`DIRS`], then the default:
///
/// | Place | Linux | macOS |
/// | --- | --- | --- |
/// | root | `~/Ensemblr` | `~/Ensemblr` |
/// | config | `$XDG_CONFIG_HOME/ensemblr`, or `~/.config/ensemblr` | `~/Library/Application Support/Ensemblr` |
/// | data | `$XDG_DATA_HOME/ensemblr`, or `~/.local/share/ensemblr` | the same as config |
/// | socket | `$XDG_RUNTIME_DIR/ensemblr/daemon.sock` | `daemon.sock` in the data directory |
///
/// An empty variable counts as unset. An `XDG_*` variable that isn't an
/// absolute path is ignored, as the XDG specification says; an
/// `ENSEMBLR_*` one, or `HOME`, is an error.
///
/// # Errors
///
/// [`PlacesError::Relative`] for a relative path, [`PlacesError::Unset`]
/// for a missing variable a default needs.
pub fn resolve(env: &Env, platform: Platform, channel: Channel) -> Result<Places, PlacesError> {
    resolve_with(env, platform, channel, None)
}

/// The places for `product`, using checkout-specific defaults for a developer build.
///
/// # Errors
///
/// As [`resolve`].
pub fn resolve_for(env: &Env, platform: Platform, product: Product) -> Result<Places, PlacesError> {
    let checkout = (!product.is_release_build()).then(checkout_hash);
    resolve_with(env, platform, product.channel, checkout.as_deref())
}

/// A short hash of the Cargo workspace root, four levels above the crate.
fn checkout_hash() -> String {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.ancestors().nth(4).unwrap_or(manifest_dir);
    let digest = format!("{:x}", Sha256::digest(root.as_os_str().as_encoded_bytes()));
    digest[..12].to_owned()
}

/// Resolves the four places from `env`, using developer defaults when `checkout` names a checkout hash.
fn resolve_with(
    env: &Env,
    platform: Platform,
    channel: Channel,
    checkout: Option<&str>,
) -> Result<Places, PlacesError> {
    let spec = channel.spec();
    let variables = spec.environment;
    let developer_dir = |name: &str| -> Option<Result<PathBuf, PlacesError>> {
        checkout.map(|hash| developer_state(env, platform).map(|state| state.join(hash).join(name)))
    };
    let under = own(env.dirs.as_ref(), variables.dirs)?.map(|dir| Places::under(&dir));
    let under = under.as_ref();
    let root = place(
        env.root.as_ref(),
        variables.root,
        under.map(|p| &p.root),
        || developer_dir("root").unwrap_or_else(|| Ok(home(env)?.join(spec.root_dir))),
    )?;
    let config_dir = place(
        env.config_dir.as_ref(),
        variables.config_dir,
        under.map(|p| &p.config_dir),
        || developer_dir("config").unwrap_or_else(|| default_config_dir(env, platform, channel)),
    )?;
    let data_dir = place(
        env.data_dir.as_ref(),
        variables.data_dir,
        under.map(|p| &p.data_dir),
        || developer_dir("data").unwrap_or_else(|| default_data_dir(env, platform, channel)),
    )?;
    let socket = place(
        env.socket.as_ref(),
        variables.socket,
        under.map(|p| &p.socket),
        || match checkout {
            Some(hash) => Ok(xdg(env.tmpdir.as_ref())
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(format!("ensemblr-local-{hash}/daemon.sock"))),
            None => default_socket(env, platform, channel, &data_dir),
        },
    )?;
    Ok(Places {
        root,
        config_dir,
        data_dir,
        socket,
    })
}

/// The base directory for developer state on `platform`, from `env`.
fn developer_state(env: &Env, platform: Platform) -> Result<PathBuf, PlacesError> {
    match platform {
        Platform::Linux => {
            Ok(xdg_or(env, env.xdg_state_home.as_ref(), ".local/state")?.join("ensemblr-local"))
        }
        Platform::Macos => Ok(home(env)?.join("Library/Caches/dev.ensemblr.app.local")),
    }
}

/// The installed config directory for `channel` on `platform`, from `env`.
fn default_config_dir(
    env: &Env,
    platform: Platform,
    channel: Channel,
) -> Result<PathBuf, PlacesError> {
    let spec = channel.spec();
    match platform {
        Platform::Linux => {
            Ok(xdg_or(env, env.xdg_config_home.as_ref(), ".config")?.join(spec.xdg_dir))
        }
        Platform::Macos => application_support(env, channel),
    }
}

fn default_data_dir(
    env: &Env,
    platform: Platform,
    channel: Channel,
) -> Result<PathBuf, PlacesError> {
    let spec = channel.spec();
    match platform {
        Platform::Linux => {
            Ok(xdg_or(env, env.xdg_data_home.as_ref(), ".local/share")?.join(spec.xdg_dir))
        }
        Platform::Macos => application_support(env, channel),
    }
}

fn default_socket(
    env: &Env,
    platform: Platform,
    channel: Channel,
    data_dir: &Path,
) -> Result<PathBuf, PlacesError> {
    match platform {
        Platform::Linux => xdg(env.xdg_runtime_dir.as_ref())
            .map(|dir| dir.join(channel.spec().xdg_dir).join("daemon.sock"))
            .ok_or(PlacesError::Unset {
                variable: "XDG_RUNTIME_DIR",
            }),
        Platform::Macos => Ok(data_dir.join("daemon.sock")),
    }
}

/// One place: its own variable, else where [`DIRS`] puts it, else
/// `default`.
fn place(
    value: Option<&OsString>,
    variable: &'static str,
    under: Option<&PathBuf>,
    default: impl FnOnce() -> Result<PathBuf, PlacesError>,
) -> Result<PathBuf, PlacesError> {
    match own(value, variable)? {
        Some(path) => Ok(path),
        None => under.cloned().map_or_else(default, Ok),
    }
}

/// An XDG directory, else `relative` under `HOME`.
fn xdg_or(env: &Env, value: Option<&OsString>, relative: &str) -> Result<PathBuf, PlacesError> {
    xdg(value).map_or_else(|| Ok(home(env)?.join(relative)), Ok)
}

/// `~/Library/Application Support/Ensemblr`.
fn application_support(env: &Env, channel: Channel) -> Result<PathBuf, PlacesError> {
    Ok(home(env)?
        .join("Library/Application Support")
        .join(channel.spec().mac_support_dir))
}

/// One of the `ENSEMBLR_*` variables: unset or empty is `None`, a
/// relative path an error.
fn own(value: Option<&OsString>, variable: &'static str) -> Result<Option<PathBuf>, PlacesError> {
    match value.filter(|value| !value.is_empty()).map(PathBuf::from) {
        Some(path) if path.is_relative() => Err(PlacesError::Relative { variable }),
        path => Ok(path),
    }
}

/// `HOME`, which every default but the socket's needs.
fn home(env: &Env) -> Result<PathBuf, PlacesError> {
    own(env.home.as_ref(), "HOME")?.ok_or(PlacesError::Unset { variable: "HOME" })
}

/// An `XDG_*` variable, when it holds an absolute path.
fn xdg(value: Option<&OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

/// Which installed apps' places a process must stay off (ADR 0218).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Isolation {
    /// Protects Concierge's places.
    Installed,
    /// Also protects the installed Ensemblr places. Used by developer builds,
    /// tests and the bench.
    Scratch {
        /// The installed Linux config directory's base.
        config_home: Option<PathBuf>,
        /// The installed Linux data directory's base.
        data_home: Option<PathBuf>,
        /// The installed Linux socket's runtime directory.
        runtime_dir: Option<PathBuf>,
    },
}

impl Isolation {
    /// Scratch isolation for the installed places described by `env`.
    #[must_use]
    pub fn scratch(env: &Env) -> Self {
        let runtime_dir = xdg(env.xdg_runtime_dir.as_ref());
        #[cfg(target_os = "linux")]
        let runtime_dir = runtime_dir.or_else(|| runtime_dir_for_user().map(|(_, dir)| dir));

        Self::Scratch {
            config_home: xdg(env.xdg_config_home.as_ref()),
            data_home: xdg(env.xdg_data_home.as_ref()),
            runtime_dir,
        }
    }
}

/// The first of `places` that is, or is under, a place `isolation` keeps
/// this process off. Always Concierge's: `~/.config/concierge`,
/// `~/.local/share/concierge` and `~/Library/Application Support/Concierge`.
/// Under [`Isolation::Scratch`] also the installed app's defaults:
/// `~/Ensemblr`, `~/.config/ensemblr`, `~/.local/share/ensemblr`,
/// `~/Library/Application Support/Ensemblr` and `$XDG_RUNTIME_DIR/ensemblr`.
/// Compared by component, so `~/Ensemblr-old` is not flagged, ignoring ASCII
/// case, as macOS's file system does, and after resolving `..`. The daemon
/// refuses to start on `Some`.
#[must_use]
pub fn forbidden(places: &Places, home: &Path, isolation: &Isolation) -> Option<PathBuf> {
    forbidden_resolved(places, home, isolation, lexical)
}

/// The first forbidden place after `resolve` maps both candidates and
/// protected namespaces to the locations they reach. The daemon supplies
/// a filesystem-aware resolver so symlink aliases cannot cross namespaces;
/// pure callers use [`forbidden`]'s lexical resolver.
#[must_use]
pub fn forbidden_resolved(
    places: &Places,
    home: &Path,
    isolation: &Isolation,
    mut resolve: impl FnMut(&Path) -> PathBuf,
) -> Option<PathBuf> {
    forbidden_paths(
        [
            &places.root,
            &places.config_dir,
            &places.data_dir,
            &places.socket,
        ]
        .into_iter()
        .map(PathBuf::as_path),
        home,
        isolation,
        &mut resolve,
    )
}

/// The first candidate under a protected namespace, with `resolve` applied
/// to candidates and protected paths. Returns the candidate's written path.
#[must_use]
pub fn forbidden_paths<'a>(
    candidates: impl IntoIterator<Item = &'a Path>,
    home: &Path,
    isolation: &Isolation,
    mut resolve: impl FnMut(&Path) -> PathBuf,
) -> Option<PathBuf> {
    let forbidden: Vec<_> = protected(home, isolation)
        .iter()
        .map(|dir| resolve(dir))
        .collect();
    candidates
        .into_iter()
        .find(|path| {
            let path = resolve(path);
            forbidden.iter().any(|dir| is_within(&path, dir))
        })
        .map(Path::to_owned)
}

/// The namespaces `isolation` protects, by their written names under `home`.
fn protected(home: &Path, isolation: &Isolation) -> Vec<PathBuf> {
    let mut protected = vec![
        home.join(".config/concierge"),
        home.join(".local/share/concierge"),
        home.join("Library/Application Support/Concierge"),
    ];
    if let Isolation::Scratch {
        config_home,
        data_home,
        runtime_dir,
    } = isolation
    {
        let spec = Channel::Release.spec();
        protected.extend([
            home.join(spec.root_dir),
            home.join(".config").join(spec.xdg_dir),
            home.join(".local/share").join(spec.xdg_dir),
            home.join("Library/Application Support")
                .join(spec.mac_support_dir),
        ]);
        protected.extend(
            [config_home, data_home, runtime_dir]
                .into_iter()
                .flatten()
                .map(|dir| dir.join(spec.xdg_dir)),
        );
    }
    protected
}

/// `path` with `.` and `..` resolved by name, without asking the file
/// system.
#[must_use]
pub fn lexical(path: &Path) -> PathBuf {
    path.components()
        .fold(PathBuf::new(), |mut resolved, component| {
            match component {
                Component::ParentDir => {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
            resolved
        })
}

/// Whether `path` is `dir` or under it, component by component, ignoring
/// ASCII case.
fn is_within(path: &Path, dir: &Path) -> bool {
    let mut components = path.components();
    dir.components().all(|expected| {
        components
            .next()
            .is_some_and(|component| component.as_os_str().eq_ignore_ascii_case(expected))
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use super::{
        Env, Isolation, Places, PlacesError, Platform, VARIABLES, forbidden, forbidden_resolved,
        resolve, variables,
    };
    use crate::product::Channel;

    fn env(vars: &[(&str, &str)]) -> Env {
        env_for(Channel::Release, vars)
    }

    fn env_for(channel: Channel, vars: &[(&str, &str)]) -> Env {
        Env::from_vars(channel, |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    const LINUX: &[(&str, &str)] = &[("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];

    /// Scratch protection with a fixed Linux runtime directory for these fixtures.
    fn scratch(runtime_dir: Option<&str>) -> Isolation {
        Isolation::scratch(&Env {
            xdg_runtime_dir: runtime_dir.map(OsString::from),
            ..Env::default()
        })
    }

    /// Scratch places protect the installed Linux socket even without XDG_RUNTIME_DIR.
    #[cfg(target_os = "linux")]
    #[test]
    fn scratch_protects_the_linux_runtime_fallback() {
        use std::os::unix::fs::MetadataExt as _;

        let env = env(&[("HOME", "/h")]);
        let uid = std::fs::metadata("/proc/self").unwrap().uid();
        let socket = PathBuf::from(format!("/run/user/{uid}/ensemblr/daemon.sock"));
        let places = Places {
            socket: socket.clone(),
            ..Places::under(Path::new("/scratch"))
        };
        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::scratch(&env)),
            Some(socket)
        );
    }

    /// An installed app's custom XDG config, data and runtime dirs stay protected.
    #[test]
    fn scratch_protects_custom_xdg_places() {
        let env = env(&[
            ("HOME", "/h"),
            ("XDG_CONFIG_HOME", "/config"),
            ("XDG_DATA_HOME", "/data"),
            ("XDG_RUNTIME_DIR", "/runtime"),
        ]);
        let installed = resolve(&env, Platform::Linux, Channel::Release).unwrap();
        for path in [installed.config_dir, installed.data_dir, installed.socket] {
            let places = Places {
                socket: path.clone(),
                ..Places::under(Path::new("/scratch"))
            };
            assert_eq!(
                forbidden(&places, Path::new("/h"), &Isolation::scratch(&env)),
                Some(path)
            );
        }
    }

    #[test]
    fn linux_defaults_follow_xdg() {
        let places = resolve(&env(LINUX), Platform::Linux, Channel::Release).unwrap();

        assert_eq!(
            places,
            Places {
                root: "/h/Ensemblr".into(),
                config_dir: "/h/.config/ensemblr".into(),
                data_dir: "/h/.local/share/ensemblr".into(),
                socket: "/run/user/1000/ensemblr/daemon.sock".into(),
            }
        );
    }

    #[test]
    fn linux_path_overrides_are_absolute_and_independent() {
        let cases = [
            (
                vec![
                    ("HOME", "/h"),
                    ("XDG_RUNTIME_DIR", "/run/user/1000"),
                    ("XDG_CONFIG_HOME", "/xdg/config"),
                    ("XDG_DATA_HOME", "/xdg/data"),
                ],
                Places {
                    root: "/h/Ensemblr".into(),
                    config_dir: "/xdg/config/ensemblr".into(),
                    data_dir: "/xdg/data/ensemblr".into(),
                    socket: "/run/user/1000/ensemblr/daemon.sock".into(),
                },
            ),
            (
                vec![
                    ("HOME", "/h"),
                    ("XDG_RUNTIME_DIR", "/run/user/1000"),
                    ("XDG_CONFIG_HOME", "config"),
                ],
                Places {
                    root: "/h/Ensemblr".into(),
                    config_dir: "/h/.config/ensemblr".into(),
                    data_dir: "/h/.local/share/ensemblr".into(),
                    socket: "/run/user/1000/ensemblr/daemon.sock".into(),
                },
            ),
            (
                vec![("HOME", "/h"), ("ENSEMBLR_DIRS", "/tmp/e")],
                Places::under(Path::new("/tmp/e")),
            ),
            (
                vec![
                    ("ENSEMBLR_DIRS", "/tmp/e"),
                    ("ENSEMBLR_ROOT", "/r"),
                    ("ENSEMBLR_CONFIG_DIR", "/c"),
                    ("ENSEMBLR_DATA_DIR", "/d"),
                    ("ENSEMBLR_SOCKET", "/s.sock"),
                ],
                Places {
                    root: "/r".into(),
                    config_dir: "/c".into(),
                    data_dir: "/d".into(),
                    socket: "/s.sock".into(),
                },
            ),
            (
                vec![("ENSEMBLR_DIRS", "/tmp/e"), ("ENSEMBLR_ROOT", "/r")],
                Places {
                    root: "/r".into(),
                    config_dir: "/tmp/e/config".into(),
                    data_dir: "/tmp/e/data".into(),
                    socket: "/tmp/e/run/daemon.sock".into(),
                },
            ),
        ];

        for (vars, expected) in cases {
            assert_eq!(
                resolve(&env(&vars), Platform::Linux, Channel::Release).unwrap(),
                expected,
                "{vars:?}"
            );
        }
    }

    #[test]
    fn a_relative_value_is_an_error() {
        for variable in VARIABLES {
            let vars = [
                ("HOME", "/h"),
                ("XDG_RUNTIME_DIR", "/run"),
                (variable, "rel"),
            ];

            assert_eq!(
                resolve(&env(&vars), Platform::Linux, Channel::Release),
                Err(PlacesError::Relative { variable }),
                "{variable}"
            );
        }
    }

    #[test]
    fn the_linux_socket_needs_a_runtime_directory() {
        // Built by hand: `Env::from_vars` falls back to `/run/user/<uid>`.
        let env = Env {
            home: Some("/h".into()),
            ..Env::default()
        };

        assert_eq!(
            resolve(&env, Platform::Linux, Channel::Release),
            Err(PlacesError::Unset {
                variable: "XDG_RUNTIME_DIR"
            })
        );
    }

    #[test]
    fn the_defaults_need_a_home() {
        assert_eq!(
            resolve(
                &env(&[("XDG_RUNTIME_DIR", "/run")]),
                Platform::Linux,
                Channel::Release,
            ),
            Err(PlacesError::Unset { variable: "HOME" })
        );
    }

    #[test]
    fn macos_keeps_config_data_and_socket_in_application_support() {
        let places = resolve(
            &env(&[("HOME", "/Users/u")]),
            Platform::Macos,
            Channel::Release,
        )
        .unwrap();
        let support = PathBuf::from("/Users/u/Library/Application Support/Ensemblr");

        assert_eq!(places.root, Path::new("/Users/u/Ensemblr"));
        assert_eq!(places.config_dir, support);
        assert_eq!(places.data_dir, support);
        assert_eq!(places.socket, support.join("daemon.sock"));
        assert_eq!(places.control_file(), support.join("control.json"));
    }

    #[test]
    fn the_fleet_tunnel_socket_sits_beside_the_daemons_socket() {
        let linux = [("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        let places = resolve(&env(&linux), Platform::Linux, Channel::Release).unwrap();
        assert_eq!(
            places.fleet_tunnel_socket(),
            Path::new("/run/user/1000/ensemblr/fleet.sock")
        );
        assert_eq!(
            Places::under(Path::new("/tmp/e")).fleet_tunnel_socket(),
            Path::new("/tmp/e/run/fleet.sock")
        );
    }

    #[test]
    fn the_control_file_sits_beside_the_socket() {
        let linux = [("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
        let places = resolve(&env(&linux), Platform::Linux, Channel::Release).unwrap();
        assert_eq!(
            places.control_file(),
            Path::new("/run/user/1000/ensemblr/control.json")
        );
        assert_eq!(
            Places::under(Path::new("/tmp/e")).control_file(),
            Path::new("/tmp/e/run/control.json")
        );
    }

    #[test]
    fn the_defaults_touch_nothing_of_concierge_and_an_installed_app_may_use_its_own() {
        for platform in [Platform::Linux, Platform::Macos] {
            let places = resolve(&env(LINUX), platform, Channel::Release).unwrap();

            assert_eq!(
                forbidden(&places, Path::new("/h"), &Isolation::Installed),
                None,
                "{platform:?}"
            );
            for place in [
                &places.root,
                &places.config_dir,
                &places.data_dir,
                &places.socket,
            ] {
                assert!(!place.starts_with("/h/.config/concierge"), "{place:?}");
            }
        }
    }

    #[test]
    fn a_scratch_run_may_not_use_the_installed_apps_defaults() {
        for platform in [Platform::Linux, Platform::Macos] {
            let places = resolve(&env(LINUX), platform, Channel::Release).unwrap();
            let isolation = scratch(Some("/run/user/1000"));

            let refused = forbidden(&places, Path::new("/h"), &isolation);

            assert!(refused.is_some(), "{platform:?}");
        }
    }

    #[test]
    fn a_scratch_run_may_not_use_the_installed_daemons_socket() {
        let places = Places {
            socket: "/run/user/1000/ensemblr/daemon.sock".into(),
            ..Places::under(Path::new("/tmp/e"))
        };

        assert_eq!(
            forbidden(&places, Path::new("/h"), &scratch(Some("/run/user/1000"))),
            Some(PathBuf::from("/run/user/1000/ensemblr/daemon.sock"))
        );
        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::Installed),
            None
        );
    }

    #[test]
    fn a_scratch_run_under_a_temporary_directory_is_free() {
        let places = Places::under(Path::new("/tmp/e"));

        assert_eq!(
            forbidden(&places, Path::new("/h"), &scratch(Some("/run/user/1000"))),
            None
        );
        assert_eq!(forbidden(&places, Path::new("/h"), &scratch(None)), None);
    }

    #[test]
    fn concierges_places_are_forbidden_to_every_run() {
        let home = Path::new("/h");
        for dir in [
            "/h/.config/concierge",
            "/h/.local/share/concierge",
            "/h/Library/Application Support/Concierge/x",
            "/h/x/../.config/Concierge",
        ] {
            let places = Places {
                data_dir: PathBuf::from(dir),
                ..Places::under(Path::new("/tmp/e"))
            };

            for isolation in [Isolation::Installed, scratch(None)] {
                assert_eq!(
                    forbidden(&places, home, &isolation),
                    Some(PathBuf::from(dir)),
                    "{dir}"
                );
            }
        }
    }

    #[test]
    fn the_installed_apps_places_are_forbidden_only_to_a_scratch_run() {
        let home = Path::new("/h");
        for dir in [
            "/h/Ensemblr",
            "/h/Ensemblr/repos",
            "/h/.config/ensemblr",
            "/h/.local/share/ensemblr/x",
            "/h/Library/Application Support/Ensemblr",
            "/h/x/../Ensemblr",
        ] {
            let places = Places {
                data_dir: PathBuf::from(dir),
                ..Places::under(Path::new("/tmp/e"))
            };

            assert_eq!(
                forbidden(&places, home, &scratch(None)),
                Some(PathBuf::from(dir)),
                "{dir}"
            );
            assert_eq!(
                forbidden(&places, home, &Isolation::Installed),
                None,
                "{dir}"
            );
        }
    }

    #[test]
    fn a_sibling_with_a_longer_name_is_not_forbidden() {
        let places = Places {
            root: "/h/Ensemblr-old".into(),
            config_dir: "/h/.config/ensemblr-old".into(),
            data_dir: "/h/.local/share/concierge-old".into(),
            socket: "/h/Library/Application Support/Ensemblr Old/daemon.sock".into(),
        };

        for isolation in [Isolation::Installed, scratch(Some("/run/user/1000"))] {
            assert_eq!(forbidden(&places, Path::new("/h"), &isolation), None);
        }
    }

    #[test]
    fn a_resolved_protected_namespace_cannot_be_reached_by_its_physical_name() {
        let physical = Path::new("/physical/concierge");
        let places = Places {
            root: physical.join("new"),
            ..Places::under(Path::new("/tmp/e"))
        };
        let resolve = |path: &Path| {
            if path == Path::new("/h/.config/concierge") {
                physical.to_owned()
            } else {
                path.to_owned()
            }
        };

        assert_eq!(
            forbidden_resolved(&places, Path::new("/h"), &Isolation::Installed, resolve),
            Some(physical.join("new"))
        );
    }

    #[test]
    fn a_resolved_installed_namespace_cannot_be_reached_by_its_physical_name_in_a_scratch_run() {
        let physical = Path::new("/physical/ensemblr");
        let places = Places {
            root: physical.join("new"),
            ..Places::under(Path::new("/tmp/e"))
        };
        let resolve = |path: &Path| {
            if path == Path::new("/h/Ensemblr") {
                physical.to_owned()
            } else {
                path.to_owned()
            }
        };

        assert_eq!(
            forbidden_resolved(&places, Path::new("/h"), &scratch(None), resolve),
            Some(physical.join("new"))
        );
    }

    #[test]
    fn the_product_reads_only_its_own_variables() {
        let vars = [
            ("HOME", "/h"),
            ("XDG_RUNTIME_DIR", "/run"),
            ("ENSEMBLR_ROOT", "/owned"),
            ("ENSEMBLR_NEXT_ROOT", "/old-dev-only"),
        ];
        let places = resolve(
            &env_for(Channel::Release, &vars),
            Platform::Linux,
            Channel::Release,
        )
        .unwrap();
        assert_eq!(places.root, Path::new("/owned"));

        let defaults = resolve(&env(LINUX), Platform::Linux, Channel::Release).unwrap();
        assert_eq!(defaults.root, Path::new("/h/Ensemblr"));
        assert_eq!(defaults.config_dir, Path::new("/h/.config/ensemblr"));
        assert_eq!(
            defaults.socket,
            Path::new("/run/user/1000/ensemblr/daemon.sock")
        );
    }

    #[test]
    fn the_places_variables_are_the_products_overrides() {
        assert_eq!(
            variables(Channel::Release),
            [
                "ENSEMBLR_DIRS",
                "ENSEMBLR_ROOT",
                "ENSEMBLR_CONFIG_DIR",
                "ENSEMBLR_DATA_DIR",
                "ENSEMBLR_SOCKET"
            ]
        );
        assert_eq!(VARIABLES, variables(Channel::Release));
    }
}
