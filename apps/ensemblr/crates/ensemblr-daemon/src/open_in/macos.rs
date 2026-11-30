//! Open in on macOS: a curated set of editors, terminals and Finder,
//! included only when Launch Services resolves their stable bundle id.

use std::fs::File;
use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_core::desktop_entry::{DesktopEntry, TargetKind};
use ensemblr_core::product::Channel;
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::{OpenTarget, SettingsFailure};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;
use rustix::fs::{AtFlags, Mode, OFlags};
use rustix::io::Errno;

use super::Found;

mod icon;
use crate::config::Config;
use crate::spawn;

/// `/usr/bin/open` hands the folder and chosen app to Launch Services.
const OPEN: &str = "/usr/bin/open";

/// The apps Open in offers, identified independently of their install path.
const CURATED: &[Curated] = &[
    Curated::editor("com.microsoft.VSCode", "Visual Studio Code"),
    Curated::editor(
        "com.microsoft.VSCodeInsiders",
        "Visual Studio Code Insiders",
    ),
    Curated::editor("com.todesktop.230313mzl4w4u92", "Cursor"),
    Curated::editor("dev.zed.Zed", "Zed"),
    Curated::editor("com.sublimetext.4", "Sublime Text"),
    Curated::editor("com.barebones.bbedit", "BBEdit"),
    Curated::editor("com.panic.Nova", "Nova"),
    Curated::editor("com.macromates.TextMate", "TextMate"),
    Curated::editor("com.apple.dt.Xcode", "Xcode"),
    Curated::terminal("com.apple.Terminal", "Terminal"),
    Curated::terminal("com.googlecode.iterm2", "iTerm2"),
    Curated::terminal("dev.warp.Warp-Stable", "Warp"),
    Curated::terminal("com.mitchellh.ghostty", "Ghostty"),
    Curated::terminal("org.alacritty", "Alacritty"),
    Curated::terminal("com.github.wez.wezterm", "WezTerm"),
    Curated::terminal("net.kovidgoyal.kitty", "kitty"),
    Curated::file_manager("com.apple.finder", "Finder"),
];

#[derive(Clone, Copy)]
struct Curated {
    id: &'static str,
    name: &'static str,
    kind: TargetKind,
}

impl Curated {
    const fn editor(id: &'static str, name: &'static str) -> Self {
        Self {
            id,
            name,
            kind: TargetKind::Editor,
        }
    }

    const fn terminal(id: &'static str, name: &'static str) -> Self {
        Self {
            id,
            name,
            kind: TargetKind::Terminal,
        }
    }

    const fn file_manager(id: &'static str, name: &'static str) -> Self {
        Self {
            id,
            name,
            kind: TargetKind::FileManager,
        }
    }
}

/// Every curated app Launch Services says is installed.
pub(super) fn discover(config: &Config) -> Vec<Found> {
    discover_with(installed_application, |id, bundle| {
        workspace_icon(&config.places.data_dir, config.product.channel, id, bundle)
    })
}

fn discover_with(
    mut installed: impl FnMut(&str) -> Option<PathBuf>,
    mut icon: impl FnMut(&str, &Path) -> Option<PathBuf>,
) -> Vec<Found> {
    CURATED
        .iter()
        .filter_map(|app| {
            let bundle = installed(app.id)?;
            let icon = icon(app.id, &bundle);
            Some(Found {
                target: OpenTarget {
                    id: app.id.to_owned(),
                    name: app.name.to_owned(),
                    kind: app.kind,
                    icon: icon.clone(),
                    ssh: super::remote::editor(app.id).is_some(),
                },
                entry: DesktopEntry {
                    name: app.name.to_owned(),
                    exec: OPEN.to_owned(),
                    icon: icon.map(|path| path.to_string_lossy().into_owned()),
                    ..DesktopEntry::default()
                },
                file: bundle,
            })
        })
        .collect()
}

