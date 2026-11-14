//! Open in on Linux: the desktop files under the XDG data directories, an
//! earlier directory's file hiding a later one's with the same id (the
//! Desktop Entry specification), their icons in the user's icon theme,
//! then `hicolor`, then `pixmaps`, and the launch, detached from the daemon
//! under `setsid`.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_core::desktop_entry;
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::{OpenTarget, SettingsFailure};

use super::Found;
use crate::config::Config;
use crate::spawn;

/// How deep under `applications/` desktop files are looked for.
const DEPTH: usize = 3;

/// Where an icon theme keeps an app's icon, best first: the specification's
/// `48x48/apps`, Breeze's `apps/48`, then scalable and larger sizes.
const ICON_DIRS: [&str; 8] = [
    "48x48/apps",
    "apps/48",
    "scalable/apps",
    "apps/scalable",
    "64x64/apps",
    "128x128/apps",
    "256x256/apps",
    "32x32/apps",
];

/// What GPUI draws.
const ICON_EXTENSIONS: [&str; 2] = ["png", "svg"];

/// Every target this session's desktop files offer, unsorted. `path` is
/// the daemon's `PATH`, for `TryExec` and the programs.
pub(super) fn discover(path: &OsStr) -> Vec<Found> {
    let home = ensemblr_protocol::places::home();
    let env = |name: &str| std::env::var_os(name);
    let dirs = data_dirs(&env, home.as_deref());
    let theme = icon_theme(&env, home.as_deref());
    scan(&dirs, theme.as_deref(), path)
}

