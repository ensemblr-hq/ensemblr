//! A worktree's `.ensemblr/settings.toml` read through
//! `ensemblr_core::settings`, the layers assembled for it, and the writers
//! of `[scripts]`, `[infisical]` and issue pickup, which touch only a live
//! Workspace's worktree, never the Project's own checkout (phase 4, Builder
//! C).

use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Automation;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::fs::{AtFlags, Mode, OFlags};

use ensemblr_core::config::UserConfig;
use ensemblr_core::layers::{Layers, PersonalSettings};
use ensemblr_core::settings::{self, EditRefused, Infisical, Parsed, RepoSettings, Scripts};
use ensemblr_core::{DiagnosticCode, Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::settings::RepoFile;
use ensemblr_protocol::{Failure, Response, WorkState};

use crate::files;
use crate::shared::Shared;
use crate::workspaces;

/// The settings file of the worktree at `worktree`: defaults when it has
/// none, or when it can't be read, isn't a regular file or is too big.
pub(crate) fn read(worktree: &Path) -> Parsed {
    read_with_state(worktree).0
}

/// [`read`] of the worktree at `worktree`, and where its settings file stands.
pub(crate) fn read_with_state(worktree: &Path) -> (Parsed, RepoFile) {
    let Some(text) = files::read_small_text(&worktree.join(settings::FILE), files::SMALL_FILE_MAX)
    else {
        return (Parsed::default(), RepoFile::Missing);
    };
    let parsed = settings::parse(&text);
    let unparseable = parsed
        .diagnostics
        .iter()
        .find_map(|diagnostic| match diagnostic.code {
            DiagnosticCode::Unparseable { line, column } => {
                Some(RepoFile::Unparseable { line, column })
            }
            _ => None,
        });
    (parsed, unparseable.unwrap_or(RepoFile::Parsed))
}

/// What the layers of one Project's worktree are built from, owned, so the
/// locks they come from are free again.
#[derive(Debug, Clone)]
pub(crate) struct LayerData {
    /// The worktree's committed settings.
    pub(crate) committed: RepoSettings,
    /// The user's overrides for the Project.
    pub(crate) personal: PersonalSettings,
    /// `config.json`.
    pub(crate) config: UserConfig,
    /// The Project's checkout.
    pub(crate) project_path: PathBuf,
}

impl LayerData {
    /// The layers.
    pub(crate) fn layers(&self) -> Layers<'_> {
        Layers {
            committed: &self.committed,
            personal: &self.personal,
            config: &self.config,
            project_path: &self.project_path,
        }
    }
}

/// The layers of `project` with `committed` as its worktree's settings.
pub(crate) fn layer_data(
    shared: &Shared,
    project: ProjectId,
    committed: RepoSettings,
) -> Result<LayerData, Failure> {
    let (personal, project_path) = {
        let records = shared.state.records();
        let entry = records
            .projects
            .get(&project)
            .ok_or(Failure::UnknownProject { project })?;
        (entry.personal.clone(), entry.place.path.clone())
    };
    Ok(LayerData {
        committed,
        personal,
        config: shared.state.user_config(),
        project_path,
    })
}

/// The layers of `workspace`'s worktree.
pub(crate) fn workspace_layers(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<LayerData, Failure> {
    let (project, committed) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        (entry.workspace.project, entry.settings.settings.clone())
    };
    layer_data(shared, project, committed)
}

/// `WriteScripts`.
pub(crate) async fn write_scripts(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    scripts: &Scripts,
) -> Result<Response, Failure> {
    write(shared, workspace, |original| {
        settings::edit_scripts(original, scripts).map_err(Turned::from)
    })
    .await
}

/// `WriteInfisical`: only the app and the CLI send it, so the project it
/// links is one the user chose, and is kept as approved for the
/// Workspace's Project before the file is written (ADR 0175).
pub(crate) async fn write_infisical(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    infisical: Option<&Infisical>,
) -> Result<Response, Failure> {
    if let Some(link) = infisical {
        crate::integrations::infisical::approve(shared, workspace, link)?;
    }
    write(shared, workspace, |original| {
        settings::edit_infisical(original, infisical).map_err(Turned::from)
    })
    .await
}

