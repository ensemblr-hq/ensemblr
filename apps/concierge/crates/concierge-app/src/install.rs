//! The AppImage installs itself (phase 11, ADR 0024): the daemon's systemd
//! user unit, the login autostart entry, a desktop entry for the
//! applications menu and the icon.
//!
//! The AppImage runtime sets `APPIMAGE` to the file it was started from.
//! Every start of the UI from an AppImage checks the installed files and
//! rewrites them when they are missing or start another AppImage or
//! version. `--install` writes them whatever is there, and `--uninstall`
//! removes what the AppImage wrote. A file the AppImage didn't write, such
//! as home-manager's unit or `just daemon-start`'s, or a directory that is a
//! symlink, such as a dotfiles-linked `~/.config/autostart`, means Concierge
//! is installed another way: a start leaves everything alone, and only
//! `--install` replaces it. A start doesn't take the installation back from
//! a newer version whose AppImage is still on disk either, so two versions
//! of the AppImage don't rewrite it back and forth; `--install` does.
//!
//! Installing enables and starts the daemon but never restarts one that is
//! already running: that would stop its Tasks. A newer AppImage's daemon
//! takes over at the next login.
//!
//! The autostart entry is the user's to turn off, in Settings or from their
//! desktop, and `autostart` keeps it off once they did (ADR 0081).

pub(crate) mod autostart;
mod render;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use autostart::Autostart;
#[cfg(test)]
use render::MARKER;
use render::{APP, ENTRIES, EXTRACT_AND_RUN, ICON_NAME, Target, UNIT_NAME, UnknownProgram};

/// The version the installed files name.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the user asked of the installation on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// `--install`.
    Install,
    /// `--uninstall`.
    Uninstall,
}

/// Why the AppImage couldn't install or uninstall itself.
#[derive(Debug, thiserror::Error)]
pub(crate) enum InstallError {
    /// `--install` from something other than the AppImage.
    #[error(
        "only the AppImage installs itself; the Nix package installs with home-manager \
         (see docs/linux-install.md)"
    )]
    NotAnAppImage,
    /// `APPIMAGE` isn't a path the installed files can start.
    #[error("APPIMAGE is {0:?}, which isn't an absolute path to a file")]
    BadAppImage(OsString),
    /// Neither `HOME` nor the XDG directories are set.
    #[error("HOME isn't set, so there is nowhere to install to")]
    NoHome,
    /// A desktop entry names a program the AppImage doesn't hold.
    #[error(transparent)]
    Render(#[from] UnknownProgram),
    /// A file couldn't be read, written or removed.
    #[error("couldn't write {}: {source}", path.display())]
    File {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// `systemctl --user` failed.
    #[error("`systemctl --user {command}` failed: {message}")]
    Systemctl {
        /// The arguments after `--user`.
        command: String,
        /// What it printed, or why it couldn't run.
        message: String,
    },
}

/// The directories the installation writes to, from the XDG base
/// directory variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dirs {
    /// `XDG_CONFIG_HOME`, or `~/.config`.
    config: PathBuf,
    /// `XDG_DATA_HOME`, or `~/.local/share`.
    data: PathBuf,
}

impl Dirs {
    /// The directories this process's environment names.
    pub(crate) fn from_env() -> Result<Self, InstallError> {
        Self::from_vars(
            env::var_os("HOME"),
            env::var_os("XDG_CONFIG_HOME"),
            env::var_os("XDG_DATA_HOME"),
        )
    }

    /// The XDG variables win when they hold an absolute path, as the
    /// specification says; otherwise the directories under `home`.
    fn from_vars(
        home: Option<OsString>,
        config: Option<OsString>,
        data: Option<OsString>,
    ) -> Result<Self, InstallError> {
        let absolute =
            |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
        let home = absolute(home);
        let under_home = |relative: &str| {
            home.as_ref()
                .map(|home| home.join(relative))
                .ok_or(InstallError::NoHome)
        };
        Ok(Self {
            config: absolute(config).map_or_else(|| under_home(".config"), Ok)?,
            data: absolute(data).map_or_else(|| under_home(".local/share"), Ok)?,
        })
    }

    fn unit(&self) -> PathBuf {
        self.config.join("systemd/user").join(UNIT_NAME)
    }

