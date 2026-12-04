//! Detection of a live legacy Electron process without trusting its lock.

#[cfg(target_os = "linux")]
use std::ffi::OsString;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStringExt as _;
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

/// Whether a live 0.2 process uses this legacy Linux config directory.
#[cfg(target_os = "linux")]
pub(super) fn legacy(config_dir: &Path) -> bool {
    let electron = config_dir.join("electron");
    singleton_pid(&electron.join("SingletonLock")).is_some_and(singleton_running)
        || proc_has_legacy(&electron)
}

/// Whether Launch Services sees a live 0.2 app in this macOS login session.
/// Packaged Canary and Dev can use the same files as Release. The legacy
/// config path is only needed by the Linux probe.
#[cfg(target_os = "macos")]
pub(super) fn legacy(_config_dir: &Path) -> bool {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::ns_string;

    [
        ns_string!("dev.ensemblr.app"),
        ns_string!("dev.ensemblr.app.canary"),
        ns_string!("dev.ensemblr.app.dev"),
    ]
    .into_iter()
    .any(|bundle| {
        NSRunningApplication::runningApplicationsWithBundleIdentifier(bundle)
            .to_vec()
            .into_iter()
            .any(|app| {
                let executable = app
                    .executableURL()
                    .and_then(|url| url.lastPathComponent())
                    .map(|name| name.to_string());
                let bundle = app
                    .bundleURL()
                    .and_then(|url| url.path())
                    .map(|path| path.to_string());
                !app.isTerminated()
                    && legacy_application(executable.as_deref(), bundle.as_deref().map(Path::new))
            })
    })
}

/// Says whether a live app with executable `name` and optional `bundle`
/// could be Electron. The shared desktop executable name needs the Rust
/// bundle's daemon and CLI, and Electron's framework must be absent.
#[cfg(target_os = "macos")]
fn legacy_application(name: Option<&str>, bundle: Option<&Path>) -> bool {
    match name {
        Some("ensemblr-app" | "ensemblr-daemon") => false,
        Some("Ensemblr") => !bundle.is_some_and(|bundle| {
            bundle.join("Contents/MacOS/ensemblr-daemon").is_file()
                && bundle.join("Contents/MacOS/ensemblr-cli").is_file()
                && matches!(
                    bundle
                        .join("Contents/Frameworks/Electron Framework.framework")
                        .symlink_metadata(),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound
                )
        }),
        _ => true,
    }
}

#[cfg(all(test, target_os = "macos"))]
mod macos_tests {
    use std::fs;

    /// Old Rust executables are recognized even without bundle evidence.
    #[test]
    fn older_rust_bundles_do_not_block_cutover() {
        assert!(!super::legacy_application(Some("ensemblr-app"), None));
        assert!(!super::legacy_application(Some("ensemblr-daemon"), None));
    }

    /// The shared desktop executable name needs positive evidence of a Rust bundle.
    #[test]
    fn an_ensemblr_executable_needs_the_rust_bundle_layout() {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("Ensemblr.app");
        let macos = bundle.join("Contents/MacOS");
        fs::create_dir_all(&macos).unwrap();
        assert!(super::legacy_application(Some("Ensemblr"), Some(&bundle)));
        fs::write(macos.join("ensemblr-daemon"), "").unwrap();
        assert!(super::legacy_application(Some("Ensemblr"), Some(&bundle)));
        fs::write(macos.join("ensemblr-cli"), "").unwrap();
        assert!(!super::legacy_application(Some("Ensemblr"), Some(&bundle)));
        assert!(super::legacy_application(Some("Unknown"), Some(&bundle)));
        fs::create_dir_all(bundle.join("Contents/Frameworks/Electron Framework.framework"))
            .unwrap();
        assert!(super::legacy_application(Some("Ensemblr"), Some(&bundle)));
        assert!(super::legacy_application(Some("Ensemblr"), None));
        assert!(super::legacy_application(None, Some(&bundle)));
    }
}