/// `WriteAutomations`: writes `next` when the file still holds `was`, checked
/// under the same lock as the write.
pub(crate) async fn write_automations(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    was: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Result<Response, Failure> {
    write(shared, workspace, |original| {
        edit_automations(original, was, next)
    })
    .await
}

/// Returns `original` with its automation map changed from `was` to `next`.
///
/// # Errors
///
/// [`Turned::Unreadable`] for a file that doesn't parse,
/// [`Failure::SettingsChanged`] when it no longer holds `was`, and
/// [`Failure::InvalidRequest`] when the result wouldn't read back as `next`,
/// so nothing the parser refuses is ever saved.
fn edit_automations(
    original: Option<&str>,
    was: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Result<String, Turned> {
    let holds = |text: &str| settings::parse(text).settings.automations;
    let edited = settings::edit_automations(original, next);
    if matches!(edited, Err(EditRefused::Unparseable { .. })) {
        return Err(Turned::Unreadable);
    }
    if original.map(holds).unwrap_or_default() != *was {
        return Err(Turned::Refused(Failure::SettingsChanged));
    }
    let edited = edited?;
    if holds(&edited) != *next {
        return Err(Turned::Refused(invalid_next()));
    }
    Ok(edited)
}

/// Why a write's edit turned the file away.
enum Turned {
    /// The file doesn't parse.
    Unreadable,
    /// The request is what's wrong.
    Refused(Failure),
}

impl From<EditRefused> for Turned {
    /// What the user is told of a writer's refusal.
    fn from(refused: EditRefused) -> Self {
        match refused {
            EditRefused::Unparseable { .. } => Self::Unreadable,
            EditRefused::NameTaken { .. } | EditRefused::Unwritable { .. } => {
                Self::Refused(invalid_next())
            }
        }
    }
}

/// The refusal of a `next` that can't be saved as it is.
fn invalid_next() -> Failure {
    Failure::InvalidRequest {
        field: "next".to_owned(),
    }
}

/// Rewrites `workspace`'s settings file with `edit`, atomically, when it
/// is live and has its worktree; a file that doesn't parse is left alone.
async fn write(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    edit: impl FnOnce(Option<&str>) -> Result<String, Turned>,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let worktree = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        let root = records
            .projects
            .get(&entry.workspace.project)
            .map(|project| project.place.path.clone());
        let live = entry.workspace.lifecycle == Lifecycle::Live && entry.work == WorkState::Ready;
        // Never the Project's own checkout (ADR 0107).
        if !live || root.as_deref() == Some(entry.place.path.as_path()) {
            return Err(Failure::NoLiveWorkspace);
        }
        entry.place.path.clone()
    };
    rewrite(&worktree, edit).await?;
    workspaces::reread_settings(shared, workspace);
    workspaces::answer(shared, workspace, Vec::new())
}

/// Puts what `edit` makes of `worktree`'s settings file in its place, unless
/// someone else saved the file since it was read.
///
/// # Errors
///
/// [`Failure::SettingsChanged`] when the file was saved in between, what
/// `edit` turned it away with, and [`Failure::Internal`] when it can't be
/// read or written.
///
/// # Remarks
///
/// Only the daemon takes the Workspace's lock, so the file is compared again
/// right before it is replaced. A save that lands between that comparison
/// and the rename is still lost: no file system here replaces a file on the
/// condition that it holds something.
async fn rewrite(
    worktree: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<String, Turned>,
) -> Result<(), Failure> {
    let path = worktree.join(settings::FILE);
    let reading = path.clone();
    let read =
        tokio::task::spawn_blocking(move || files::read_small(&reading, files::SMALL_FILE_MAX))
            .await
            .map_err(|error| {
                tracing::warn!(%error, "lost the settings read");
                Failure::Internal
            })?;
    let original = match read {
        Ok(Some(bytes)) => Some(
            String::from_utf8(bytes)
                .map_err(|_| Failure::SettingsUnparseable { path: path.clone() })?,
        ),
        Ok(None) => return Err(Failure::SettingsUnparseable { path }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read the settings");
            return Err(Failure::Internal);
        }
    };
    let edited = edit(original.as_deref()).map_err(|turned| match turned {
        Turned::Unreadable => Failure::SettingsUnparseable { path: path.clone() },
        Turned::Refused(failure) => failure,
    })?;
    let was = original.as_deref().map(str::as_bytes);
    let unchanged = |dir: &OwnedFd, name: &OsStr| still_holds(dir, name, was);
    match replace_file(worktree, edited.as_bytes(), unchanged) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Failure::SettingsChanged),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't write the settings");
            Err(Failure::Internal)
        }
    }
}