    /// The link `systemctl enable` makes for the unit.
    fn unit_wants(&self) -> PathBuf {
        self.config
            .join("systemd/user/default.target.wants")
            .join(UNIT_NAME)
    }

    fn autostart(&self, name: &str) -> PathBuf {
        self.config.join("autostart").join(name)
    }

    fn application(&self, name: &str) -> PathBuf {
        self.data.join("applications").join(name)
    }

    fn icon(&self) -> PathBuf {
        self.data
            .join("icons/hicolor/scalable/apps")
            .join(ICON_NAME)
    }

    /// The first directory between `path` and its XDG base directory that is
    /// a symlink, such as an autostart directory linked from a dotfiles
    /// repository: writing there would write into whatever manages it.
    fn linked_ancestor(&self, path: &Path) -> Option<PathBuf> {
        let base = [&self.config, &self.data]
            .into_iter()
            .find(|base| path.starts_with(base))?;
        path.ancestors()
            .skip(1)
            .take_while(|ancestor| *ancestor != base.as_path())
            .find(|ancestor| fs::symlink_metadata(ancestor).is_ok_and(|meta| meta.is_symlink()))
            .map(Path::to_path_buf)
    }

    /// Every file the installation writes, the unit first.
    fn paths(&self) -> Vec<PathBuf> {
        let mut paths = vec![self.unit()];
        paths.push(self.autostart(APP.name));
        paths.extend(ENTRIES.iter().map(|entry| self.application(entry.name)));
        paths.push(self.icon());
        paths
    }
}

/// The AppImage this process runs from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppImage {
    path: String,
    extract_and_run: bool,
}

impl AppImage {
    /// The AppImage `APPIMAGE` names, or `None` when this process isn't one.
    pub(crate) fn from_env() -> Result<Option<Self>, InstallError> {
        Self::from_vars(
            env::var_os("APPIMAGE"),
            env::var_os(EXTRACT_AND_RUN).as_deref(),
            env::var_os("APPDIR").as_deref(),
        )
    }

    /// Resolves the AppImage from its `path` and whether its runtime unpacked
    /// it. The runtime names the extraction `appimage_extracted_*` in
    /// `appdir`, including when the app uses the extract-and-run flag or
    /// `AppRun` has cleared the extract variable.
    ///
    /// # Errors
    ///
    /// An AppImage path the unit or desktop entries cannot represent.
    fn from_vars(
        path: Option<OsString>,
        extract_and_run: Option<&OsStr>,
        appdir: Option<&OsStr>,
    ) -> Result<Option<Self>, InstallError> {
        let Some(path) = path else {
            return Ok(None);
        };
        let unpacked = ensemblr_base::appimage::is_extracted(extract_and_run, appdir);
        Self::new(path, unpacked).map(Some)
    }

    /// Refuses a path the unit and the desktop entries couldn't hold.
    fn new(path: OsString, extract_and_run: bool) -> Result<Self, InstallError> {
        let valid = path
            .to_str()
            .filter(|text| Path::new(text).is_absolute())
            .filter(|text| !text.chars().any(char::is_control))
            .map(str::to_owned);
        match valid {
            Some(path) => Ok(Self {
                path,
                extract_and_run,
            }),
            None => Err(InstallError::BadAppImage(path)),
        }
    }

    fn target(&self) -> Target<'_> {
        Target {
            path: &self.path,
            version: VERSION,
            extract_and_run: self.extract_and_run,
        }
    }
}

/// How hard an install tries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// A start of the UI: writes only when something is out of date, and
    /// leaves another installation alone.
    Automatic,
    /// `--install`: writes everything, replacing whatever is there.
    Forced,
}

/// What an install did.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Installed {
    /// Every file was already there for this AppImage and version.
    UpToDate,
    /// Wrote the files and enabled the daemon. `replaced` lists files the
    /// AppImage hadn't written.
    Written { replaced: Vec<PathBuf> },
    /// The AppImage didn't write `path`, or `path` is a linked directory,
    /// so Concierge is installed another way; a start leaves it alone.
    LeftAlone { path: PathBuf },
    /// A newer version installed itself from `appimage`, which is still
    /// there; a start of this older one leaves its installation alone.
    Newer { version: String, appimage: PathBuf },
}

/// What an uninstall did.
#[derive(Debug, Default)]
struct Uninstalled {
    /// Files it removed.
    removed: Vec<PathBuf>,
    /// Files in its places that the AppImage didn't write, left there.
    kept: Vec<PathBuf>,
    /// Stopping or disabling the daemon failed; the files went anyway.
    problem: Option<InstallError>,
}