/// Checks the executable for the live PID named by the Electron profile's
/// singleton lock. Unidentifiable owners still block cutover.
#[cfg(target_os = "linux")]
fn singleton_running(pid: u32) -> bool {
    if pid == std::process::id() {
        return false;
    }
    let process = Path::new("/proc").join(pid.to_string());
    match process.symlink_metadata() {
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        Ok(metadata) if metadata.uid() != rustix::process::getuid().as_raw() => false,
        Ok(_) => match fs::read_link(process.join("exe")) {
            Ok(exe)
                if exe.file_name().is_some_and(|name| {
                    matches!(name.to_str(), Some("ensemblr-app" | "ensemblr-daemon"))
                }) =>
            {
                false
            }
            Ok(exe) => exe
                .file_name()
                .and_then(|name| name.to_str())
                .is_none_or(|name| {
                    let name = name.to_ascii_lowercase();
                    name.starts_with("ensemblr") || name == "electron"
                }),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound || process.exists(),
        },
    }
}

#[cfg(target_os = "linux")]
fn singleton_pid(lock: &Path) -> Option<u32> {
    let target = fs::read_link(lock).ok()?;
    target.to_str()?.rsplit_once('-')?.1.parse::<u32>().ok()
}

#[cfg(target_os = "linux")]
fn proc_has_legacy(electron: &Path) -> bool {
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };
    processes.filter_map(Result::ok).any(|process| {
        process
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
            .is_some_and(|pid| process_is_legacy(pid, electron))
    })
}

#[cfg(target_os = "linux")]
fn process_is_legacy(pid: u32, electron: &Path) -> bool {
    let process = Path::new("/proc").join(pid.to_string());
    let Ok(metadata) = fs::symlink_metadata(&process) else {
        return false;
    };
    if metadata.uid() != rustix::process::getuid().as_raw() {
        return false;
    }
    let Ok(command) = fs::read(process.join("cmdline")) else {
        return false;
    };
    let arguments = command
        .split(|byte| *byte == 0)
        .filter(|argument| !argument.is_empty())
        .collect::<Vec<_>>();
    belongs_to_legacy(&arguments) && has_user_data_dir(&arguments, electron)
}

#[cfg(target_os = "linux")]
fn belongs_to_legacy(arguments: &[&[u8]]) -> bool {
    arguments.iter().any(|argument| {
        let lower = argument
            .iter()
            .map(u8::to_ascii_lowercase)
            .collect::<Vec<_>>();
        lower
            .windows(b"ensemblr".len())
            .any(|part| part == b"ensemblr")
            || lower
                .windows(b"electron".len())
                .any(|part| part == b"electron")
    })
}

#[cfg(target_os = "linux")]
fn has_user_data_dir(arguments: &[&[u8]], electron: &Path) -> bool {
    arguments.iter().enumerate().any(|(index, argument)| {
        argument
            .strip_prefix(b"--user-data-dir=")
            .is_some_and(|path| same_path(path, electron))
            || (*argument == b"--user-data-dir"
                && arguments
                    .get(index.saturating_add(1))
                    .is_some_and(|path| same_path(path, electron)))
    })
}

#[cfg(target_os = "linux")]
fn same_path(bytes: &[u8], expected: &Path) -> bool {
    let path = std::path::PathBuf::from(OsString::from_vec(bytes.to_vec()));
    path == expected
        || fs::canonicalize(&path)
            .ok()
            .zip(fs::canonicalize(expected).ok())
            .is_some_and(|(one, two)| one == two)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::symlink;

    #[test]
    fn user_data_dir_accepts_equals_split_and_canonical_aliases() {
        let temp = tempfile::tempdir().unwrap();
        let electron = temp.path().join("electron");
        std::fs::create_dir(&electron).unwrap();
        let alias = temp.path().join("alias");
        symlink(&electron, &alias).unwrap();
        let equals = [
            b"--user-data-dir=".as_slice(),
            electron.as_os_str().as_bytes(),
        ]
        .concat();

        assert!(super::has_user_data_dir(&[b"Ensemblr", &equals], &electron));
        assert!(super::has_user_data_dir(
            &[
                b"electron",
                b"--user-data-dir",
                alias.as_os_str().as_bytes()
            ],
            &electron
        ));
    }
}
