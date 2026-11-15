//! A second Environment for the app to be connected to during the measured
//! run (phase 19, B9): a second release daemon in a root of its own, with a
//! few Workspaces, that the app reaches the way it reaches a saved
//! Environment, through `ssh`. The `ssh` on the app's `PATH` is a shim that
//! runs the remote command here, and the command is the real
//! `ensemblr daemon pipe` on the second root: the app's bytes cross the
//! pipe, never the socket directly. The first Environment's load stays as
//! ADR 0108 defines it; the second only has to be there, connected.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use serde_json::json;

use crate::load;
use crate::setup::{self, Daemon, Root, setup_failed};
use crate::{BenchError, Options};

/// How many Workspaces the second Environment holds.
const WORKSPACES: u32 = 3;

/// The folder in the first root that holds the `ssh` shim.
const SHIM_DIR: &str = "ssh-shim";

/// What the `ssh` shim runs: the last argument, which is the remote
/// command, under `sh`.
const SHIM: &str = "#!/bin/sh\nfor last; do :; done\nexec /bin/sh -c \"$last\"\n";

/// The second Environment's daemon and root.
#[derive(Debug)]
pub(crate) struct Second {
    /// Its root; dropped with it.
    _root: Root,
    /// Its daemon.
    daemon: Daemon,
}

impl Second {
    /// Starts the second daemon next to `first` (in the same parent, so its
    /// socket path is as short as the first's), makes its Workspaces, and
    /// tells the app about it: `environments.json` and the `ssh` shim in
    /// `first`. `None` unless the bench measures the app.
    pub(crate) async fn start(options: &Options, first: &Path) -> Result<Option<Self>, BenchError> {
        if options.app.is_none() || options.no_second {
            return Ok(None);
        }
        let cli = options.daemon.with_file_name("ensemblr");
        if !cli.is_file() {
            return Err(BenchError::Setup(format!(
                "{} is missing: the second Environment is reached through `ensemblr daemon pipe` \
                 (build ensemblr-cli beside the daemon)",
                cli.display()
            )));
        }
        let root = Root::create(first.parent())?;
        let repos = setup::repos(&root, 1, None, false).await?;
        let daemon = Daemon::spawn(options, root.path(), &[]).await?;
        load::workspaces(&daemon.client, &repos, WORKSPACES).await?;
        let status = daemon
            .client
            .status()
            .await
            .map_err(|error| setup_failed("the second Environment's status", &error))?;
        install(
            first,
            root.path(),
            &cli,
            &json!(status.environment),
            &status.machine,
        )?;
        Ok(Some(Self {
            _root: root,
            daemon,
        }))
    }

    /// Stops the second daemon.
    pub(crate) async fn stop(self) -> Result<(), BenchError> {
        self.daemon.stop().await
    }
}

/// Writes the shim and the app's list of Environments in `first`.
fn install(
    first: &Path,
    second: &Path,
    cli: &Path,
    id: &serde_json::Value,
    machine: &str,
) -> Result<(), BenchError> {
    let shim = first.join(SHIM_DIR);
    fs::create_dir_all(&shim).map_err(|error| setup_failed("the ssh shim", &error))?;
    let program = shim.join("ssh");
    fs::write(&program, SHIM)
        .and_then(|()| fs::set_permissions(&program, fs::Permissions::from_mode(0o755)))
        .map_err(|error| setup_failed("the ssh shim", &error))?;
    let dirs = Product::built().channel.spec().environment.dirs;
    let command = format!(
        "{dirs}={} exec {} daemon pipe",
        quoted(second)?,
        quoted(cli)?
    );
    let list = json!([{
        "id": id,
        "name": machine,
        "ssh": { "host": "bench-second", "user": null, "port": null, "identity": null },
        "command": command,
    }]);
    let file = Places::under(first)
        .app_layout()
        .with_file_name("environments.json");
    let text = serde_json::to_string(&list)
        .map_err(|error| setup_failed("the Environments list", &error))?;
    fs::create_dir_all(file.parent().unwrap_or(first))
        .and_then(|()| fs::write(&file, text))
        .map_err(|error| setup_failed("the Environments list", &error))
}

/// `path` in single quotes, for the shell that runs the remote command.
fn quoted(path: &Path) -> Result<String, BenchError> {
    let text = path.to_string_lossy();
    if text.contains('\'') {
        return Err(BenchError::Setup(format!(
            "{text}: a path with a quote can't go in the remote command"
        )));
    }
    Ok(format!("'{text}'"))
}

/// The app's `PATH` with the `ssh` shim first, when `root` has one.
pub(crate) fn shim_path(root: &Path) -> Option<OsString> {
    let shim: PathBuf = root.join(SHIM_DIR);
    if !shim.is_dir() {
        return None;
    }
    let mut path = shim.into_os_string();
    if let Some(inherited) = std::env::var_os("PATH") {
        path.push(":");
        path.push(inherited);
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_gets_a_shim_and_one_saved_environment_reached_by_the_pipe() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let (first, second) = (dir.path().join("a"), dir.path().join("b"));
        fs::create_dir_all(&first).expect("a folder");
        let id = json!("0192f2a0-7c1e-7d3a-9b4e-000000000009");
        install(&first, &second, Path::new("/x/ensemblr"), &id, "box").expect("installs");

        let list = fs::read_to_string(
            Places::under(&first)
                .app_layout()
                .with_file_name("environments.json"),
        )
        .expect("the list");
        let list: serde_json::Value = serde_json::from_str(&list).expect("json");
        assert_eq!(list[0]["id"], id);
        let command = list[0]["command"].as_str().expect("a command");
        assert!(
            command.ends_with(" exec '/x/ensemblr' daemon pipe"),
            "{command}"
        );
        assert!(command.contains(second.to_str().expect("utf-8")));
        assert!(shim_path(&first).is_some());
        assert!(shim_path(&second).is_none());
        let mode = fs::metadata(first.join(SHIM_DIR).join("ssh"))
            .expect("the shim")
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111);
    }

    #[test]
    fn a_quote_in_a_path_is_refused() {
        assert!(quoted(Path::new("/a'b")).is_err());
    }
}