/// The XDG data directories, most important first: `$XDG_DATA_HOME`, then
/// `$XDG_DATA_DIRS`, then NixOS's profiles and Flatpak's exports where the
/// daemon's environment leaves them out.
pub(super) fn data_dirs(
    env: &dyn Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    let mut dirs: Vec<PathBuf> = Vec::new();
    dirs.extend(
        set("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|home| home.join(".local/share"))),
    );
    let system = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(std::env::split_paths(&system));
    if let Some(home) = home {
        dirs.push(home.join(".nix-profile/share"));
        dirs.push(home.join(".local/share/flatpak/exports/share"));
    }
    dirs.push(PathBuf::from("/run/current-system/sw/share"));
    if let Some(user) = set("USER") {
        let mut profile = PathBuf::from("/etc/profiles/per-user");
        profile.push(user);
        profile.push("share");
        dirs.push(profile);
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    let mut seen = HashSet::new();
    dirs.retain(|dir| dir.is_absolute() && seen.insert(dir.clone()));
    dirs
}

/// The user's icon theme: KDE's, then GTK's.
fn icon_theme(env: &dyn Fn(&str) -> Option<OsString>, home: Option<&Path>) -> Option<String> {
    let config = env("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".config")))?;
    let read = |file: &str, group: &str, key: &str| {
        let text = std::fs::read_to_string(config.join(file)).ok()?;
        ini_value(&text, group, key)
    };
    read("kdeglobals", "[Icons]", "Theme")
        .or_else(|| read("gtk-3.0/settings.ini", "[Settings]", "gtk-icon-theme-name"))
}

/// `key`'s value in `group` of an INI file.
fn ini_value(text: &str, group: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == group;
        } else if inside
            && let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            let value = value.trim();
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

/// The usable targets under `dirs`' `applications/`.
pub(super) fn scan(dirs: &[PathBuf], theme: Option<&str>, path: &OsStr) -> Vec<Found> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for dir in dirs {
        let applications = dir.join("applications");
        for file in desktop_files(&applications) {
            let Some(id) = file_id(&applications, &file) else {
                continue;
            };
            // The first file with an id wins, hidden or not.
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(target) = target(&file, id, dirs, theme, path) {
                found.push(target);
            }
        }
    }
    found
}

/// The target `file` offers, if Open in can use it.
fn target(
    file: &Path,
    id: String,
    dirs: &[PathBuf],
    theme: Option<&str>,
    path: &OsStr,
) -> Option<Found> {
    let entry = desktop_entry::parse(&std::fs::read_to_string(file).ok()?)?;
    if entry.hidden || entry.no_display {
        return None;
    }
    let kind = desktop_entry::classify(&entry)?;
    if entry
        .try_exec
        .as_deref()
        .is_some_and(|program| !on_path(program, path))
    {
        return None;
    }
    let program = desktop_entry::exec_words(&entry, file).into_iter().next()?;
    if !on_path(&program, path) {
        return None;
    }
    let icon = entry
        .icon
        .as_deref()
        .and_then(|icon| find_icon(icon, dirs, theme));
    let ssh = super::remote::editor(&id).is_some();
    Some(Found {
        target: OpenTarget {
            id,
            name: entry.name.clone(),
            kind,
            icon,
            ssh,
        },
        entry,
        file: file.to_owned(),
    })
}

/// The `.desktop` files under `dir`, a few levels deep, in name order.
fn desktop_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut walk = vec![(dir.to_owned(), 0)];
    while let Some((dir, depth)) = walk.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_dir && depth < DEPTH {
                walk.push((path, depth + 1));
            } else if path.extension() == Some(OsStr::new("desktop")) {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// A desktop file's id: its path under `applications/`, `/` made `-`.
fn file_id(applications: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(applications).ok()?.to_str()?;
    Some(relative.replace('/', "-"))
}

/// `program`, absolute or on `path`, is a file there.
fn on_path(program: &str, path: &OsStr) -> bool {
    let program = Path::new(program);
    if program.is_absolute() {
        return program.is_file();
    }
    program.components().count() == 1
        && std::env::split_paths(path).any(|dir| dir.join(program).is_file())
}

/// `icon`'s file: itself when it is a path, else in `theme`, then
/// `hicolor`, then `pixmaps`.
fn find_icon(icon: &str, dirs: &[PathBuf], theme: Option<&str>) -> Option<PathBuf> {
    let as_path = Path::new(icon);
    if as_path.is_absolute() {
        return as_path.is_file().then(|| as_path.to_owned());
    }
    let themes: Vec<&str> = theme
        .into_iter()
        .chain(std::iter::once("hicolor"))
        .collect();
    let bases = || {
        themes
            .iter()
            .flat_map(|theme| dirs.iter().map(move |dir| dir.join("icons").join(theme)))
    };
    for base in bases() {
        for sub in ICON_DIRS {
            if let Some(found) = with_extension(&base.join(sub), icon) {
                return Some(found);
            }
        }
    }
    // Any other size a theme keeps it at: Zed ships 512x512 alone.
    if let Some(found) = bases().find_map(|base| any_size(&base, icon)) {
        return Some(found);
    }
    dirs.iter()
        .map(|dir| dir.join("pixmaps"))
        .chain(std::iter::once(PathBuf::from("/usr/share/pixmaps")))
        .find_map(|dir| with_extension(&dir, icon))
}

/// `icon` in any `<size>/apps/` or `apps/<size>/` under a theme's `base`:
/// the smallest size of 48 or more, else the largest below it, so a 16 px
/// icon isn't drawn where a 512 px one exists.
fn any_size(base: &Path, icon: &str) -> Option<PathBuf> {
    let sub_dirs = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect()
    };
    let named = |dir: &Path| {
        dir.file_name()
            .map_or(0, |name| drawn_size(&name.to_string_lossy()))
    };
    let mut subs: Vec<(u32, PathBuf)> = sub_dirs(base)
        .into_iter()
        .map(|size| (named(&size), size.join("apps")))
        .chain(
            sub_dirs(&base.join("apps"))
                .into_iter()
                .map(|size| (named(&size), size)),
        )
        .collect();
    subs.sort_by_key(|(size, dir)| {
        let fits = *size >= ICON_LEAST;
        (
            !fits,
            if fits { *size } else { u32::MAX - size },
            dir.clone(),
        )
    });
    subs.iter().find_map(|(_, sub)| with_extension(sub, icon))
}

/// The least an icon is drawn at before a smaller one is taken.
const ICON_LEAST: u32 = 48;

/// How big a theme's size directory draws: `512x512`, `512x512@2` and
/// Breeze's `48` by their first number, `scalable` as large as any, a name
/// with no number as none.
fn drawn_size(name: &str) -> u32 {
    if name == "scalable" {
        return u32::MAX;
    }
    name.split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0)
}

/// `dir/name.png` or `dir/name.svg`, whichever is there.
fn with_extension(dir: &Path, name: &str) -> Option<PathBuf> {
    ICON_EXTENSIONS
        .iter()
        .map(|extension| dir.join(format!("{name}.{extension}")))
        .find(|candidate| candidate.is_file())
}

/// The argv that opens `folder` in `found`.
pub(super) fn argv(found: &Found, folder: &Path) -> Vec<String> {
    desktop_entry::expand_exec(&found.entry, &found.file, folder)
}

/// The argv that opens `remote`, a folder on another Machine, in `found`
/// through the editor's SSH mode; `None` when `found` has none or `remote`
/// can't be given to it.
pub(super) fn remote_argv(
    found: &Found,
    remote: &ensemblr_protocol::settings::RemoteFolder,
) -> Result<Vec<String>, super::remote::Refused> {
    let editor =
        super::remote::editor(&found.target.id).ok_or(super::remote::Refused::Malformed)?;
    let program = desktop_entry::exec_words(&found.entry, &found.file)
        .into_iter()
        .next()
        .ok_or(super::remote::Refused::Malformed)?;
    let address = super::remote::address(editor, remote, false)?;
    let mut argv = vec![program];
    argv.extend(super::remote::words(editor, address));
    Ok(argv)
}

/// The argv that opens `folder` in `found`, a program that runs in a
/// terminal, inside `terminal`.
// shortcut: `-e` is the convention most terminals keep (xterm, Konsole,
// Alacritty, GNOME's); one that wants `--` gets it wrong. Read the
// `X-TerminalArgExec` key once the spec's terminal intent lands.
pub(super) fn in_terminal(terminal: &Found, found: &Found, folder: &Path) -> Vec<String> {
    let mut argv = desktop_entry::exec_words(&terminal.entry, &terminal.file);
    argv.push("-e".to_owned());
    argv.extend(self::argv(found, folder));
    argv
}

/// Starts `argv` in `folder`, in a session of its own so it outlives the
/// daemon, with the app's display.
///
/// # Errors
///
/// `launch_failed` when it isn't there or didn't start.
pub(super) async fn launch(
    config: &Config,
    argv: &[String],
    folder: &Path,
    env: &[(String, String)],
) -> Result<(), Failure> {
    let failed = |status| Failure::Settings(SettingsFailure::LaunchFailed { status });
    let Some((program, _)) = argv.split_first() else {
        return Err(failed(None));
    };
    if !on_path(program, &config.path) {
        return Err(failed(None));
    }
    // `setsid --fork` starts the program in a new session and returns.
    let mut command = spawn::command(config, "setsid");
    command
        .arg("--fork")
        .args(argv)
        .current_dir(folder)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let status = command.status().await.map_err(|error| {
        tracing::warn!(%error, %program, "couldn't start setsid for Open in");
        failed(None)
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(status.code()))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};

    use ensemblr_core::desktop_entry::TargetKind;

    use super::{data_dirs, ini_value, scan};

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn app(name: &str, categories: &str, icon: &str, extra: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec=sh %F\nIcon={icon}\n\
             Categories={categories}\n{extra}"
        )
    }

    #[test]
    fn desktop_entries_classify_and_icons_resolve() {
        let root = tempfile::tempdir().unwrap();
        let (home, system) = (root.path().join("home"), root.path().join("system"));
        let apps = |dir: &Path, file: &str| dir.join("applications").join(file);
        write(
            &apps(&home, "code.desktop"),
            &app("Code", "TextEditor;", "vscode", ""),
        );
        write(
            &apps(&system, "code.desktop"),
            &app("Old Code", "TextEditor;", "x", ""),
        );
        write(
            &apps(&home, "org.kde.konsole.desktop"),
            &app(
                "Konsole",
                "System;TerminalEmulator;",
                "utilities-terminal",
                "",
            ),
        );
        let absolute = system.join("dolphin.png");
        write(&absolute, "png");
        write(
            &apps(&system, "kde/dolphin.desktop"),
            &app(
                "Dolphin",
                "System;FileManager;",
                &absolute.to_string_lossy(),
                "",
            ),
        );
        write(
            &apps(&home, "helper.desktop"),
            &app("Helper", "TextEditor;", "a", "NoDisplay=true\n"),
        );
        write(
            &apps(&home, "player.desktop"),
            &app("Player", "AudioVideo;", "a", ""),
        );
        write(
            &apps(&home, "gone.desktop"),
            &app("Gone", "IDE;", "a", "TryExec=/nonexistent/gone\n"),
        );
        write(
            &apps(&home, "pix.desktop"),
            &app("Pix", "Development;IDE;", "pixie", ""),
        );
        write(&system.join("icons/hicolor/48x48/apps/vscode.png"), "png");
        write(
            &home.join("icons/Breeze/apps/48/utilities-terminal.svg"),
            "<svg/>",
        );
        write(&system.join("pixmaps/pixie.png"), "png");
        let path = std::env::var_os("PATH").unwrap_or_default();

        let mut found = scan(&[home.clone(), system.clone()], Some("Breeze"), &path);
        super::super::sort(&mut found);

        let listed: Vec<(&str, &str, TargetKind, Option<&Path>)> = found
            .iter()
            .map(|found| {
                let target = &found.target;
                (
                    target.id.as_str(),
                    target.name.as_str(),
                    target.kind,
                    target.icon.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                (
                    "code.desktop",
                    "Code",
                    TargetKind::Editor,
                    Some(system.join("icons/hicolor/48x48/apps/vscode.png").as_path())
                ),
                (
                    "pix.desktop",
                    "Pix",
                    TargetKind::Editor,
                    Some(system.join("pixmaps/pixie.png").as_path())
                ),
                (
                    "org.kde.konsole.desktop",
                    "Konsole",
                    TargetKind::Terminal,
                    Some(
                        home.join("icons/Breeze/apps/48/utilities-terminal.svg")
                            .as_path()
                    )
                ),
                (
                    "kde-dolphin.desktop",
                    "Dolphin",
                    TargetKind::FileManager,
                    Some(absolute.as_path())
                ),
            ]
        );
    }

    #[test]
    fn an_app_that_cant_open_a_folder_is_left_out_and_any_icon_size_is_found() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let apps = |file: &str| dir.join("applications").join(file);
        write(
            &apps("linear.desktop"),
            &app("Linear", "Development;Office;", "linear", ""),
        );
        write(
            &apps("dev.zed.Zed.desktop"),
            &app("Zed", "Utility;TextEditor;Development;IDE;", "zed", ""),
        );
        // Zed ships its icon at 512x512 alone; a 16 px one beside it would
        // blur where 512 px is there to scale down.
        let zed = dir.join("icons/hicolor/512x512/apps/zed.png");
        write(&zed, "png");
        write(&dir.join("icons/hicolor/16x16/apps/zed.png"), "png");
        let path = std::env::var_os("PATH").unwrap_or_default();

        let found = scan(&[dir.to_owned()], None, &path);

        let listed: Vec<(&str, Option<&Path>)> = found
            .iter()
            .map(|found| (found.target.name.as_str(), found.target.icon.as_deref()))
            .collect();
        assert_eq!(listed, [("Zed", Some(zed.as_path()))]);
        assert_eq!(super::drawn_size("512x512@2"), 512);
        assert_eq!(super::drawn_size("48"), 48);
        assert_eq!(super::drawn_size("scalable"), u32::MAX);
        assert_eq!(super::drawn_size("symbolic"), 0);
    }

    #[test]
    fn the_data_dirs_start_with_the_users_and_keep_nixos_profiles() {
        let env = |name: &str| match name {
            "XDG_DATA_DIRS" => Some(OsString::from("/usr/share:/run/current-system/sw/share")),
            "USER" => Some(OsString::from("me")),
            _ => None,
        };

        let dirs = data_dirs(&env, Some(Path::new("/home/me")));

        assert_eq!(dirs[0], PathBuf::from("/home/me/.local/share"));
        assert_eq!(dirs[1], PathBuf::from("/usr/share"));
        assert!(dirs.contains(&PathBuf::from("/etc/profiles/per-user/me/share")));
        assert_eq!(
            dirs.iter()
                .filter(|dir| *dir == Path::new("/run/current-system/sw/share"))
                .count(),
            1
        );
    }

    #[test]
    fn an_ini_value_is_read_from_its_group() {
        let text = "[General]\nTheme=wrong\n[Icons]\nTheme = Papirus-Dark\n";

        assert_eq!(
            ini_value(text, "[Icons]", "Theme").as_deref(),
            Some("Papirus-Dark")
        );
        assert_eq!(ini_value(text, "[Missing]", "Theme"), None);
    }
}