/// Writes `bytes` as `worktree`'s settings file, atomically, whatever it
/// holds: [`replace_file`] with nothing to check.
pub(crate) fn write_file(worktree: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_file(worktree, bytes, |_, _| Ok(true)).map(drop)
}

/// Writes `bytes` as `worktree`'s settings file, atomically, if `unchanged`
/// still says so of the file about to be replaced; `false` leaves it as it
/// is. Its folder is made with `dir_inside`, which refuses a link at any
/// component, then opened without following one, and the file is made and
/// renamed inside that descriptor: a `.ensemblr` that points out of the
/// worktree, even one swapped in after the check, is never written through.
/// Bytes over what the reader takes are refused: written, they'd drop every
/// setting.
fn replace_file(
    worktree: &Path,
    bytes: &[u8],
    unchanged: impl FnOnce(&OwnedFd, &OsStr) -> io::Result<bool>,
) -> io::Result<bool> {
    if !u64::try_from(bytes.len()).is_ok_and(|len| len <= files::SMALL_FILE_MAX) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the settings would be over the reader's limit",
        ));
    }
    let file = Path::new(settings::FILE);
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(io::Error::other("the settings file has no folder"));
    };
    let dir = crate::context_files::dir_inside(worktree, folder, 0o777)?;
    let pinned = rustix::fs::open(
        &dir,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".{}.tmp", uuid::Uuid::now_v7().simple()));
    let written = write_in(&pinned, &temporary, name, bytes, unchanged);
    if !matches!(written, Ok(true)) {
        let _gone = rustix::fs::unlinkat(&pinned, temporary.as_os_str(), AtFlags::empty());
    }
    if !written? {
        return Ok(false);
    }
    // The rename itself reaches the disk with the folder.
    rustix::fs::fsync(&pinned)?;
    Ok(true)
}

/// Whether `name` in `dir` holds `was`, or is missing for `None`, following a
/// link as the read did.
fn still_holds(dir: &OwnedFd, name: &OsStr, was: Option<&[u8]>) -> io::Result<bool> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match rustix::fs::openat(dir, name, flags, Mode::empty()) {
        Ok(file) => File::from(file),
        Err(rustix::io::Errno::NOENT) => return Ok(was.is_none()),
        Err(error) => return Err(error.into()),
    };
    let Some(was) = was else {
        return Ok(false);
    };
    if !file.metadata()?.is_file() {
        return Ok(false);
    }
    let mut now = Vec::new();
    let most = u64::try_from(was.len()).unwrap_or(u64::MAX);
    file.take(most.saturating_add(1)).read_to_end(&mut now)?;
    Ok(now == was)
}

