//! The files a launch points at, under the daemon's data directory's
//! `control/`: the `ensemblr` and Factory plugins and the Pi extension, each in
//! a directory named by its content's hash (written once, through a
//! temporary directory and a rename, so a running process never sees one
//! half written); a Pi Session's tools file, written `0600`. Nothing goes into the user's own setup.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_control::audience::Audience;
use ensemblr_control::{plugin, server as control};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_host::files::write_private;
use ensemblr_policy::Spelling;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::shared::Shared;

/// The Pi extension's file name in its directory.
const EXTENSION: &str = "ensemblr-control.ts";

/// `<data>/control`.
fn root(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("control")
}

/// Stages both plugins below the control root in `shared`, independently for `harness`.
/// Returns every plugin that could be written, without making one failure hide the other.
pub(super) fn plugins(shared: &Shared, harness: HarnessId) -> Vec<PathBuf> {
    plugins_at(&root(shared), harness)
}

/// Stages the bundled plugins under `directory` for `harness`, deriving Pi's variant from the table.
/// Returns successful directories in plugin order.
fn plugins_at(directory: &Path, harness: HarnessId) -> Vec<PathBuf> {
    let pi_files;
    let pi_refs;
    let factory = if harness == HarnessId::Pi {
        pi_files = ensemblr_pi::factory::files(ensemblr_control::factory::FILES);
        pi_refs = pi_files
            .iter()
            .map(|(path, text)| (*path, text.as_str()))
            .collect::<Vec<_>>();
        pi_refs.as_slice()
    } else {
        ensemblr_control::factory::FILES
    };
    [
        logged(stage(&directory.join("plugin"), plugin::FILES), "plugin"),
        logged(stage(&directory.join("factory"), factory), "factory"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The staged Pi extension, for `SpawnSettings::extensions`.
pub(super) fn pi_extension(shared: &Shared) -> Option<PathBuf> {
    let directory = stage(
        &root(shared).join("pi"),
        &[(EXTENSION, control::PI_EXTENSION)],
    );
    logged(directory, "Pi extension").map(|directory| directory.join(EXTENSION))
}

/// Writes `session`'s tools file: the tools `audience` is listed, as Pi spells
/// them, the same cut `tools/list` serves, under the daemon state in `shared`.
/// Returns its path, or `None` when it couldn't be written.
pub(super) fn tools_file(
    shared: &Shared,
    session: SessionId,
    audience: Audience,
) -> Option<PathBuf> {
    let tools = Value::Array(control::tool_list(&audience, Spelling::Bare));
    let path = tools_path(shared, session);
    logged(
        write_private(&path, tools.to_string().as_bytes()),
        "tools file",
    )
    .map(|_file| path)
}

/// Checks that `session` in `shared` still has its Pi tools and staged extension.
pub(super) fn pi_ready(shared: &Shared, session: SessionId) -> bool {
    let tools = fs::read_to_string(tools_path(shared, session))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let has_plan = tools
        .as_ref()
        .and_then(Value::as_array)
        .is_some_and(|tools| {
            tools.iter().any(|tool| {
                tool.get("name").and_then(Value::as_str) == Some("ensemblr_exit_plan_mode")
            })
        });
    has_plan
        && root(shared)
            .join("pi")
            .join(staged_name(&[(EXTENSION, control::PI_EXTENSION)]))
            .join(EXTENSION)
            .is_file()
}

/// Removes `session`'s tools file, if it has one.
pub(super) fn forget_tools(shared: &Shared, session: SessionId) {
    let path = tools_path(shared, session);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, %session, "couldn't remove a control tools file"),
    }
}

fn tools_path(shared: &Shared, session: SessionId) -> PathBuf {
    root(shared)
        .join("sessions")
        .join(format!("{session}.tools.json"))
}

/// `result`'s value, or `None` with a warning about `what`.
fn logged<T>(result: io::Result<T>, what: &str) -> Option<T> {
    result
        .map_err(|error| tracing::warn!(%error, "couldn't stage the control layer's {what}"))
        .ok()
}

/// `files` in a directory of `parent` named by their hash, written if it
/// isn't there yet. Concurrent writers use separate temporary directories; the first rename wins.
///
/// # Errors
///
/// Returns the filesystem error if writing the files or renaming their directory fails.
fn stage(parent: &Path, files: &[(&str, &str)]) -> io::Result<PathBuf> {
    let name = staged_name(files);
    let target = parent.join(&name);
    if target.is_dir() {
        return Ok(target);
    }
    let temporary = parent.join(format!(".{name}.{}", uuid::Uuid::now_v7().simple()));
    for (file, text) in files {
        let path = temporary.join(file);
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(path, text)?;
    }
    match fs::rename(&temporary, &target) {
        Ok(()) => Ok(target),
        Err(_) if target.is_dir() => {
            fs::remove_dir_all(&temporary)?;
            Ok(target)
        }
        Err(error) => Err(error),
    }
}

/// Returns the content-addressed directory name for staged `files`.
fn staged_name(files: &[(&str, &str)]) -> String {
    let mut hasher = Sha256::new();
    for (name, text) in files {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(text.as_bytes());
        hasher.update([0]);
    }
    hasher
        .finalize()
        .iter()
        .take(8)
        .fold(String::new(), |mut name, byte| {
            let _ = write!(name, "{byte:02x}");
            name
        })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::HarnessId;

    use super::{plugins_at, stage};

    #[test]
    fn staged_files_land_once_in_a_directory_named_by_their_hash() {
        let top = tempfile::tempdir().unwrap();
        let files = [("a.md", "one"), ("skills/x/SKILL.md", "two")];

        let first = stage(top.path(), &files).unwrap();
        let again = stage(top.path(), &files).unwrap();
        let other = stage(top.path(), &[("a.md", "changed")]).unwrap();

        assert_eq!(first, again);
        assert_ne!(first, other);
        assert_eq!(
            fs::read_to_string(first.join("skills/x/SKILL.md")).unwrap(),
            "two"
        );
        assert_eq!(fs::read_dir(top.path()).unwrap().count(), 2);
    }

    #[test]
    fn starts_that_stage_the_same_files_at_once_all_get_them_whole() {
        let top = tempfile::tempdir().unwrap();
        let text = "x".repeat(1 << 16);
        let files = [("a.md", text.as_str()), ("skills/x/SKILL.md", "two")];

        let staged: Vec<_> = std::thread::scope(|scope| {
            let starts: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| stage(top.path(), &files)))
                .collect();
            starts
                .into_iter()
                .map(|start| start.join().unwrap())
                .collect()
        });

        let first = staged[0].as_ref().unwrap();
        assert!(staged.iter().all(|one| one.as_ref().ok() == Some(first)));
        assert_eq!(fs::read_to_string(first.join("a.md")).unwrap(), text);
        assert_eq!(
            fs::read_to_string(first.join("skills/x/SKILL.md")).unwrap(),
            "two"
        );
        assert_eq!(fs::read_dir(top.path()).unwrap().count(), 1);
    }

    /// Proves either staging failure leaves the other plugin available.
    #[test]
    fn plugins_stage_independently() {
        for failed in ["plugin", "factory"] {
            let root = tempfile::tempdir().unwrap();
            fs::write(root.path().join(failed), "blocked").unwrap();
            let staged = plugins_at(root.path(), HarnessId::ClaudeCode);
            assert_eq!(staged.len(), 1);
            assert!(staged[0].join(".claude-plugin/plugin.json").is_file());
            assert!(!staged[0].starts_with(root.path().join(failed)));
        }
    }

    /// Proves Pi's derived content gets a separate hash while the other plugin stays identical.
    #[test]
    fn pi_factory_staging_preserves_sibling_paths() {
        let root = tempfile::tempdir().unwrap();
        let native = plugins_at(root.path(), HarnessId::ClaudeCode);
        let pi = plugins_at(root.path(), HarnessId::Pi);
        assert_eq!(native[0], pi[0]);
        assert_ne!(native[1], pi[1]);
        let original = fs::read_to_string(native[1].join("skills/build/SKILL.md")).unwrap();
        let derived = fs::read_to_string(pi[1].join("skills/build/SKILL.md")).unwrap();
        assert_ne!(original, derived);
        assert!(pi[1].join("packs/generic/PACK.md").is_file());
    }
}