/// The installed app bundle Launch Services associates with `bundle_id`.
fn installed_application(bundle_id: &str) -> Option<PathBuf> {
    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    Some(PathBuf::from(url.path()?.to_string()))
}

/// Launch Services' real icon for `bundle`, through TIFF, because GPUI
/// doesn't decode an app bundle's ICNS resource, as one small PNG.
fn workspace_icon(data_dir: &Path, channel: Channel, id: &str, bundle: &Path) -> Option<PathBuf> {
    let image =
        NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&bundle.to_string_lossy()));
    let tiff = image.TIFFRepresentation()?;
    cache_icon(data_dir, channel, id, &icon::png(&tiff.to_vec())?)
}

/// A Product channel's icon namespace under its daemon-owned data directory.
fn icon_cache_dir(data_dir: &Path, channel: Channel) -> PathBuf {
    data_dir
        .join("cache")
        .join("open-in-icons")
        .join(channel.spec().service_name)
}

/// Publishes `bytes` atomically under `dir`, as a renderable image path.
fn cache_icon(data_dir: &Path, channel: Channel, id: &str, bytes: &[u8]) -> Option<PathBuf> {
    cache_icon_with_token(
        data_dir,
        channel,
        id,
        bytes,
        &uuid::Uuid::now_v7().simple().to_string(),
    )
}

/// Writes through a uniquely named file opened exclusively without following
/// a link, then renames the complete file over the prior cache entry.
fn cache_icon_with_token(
    data_dir: &Path,
    channel: Channel,
    id: &str,
    bytes: &[u8],
    token: &str,
) -> Option<PathBuf> {
    if !safe_component(id) || !safe_component(token) {
        return None;
    }
    let directory = open_icon_cache(data_dir, channel).ok()?;
    let destination_name = format!("{id}.png");
    let temporary_name = format!(".{id}-{token}.tmp");
    let written = fill(&directory, &temporary_name, bytes).and_then(|()| {
        rustix::fs::renameat(
            &directory,
            temporary_name.as_str(),
            &directory,
            destination_name.as_str(),
        )
        .map_err(std::io::Error::from)
    });
    if written.is_err() {
        let _gone = rustix::fs::unlinkat(&directory, temporary_name.as_str(), AtFlags::empty());
        return None;
    }
    // The 70 MB TIFF earlier builds cached in its place.
    let _gone = rustix::fs::unlinkat(&directory, format!("{id}.tiff").as_str(), AtFlags::empty());
    Some(icon_cache_dir(data_dir, channel).join(destination_name))
}

/// Opens the daemon-owned data directory, then creates and opens every cache
/// component relative to its verified descriptor without following links.
fn open_icon_cache(data_dir: &Path, channel: Channel) -> std::io::Result<OwnedFd> {
    let directory_flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = rustix::fs::open(data_dir, directory_flags, Mode::empty())?;
    for component in ["cache", "open-in-icons", channel.spec().service_name] {
        match rustix::fs::mkdirat(&directory, component, Mode::RWXU) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(error) => return Err(error.into()),
        }
        directory = rustix::fs::openat(&directory, component, directory_flags, Mode::empty())?;
    }
    Ok(directory)
}

fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn fill(directory: &OwnedFd, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = rustix::fs::openat(directory, name, flags, Mode::RUSR | Mode::WUSR)?;
    let mut file = File::from(fd);
    file.write_all(bytes)?;
    file.sync_all()
}

/// The Launch Services command that opens `folder` with `found`'s exact app.
pub(super) fn argv(found: &Found, folder: &Path) -> Vec<String> {
    vec![
        OPEN.to_owned(),
        "-a".to_owned(),
        found.file.to_string_lossy().into_owned(),
        folder.to_string_lossy().into_owned(),
    ]
}