/// Makes `temporary` in `dir` holding `bytes`, with the mode of the regular
/// file `name` is or links to, and renames it to `name` if `unchanged` says
/// so then. A link's own mode is never copied: on Linux it is 0777.
fn write_in(
    dir: &OwnedFd,
    temporary: &OsStr,
    name: &OsStr,
    bytes: &[u8],
    unchanged: impl FnOnce(&OwnedFd, &OsStr) -> io::Result<bool>,
) -> io::Result<bool> {
    let made = rustix::fs::openat(
        dir,
        temporary,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o666),
    )?;
    let mut made = File::from(made);
    made.write_all(bytes)?;
    if let Ok(old) = rustix::fs::statat(dir, name, AtFlags::empty())
        && rustix::fs::FileType::from_raw_mode(old.st_mode) == rustix::fs::FileType::RegularFile
    {
        rustix::fs::fchmod(&made, Mode::from_raw_mode(old.st_mode))?;
    }
    made.sync_all()?;
    if !unchanged(dir, name)? {
        return Ok(false);
    }
    rustix::fs::renameat(dir, temporary, dir, name)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::settings::{FILE, Parsed};
    use ensemblr_protocol::Failure;

    use super::read;
    use crate::files::SMALL_FILE_MAX;

    fn worktree_with(text: &str) -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".ensemblr")).unwrap();
        fs::write(temp.path().join(FILE), text).unwrap();
        temp
    }

    #[test]
    fn the_settings_are_read_when_small() {
        let worktree = worktree_with("[scripts]\nsetup = \"just setup\"\n");

        let parsed = read(worktree.path());

        assert_eq!(parsed.settings.scripts.setup.as_deref(), Some("just setup"));
    }

    #[test]
    fn settings_over_the_limit_or_on_a_device_are_the_defaults() {
        let padding = "#".repeat(usize::try_from(SMALL_FILE_MAX).unwrap());
        let big = worktree_with(&format!("[scripts]\nsetup = \"just setup\"\n{padding}\n"));
        let device = tempfile::tempdir().unwrap();
        fs::create_dir_all(device.path().join(".ensemblr")).unwrap();
        std::os::unix::fs::symlink("/dev/zero", device.path().join(FILE)).unwrap();

        assert_eq!(read(big.path()), Parsed::default());
        assert_eq!(read(device.path()), Parsed::default());
    }

    #[test]
    fn writing_through_a_linked_settings_folder_is_refused() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), worktree.path().join(".ensemblr")).unwrap();

        assert!(super::write_file(worktree.path(), b"[scripts]\n").is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_rewrite_replaces_the_bytes_keeps_the_mode_and_leaves_no_temporary() {
        use std::os::unix::fs::PermissionsExt as _;

        let worktree = worktree_with("[scripts]\n");
        let path = worktree.path().join(FILE);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        super::write_file(worktree.path(), b"[scripts]\nsetup = \"a\"\n").unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[scripts]\nsetup = \"a\"\n"
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_rewrite_of_a_linked_settings_file_takes_its_targets_mode() {
        use std::os::unix::fs::PermissionsExt as _;

        let worktree = tempfile::tempdir().unwrap();
        fs::create_dir_all(worktree.path().join(".ensemblr")).unwrap();
        let target = worktree.path().join("template.toml");
        fs::write(&target, "[scripts]\n").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        let path = worktree.path().join(FILE);
        std::os::unix::fs::symlink(&target, &path).unwrap();

        super::write_file(worktree.path(), b"[scripts]\nsetup = \"a\"\n").unwrap();

        assert_eq!(
            fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn settings_over_the_readers_limit_are_never_written() {
        let worktree = worktree_with("[scripts]\n");
        let big = vec![b'#'; usize::try_from(SMALL_FILE_MAX).unwrap() + 1];

        assert!(super::write_file(worktree.path(), &big).is_err());
        assert_eq!(
            fs::read_to_string(worktree.path().join(FILE)).unwrap(),
            "[scripts]\n"
        );
    }

    #[tokio::test]
    async fn a_save_that_lands_during_a_rewrite_is_kept() {
        let saves = [
            (Some("[scripts]\n"), Some("[scripts]\nsetup = \"mine\"\n")),
            (Some("[scripts]\n"), Some("[scripts]\n[git]\n")),
            (Some("[scripts]\n"), None),
            (None, Some("[git]\n")),
        ];
        for (before, saved) in saves {
            let worktree = tempfile::tempdir().unwrap();
            let path = worktree.path().join(FILE);
            let folder = path.parent().unwrap().to_path_buf();
            fs::create_dir_all(&folder).unwrap();
            if let Some(text) = before {
                fs::write(&path, text).unwrap();
            }

            let turned = super::rewrite(worktree.path(), |_| {
                match saved {
                    Some(text) => fs::write(&path, text).unwrap(),
                    None => fs::remove_file(&path).unwrap(),
                }
                Ok("[scripts]\nsetup = \"ours\"\n".to_owned())
            })
            .await;

            assert_eq!(turned, Err(Failure::SettingsChanged), "{saved:?}");
            assert_eq!(fs::read_to_string(&path).ok().as_deref(), saved);
            let held = fs::read_dir(&folder).unwrap().count();
            assert_eq!(held, usize::from(saved.is_some()), "no temporary stays");
        }
    }
}