/// What is at one of the installation's paths.
#[derive(Debug, PartialEq, Eq)]
enum Existing {
    Missing,
    /// A file the AppImage wrote, with its contents.
    Ours(String),
    /// Anything else, a symlink included: home-manager links its unit.
    Foreign,
}

/// Runs `systemctl --user` with the given arguments.
type Systemctl<'a> = &'a mut dyn FnMut(&[&str]) -> Result<(), String>;

/// `--install` or `--uninstall`: does it, prints what happened and exits.
pub(crate) fn run(request: Request) -> ExitCode {
    let result = Dirs::from_env().and_then(|dirs| match request {
        Request::Install => install_requested(&dirs),
        Request::Uninstall => {
            let uninstalled = uninstall(&dirs, &mut systemctl);
            refresh_desktop_database(&dirs);
            Ok(uninstall_report(uninstalled))
        }
    });
    match result {
        Ok(report) => {
            let mut out = io::stdout().lock();
            match out.write_all(report.as_bytes()).and_then(|()| out.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        Err(error) => {
            eprintln!("concierge-app: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Run as the UI starts: installs the AppImage when it isn't installed
/// yet, or brings the installation up to date. A message for the user when
/// that failed.
pub(crate) fn on_start() -> Option<String> {
    let outcome = AppImage::from_env().and_then(|appimage| {
        let Some(appimage) = appimage else {
            return Ok(None);
        };
        let dirs = Dirs::from_env()?;
        let installed = install(&appimage, &dirs, Mode::Automatic, &mut systemctl)?;
        if matches!(installed, Installed::Written { .. }) {
            refresh_desktop_database(&dirs);
        }
        Ok(Some(installed))
    });
    match outcome {
        Ok(None) => None,
        Ok(Some(Installed::UpToDate)) => {
            tracing::debug!("the AppImage's installation is up to date");
            None
        }
        Ok(Some(Installed::Written { .. })) => {
            tracing::info!("installed the daemon's unit and the autostart entry for this AppImage");
            None
        }
        Ok(Some(Installed::Newer { version, appimage })) => {
            tracing::info!(
                %version,
                appimage = %appimage.display(),
                "a newer Concierge AppImage is installed; this one leaves it alone"
            );
            None
        }
        Ok(Some(Installed::LeftAlone { path })) => {
            tracing::info!(
                path = %path.display(),
                "Concierge is installed another way; the AppImage leaves it alone"
            );
            None
        }
        Err(error) => {
            tracing::error!(%error, "couldn't install the AppImage");
            Some(format!(
                "Concierge couldn't set itself up to start at login: {error}. Run the AppImage \
                 with --install in a terminal to try again."
            ))
        }
    }
}

fn install_requested(dirs: &Dirs) -> Result<String, InstallError> {
    let appimage = AppImage::from_env()?.ok_or(InstallError::NotAnAppImage)?;
    let installed = install(&appimage, dirs, Mode::Forced, &mut systemctl)?;
    refresh_desktop_database(dirs);
    let mut report = String::new();
    if let Installed::Written { replaced } = installed {
        for path in replaced {
            let _ = writeln!(report, "Replaced {}", path.display());
        }
    }
    let _ = writeln!(
        report,
        "Installed Concierge {VERSION} from {}.",
        appimage.path
    );
    report.push_str(match autostart::state(dirs)? {
        Autostart::Off => {
            "The daemon starts at login. The app doesn't, as you chose; Settings › General \
             turns that back on.\n"
        }
        Autostart::On | Autostart::Elsewhere { .. } => {
            "The daemon starts at login, and so does the app, with its window hidden.\n"
        }
    });
    Ok(report)
}

fn uninstall_report(uninstalled: Uninstalled) -> String {
    let mut report = String::new();
    for path in &uninstalled.removed {
        let _ = writeln!(report, "Removed {}", path.display());
    }
    for path in &uninstalled.kept {
        let _ = writeln!(
            report,
            "Kept {}: the AppImage didn't install it",
            path.display()
        );
    }
    if let Some(problem) = uninstalled.problem {
        let _ = writeln!(report, "Warning: {problem}");
    }
    if uninstalled.removed.is_empty() {
        report.push_str("The AppImage wasn't installed.\n");
    }
    report
}

/// Writes the installation's files when `mode` calls for it, then enables
/// and starts the daemon.
fn install(
    appimage: &AppImage,
    dirs: &Dirs,
    mode: Mode,
    systemctl: Systemctl<'_>,
) -> Result<Installed, InstallError> {
    let planned = plan(appimage, dirs)?;
    if mode == Mode::Automatic {
        if let Some(Planned { path, .. }) = planned
            .iter()
            .find(|file| file.existing == Existing::Foreign)
        {
            return Ok(Installed::LeftAlone { path: path.clone() });
        }
        if let Some(path) = planned
            .iter()
            .find_map(|file| dirs.linked_ancestor(&file.path))
        {
            return Ok(Installed::LeftAlone { path });
        }
        let current = planned.iter().all(
            |file| matches!(&file.existing, Existing::Ours(on_disk) if *on_disk == file.contents),
        );
        if current {
            return Ok(Installed::UpToDate);
        }
        if let Some(newer) = planned
            .first()
            .and_then(|unit| newer_installation(&unit.existing, appimage))
        {
            return Ok(newer);
        }
    }
    let mut replaced = Vec::new();
    for file in &planned {
        write(&file.path, &file.contents)?;
        if file.existing == Existing::Foreign {
            replaced.push(file.path.clone());
        }
    }
    run_systemctl(systemctl, &["daemon-reload"])?;
    run_systemctl(systemctl, &["enable", "--now", UNIT_NAME])?;
    Ok(Installed::Written { replaced })
}

/// A file the installation writes.
struct Planned {
    path: PathBuf,
    /// What it should hold.
    contents: String,
    /// What is there now.
    existing: Existing,
}

/// Every file the installation writes, the unit first, with what is there
/// now. The autostart entry is left out while the user keeps it off.
fn plan(appimage: &AppImage, dirs: &Dirs) -> Result<Vec<Planned>, InstallError> {
    let mut planned = Vec::new();
    for (path, contents) in render(appimage, dirs)? {
        let existing = read(&path)?;
        planned.push(Planned {
            path,
            contents,
            existing,
        });
    }
    let unit_installed = planned
        .first()
        .is_some_and(|unit| matches!(unit.existing, Existing::Ours(_)));
    let entry = dirs.autostart(APP.name);
    planned
        .retain(|file| file.path != entry || !autostart::kept_off(unit_installed, &file.existing));
    Ok(planned)
}

/// The installation a newer version made from an AppImage that is still on
/// disk, as the unit's marker names it, or `None`.
fn newer_installation(unit: &Existing, appimage: &AppImage) -> Option<Installed> {
    let Existing::Ours(contents) = unit else {
        return None;
    };
    let marker = render::marker(contents)?;
    let other = Path::new(marker.appimage?);
    (is_newer(marker.version, VERSION) && other != Path::new(&appimage.path) && other.is_file())
        .then(|| Installed::Newer {
            version: marker.version.to_owned(),
            appimage: other.to_owned(),
        })
}

/// Whether version `a` is newer than `b`, comparing their dotted numbers. A
/// version that isn't dotted numbers is never newer, so an odd one doesn't
/// hold an installation back.
fn is_newer(a: &str, b: &str) -> bool {
    let numbers = |version: &str| -> Option<Vec<u64>> {
        version
            .split(['-', '+'])
            .next()?
            .split('.')
            .map(|part| part.parse().ok())
            .collect()
    };
    matches!((numbers(a), numbers(b)), (Some(a), Some(b)) if a > b)
}

/// Stops and disables the daemon if the AppImage installed it, then removes
/// every file the AppImage wrote and nothing else.
fn uninstall(dirs: &Dirs, systemctl: Systemctl<'_>) -> Uninstalled {
    let mut uninstalled = Uninstalled::default();
    let unit = dirs.unit();
    let ours = |path: &Path| matches!(read(path), Ok(Existing::Ours(_)));
    let unit_was_ours = ours(&unit);
    if unit_was_ours && let Err(error) = run_systemctl(systemctl, &["disable", "--now", UNIT_NAME])
    {
        uninstalled.problem = Some(error);
        // `disable` removes this link; without it, remove it here, as long as
        // it is the one `enable` made for this unit.
        let wants = dirs.unit_wants();
        if fs::read_link(&wants).is_ok_and(|target| target == unit) {
            remove(&wants, &mut uninstalled);
        }
    }
    for path in dirs.paths() {
        match read(&path) {
            Ok(Existing::Ours(_)) => remove(&path, &mut uninstalled),
            Ok(Existing::Foreign) => uninstalled.kept.push(path),
            Ok(Existing::Missing) => {}
            Err(error) => {
                uninstalled.problem.get_or_insert(error);
            }
        }
    }
    if unit_was_ours && let Err(error) = run_systemctl(systemctl, &["daemon-reload"]) {
        uninstalled.problem.get_or_insert(error);
    }
    uninstalled
}

/// Every file the installation writes, with its contents.
fn render(appimage: &AppImage, dirs: &Dirs) -> Result<Vec<(PathBuf, String)>, InstallError> {
    let target = appimage.target();
    let mut files = vec![
        (dirs.unit(), render::unit(target)),
        (dirs.autostart(APP.name), render::autostart(APP, target)?),
    ];
    for entry in ENTRIES {
        files.push((
            dirs.application(entry.name),
            render::application(*entry, target)?,
        ));
    }
    files.push((dirs.icon(), render::icon(VERSION)));
    Ok(files)
}

fn read(path: &Path) -> Result<Existing, InstallError> {
    let error = |source| InstallError::File {
        path: path.to_owned(),
        source,
    };
    match fs::symlink_metadata(path) {
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Existing::Missing),
        Err(source) => return Err(error(source)),
        Ok(metadata) if !metadata.is_file() => return Ok(Existing::Foreign),
        Ok(_) => {}
    }
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8(bytes)
            .ok()
            .filter(|text| render::marker(text).is_some())
            .map_or(Existing::Foreign, Existing::Ours)),
        Err(source) => Err(error(source)),
    }
}

/// Writes `path` through a temporary file beside it, so nothing reads it
/// half written. The temporary file is created fresh, never opened through
/// a symlink someone left in its place, and the rename replaces a symlink
/// at `path` rather than writing through it.
fn write(path: &Path, contents: &str) -> Result<(), InstallError> {
    let error = |source| InstallError::File {
        path: path.to_owned(),
        source,
    };
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(error(io::Error::from(io::ErrorKind::InvalidInput)));
    };
    fs::create_dir_all(parent).map_err(error)?;
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(".concierge-new");
    let temporary = parent.join(temporary);
    // One left by a write that didn't finish, or anything in its place.
    let _stale = fs::remove_file(&temporary);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        // Synced before the rename, so a crash can't leave an empty file
        // in the old one's place.
        .and_then(|mut file| {
            file.write_all(contents.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|source| {
            let _ = fs::remove_file(&temporary);
            error(source)
        })
}

fn remove(path: &Path, uninstalled: &mut Uninstalled) {
    match fs::remove_file(path) {
        Ok(()) => uninstalled.removed.push(path.to_owned()),
        Err(source) => {
            uninstalled.problem.get_or_insert(InstallError::File {
                path: path.to_owned(),
                source,
            });
        }
    }
}

fn run_systemctl(systemctl: Systemctl<'_>, arguments: &[&str]) -> Result<(), InstallError> {
    systemctl(arguments).map_err(|message| InstallError::Systemctl {
        command: arguments.join(" "),
        message,
    })
}

/// Rebuilds `mimeinfo.cache` in the applications directory, so `GLib` apps, the
/// `OpenURI` portal and `xdg-open` see the share entry and the
/// `x-scheme-handler/concierge` handler. Best effort: without the tool the
/// entries still work wherever the desktop scans the directory itself.
fn refresh_desktop_database(dirs: &Dirs) {
    run_update_desktop_database("update-desktop-database", &dirs.data.join("applications"));
}

fn run_update_desktop_database(program: &str, directory: &Path) {
    match Command::new(program).arg(directory).output() {
        Ok(output) if output.status.success() => {}
        Ok(output) => tracing::debug!(
            status = %output.status,
            directory = %directory.display(),
            "{program} failed"
        ),
        Err(error) => tracing::debug!(%error, "couldn't run {program}"),
    }
}

/// The real `systemctl --user`.
fn systemctl(arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("systemctl")
        .arg("--user")
        .args(arguments)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(match stderr.trim() {
            "" => output.status.to_string(),
            message => message.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests;