/// The argv that opens `remote`, a folder on another Machine, in `found`
/// through the editor's SSH mode: the bundle's own command line tool for the
/// VS Code family, and `open zed://ssh/…` for Zed.
pub(super) fn remote_argv(
    found: &Found,
    remote: &ensemblr_protocol::settings::RemoteFolder,
) -> Result<Vec<String>, super::remote::Refused> {
    let editor =
        super::remote::editor(&found.target.id).ok_or(super::remote::Refused::Malformed)?;
    let address = super::remote::address(editor, remote, true)?;
    match super::remote::bundle_cli(editor) {
        Some(cli) => {
            let mut argv = vec![found.file.join(cli).to_string_lossy().into_owned()];
            argv.extend(super::remote::words(editor, address));
            Ok(argv)
        }
        None => Ok(vec![OPEN.to_owned(), address]),
    }
}

/// Curated apps are native app bundles, so none needs an outer terminal.
pub(super) fn in_terminal(_terminal: &Found, found: &Found, folder: &Path) -> Vec<String> {
    argv(found, folder)
}

/// Starts `/usr/bin/open`, which returns after asking Launch Services to open
/// the folder in the selected installed app.
///
/// # Errors
///
/// `launch_failed` when `open` couldn't start or declined the app.
pub(super) async fn launch(
    config: &Config,
    argv: &[String],
    folder: &Path,
    env: &[(String, String)],
) -> Result<(), Failure> {
    let failed = |status| Failure::Settings(SettingsFailure::LaunchFailed { status });
    let Some((program, arguments)) = argv.split_first() else {
        return Err(failed(None));
    };
    let status = spawn::command(config, program)
        .args(arguments)
        .current_dir(folder)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|error| {
            tracing::warn!(%error, %program, "couldn't start Open in through Launch Services");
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
    use std::collections::BTreeMap;
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use ensemblr_core::desktop_entry::TargetKind;
    use ensemblr_core::product::Channel;

    use super::{OPEN, argv, cache_icon, cache_icon_with_token, discover_with, icon_cache_dir};

    #[test]
    fn discovery_keeps_only_curated_apps_launch_services_resolves() {
        let installed = BTreeMap::from([
            (
                "com.microsoft.VSCode",
                PathBuf::from("/Applications/Visual Studio Code.app"),
            ),
            (
                "com.apple.Terminal",
                PathBuf::from("/System/Applications/Utilities/Terminal.app"),
            ),
            ("not.curated", PathBuf::from("/Applications/Other.app")),
        ]);
        let found = discover_with(
            |id| installed.get(id).cloned(),
            |_, bundle| Some(bundle.join("Contents/Resources/real.tiff")),
        );

        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|found| {
            found.target.id == "com.microsoft.VSCode"
                && found.target.kind == TargetKind::Editor
                && found.target.icon.as_deref()
                    == Some(Path::new(
                        "/Applications/Visual Studio Code.app/Contents/Resources/real.tiff",
                    ))
        }));
        assert!(found.iter().any(|found| {
            found.target.id == "com.apple.Terminal" && found.target.kind == TargetKind::Terminal
        }));
    }

    #[test]
    fn a_real_icon_is_cached_as_a_png_in_place_of_the_old_tiff() {
        let temp = tempfile::tempdir().unwrap();
        let bytes = b"a PNG fixture";
        let cache = icon_cache_dir(temp.path(), Channel::Release);
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("com.example.Editor.tiff"), b"old").unwrap();
        let icon = cache_icon(temp.path(), Channel::Release, "com.example.Editor", bytes).unwrap();

        assert_eq!(icon.extension(), Some(OsStr::new("png")));
        assert_eq!(fs::read(icon).unwrap(), bytes);
        assert!(!cache.join("com.example.Editor.tiff").exists());
    }

    #[test]
    fn every_channel_has_its_own_daemon_icon_namespace() {
        let temp = tempfile::tempdir().unwrap();

        assert_eq!(
            icon_cache_dir(temp.path(), Channel::Release),
            temp.path().join("cache/open-in-icons/ensemblr")
        );
        assert_eq!(
            icon_cache_dir(temp.path(), Channel::Release),
            temp.path().join("cache/open-in-icons/ensemblr")
        );
    }

    #[test]
    fn hostile_cache_links_are_never_followed() {
        let temp = tempfile::tempdir().unwrap();
        let cache = icon_cache_dir(temp.path(), Channel::Release);
        fs::create_dir_all(&cache).unwrap();
        let victim = temp.path().join("victim");
        fs::write(&victim, b"keep").unwrap();
        let hostile = cache.join(".com.example.Editor-fixed.tmp");
        symlink(&victim, &hostile).unwrap();

        assert!(
            cache_icon_with_token(
                temp.path(),
                Channel::Release,
                "com.example.Editor",
                b"replacement",
                "fixed",
            )
            .is_none()
        );
        assert_eq!(fs::read(&victim).unwrap(), b"keep");
        assert!(fs::symlink_metadata(hostile).is_err());

        let destination = cache.join("com.example.Editor.png");
        symlink(&victim, &destination).unwrap();

        let cached = cache_icon_with_token(
            temp.path(),
            Channel::Release,
            "com.example.Editor",
            b"replacement",
            "other",
        )
        .unwrap();

        assert_eq!(cached, destination);
        assert_eq!(fs::read(&victim).unwrap(), b"keep");
        assert_eq!(fs::read(&cached).unwrap(), b"replacement");
        assert!(!fs::symlink_metadata(cached).unwrap().is_symlink());
    }

    #[test]
    fn a_hostile_cache_parent_link_is_never_followed() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let outside = temp.path().join("outside");
        fs::create_dir(&data).unwrap();
        fs::create_dir(&outside).unwrap();
        symlink(&outside, data.join("cache")).unwrap();
        assert!(
            cache_icon_with_token(
                &data,
                Channel::Release,
                "com.example.Editor",
                b"replacement",
                "parent",
            )
            .is_none()
        );
        assert!(!outside.join("open-in-icons").exists());
    }

    #[test]
    fn argv_names_the_resolved_bundle_and_folder_without_a_shell() {
        let found = discover_with(
            |id| {
                (id == "com.apple.finder")
                    .then(|| PathBuf::from("/System/Library/CoreServices/Finder.app"))
            },
            |_, _| None,
        )
        .pop()
        .unwrap();

        assert_eq!(
            argv(&found, Path::new("/tmp/a folder")),
            [
                OPEN,
                "-a",
                "/System/Library/CoreServices/Finder.app",
                "/tmp/a folder",
            ]
        );
    }

    #[test]
    fn remote_folders_open_through_the_bundles_cli_or_zeds_scheme() {
        use ensemblr_protocol::settings::{OpenTarget, RemoteFolder};

        use super::{Found, remote_argv};

        let found = |id: &str, bundle: &str| Found {
            target: OpenTarget {
                id: id.to_owned(),
                name: String::new(),
                kind: TargetKind::Editor,
                icon: None,
                ssh: true,
            },
            entry: ensemblr_core::desktop_entry::DesktopEntry::default(),
            file: PathBuf::from(bundle),
        };
        let remote = RemoteFolder {
            host: "box".to_owned(),
            user: None,
            port: None,
            path: "/srv/app".to_owned(),
        };

        assert_eq!(
            remote_argv(
                &found("com.microsoft.VSCode", "/Applications/Code.app"),
                &remote
            )
            .unwrap(),
            [
                "/Applications/Code.app/Contents/Resources/app/bin/code",
                "--folder-uri",
                "vscode-remote://ssh-remote+box/srv/app"
            ]
        );
        assert_eq!(
            remote_argv(&found("dev.zed.Zed", "/Applications/Zed.app"), &remote).unwrap(),
            [OPEN, "zed://ssh/box/srv/app"]
        );
    }
}
