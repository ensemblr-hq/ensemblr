//! Finding `claude` the way the user's login shell would.
//!
//! A daemon started by a systemd user unit or a launchd agent gets a
//! minimal `PATH`, so a plain lookup misses Nix profiles, `~/.local/bin`
//! and npm prefixes. The login shell knows the user's real `PATH`; ask it,
//! and fall back to where the installers put `claude` when it won't say.

use std::env;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::time;

use crate::cli::Cli;
use crate::error::LocateError;

/// The binary's name.
const PROGRAM: &str = "claude";

/// Brackets the `PATH` in the login shell's output, which can also carry a
/// greeting or terminal escapes from the user's startup files.
const MARKER: &str = "__CONCIERGE_LOGIN_PATH__";

/// How long the login shell gets. Interactive startup files can be slow.
const SHELL_TIMEOUT: Duration = Duration::from_secs(10);

/// The shell to ask when `SHELL` isn't set, as for some launchd agents.
#[cfg(target_os = "macos")]
const DEFAULT_SHELL: &str = "/bin/zsh";
#[cfg(target_os = "linux")]
const DEFAULT_SHELL: &str = "/bin/sh";

pub(crate) async fn locate() -> Result<Cli, LocateError> {
    let shell = env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_SHELL), PathBuf::from);
    let login_path = login_shell_path(&shell).await;
    let process_path = env::var_os("PATH");
    let fallbacks = fallback_directories(
        env::var_os("HOME").as_deref().map(Path::new),
        env::var_os("USER").as_deref(),
    );

    let mut searched: Vec<PathBuf> = Vec::new();
    let listed = [login_path.as_deref(), process_path.as_deref()];
    for directory in listed
        .into_iter()
        .flatten()
        .flat_map(env::split_paths)
        .chain(fallbacks.iter().cloned())
    {
        if directory.is_absolute() && !searched.contains(&directory) {
            searched.push(directory);
        }
    }

    let Some(program) = find_executable(PROGRAM, &searched).await else {
        return Err(LocateError::NotFound { searched });
    };
    tracing::debug!(program = %program.display(), "found claude");
    // No login shell PATH: give the processes everything searched instead.
    let path = login_path
        .or_else(|| env::join_paths(&searched).ok())
        .map(|path| with_directory_of(&program, path));
    Ok(Cli::with_path(program, path))
}

/// `path` with the directory `program` is in at the front, unless it's on
/// it already, so what's installed beside `claude` (an npm install's
/// `node`, say) resolves for it too.
fn with_directory_of(program: &Path, path: OsString) -> OsString {
    let Some(directory) = program.parent() else {
        return path;
    };
    if env::split_paths(&path).any(|entry| entry == directory) {
        return path;
    }
    let entries = std::iter::once(directory.to_owned()).chain(env::split_paths(&path));
    env::join_paths(entries).unwrap_or(path)
}

/// The `PATH` the user's login shell sets up, or `None` if it won't say in
/// time. Runs it interactive as well, because zsh and bash users often set
/// `PATH` in `.zshrc` or `.bashrc`.
pub(crate) async fn login_shell_path(shell: &Path) -> Option<OsString> {
    let script = format!("echo {MARKER}; printenv PATH; echo {MARKER}");
    let mut command = Command::new(shell);
    command
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    match time::timeout(SHELL_TIMEOUT, command.output()).await {
        Ok(Ok(output)) => {
            let path = between_markers(&output.stdout);
            if path.is_none() {
                tracing::warn!(shell = %shell.display(), "the login shell didn't print its PATH");
            }
            path
        }
        Ok(Err(error)) => {
            tracing::warn!(%error, shell = %shell.display(), "couldn't run the login shell");
            None
        }
        Err(_) => {
            tracing::warn!(shell = %shell.display(), "the login shell took too long to start");
            None
        }
    }
}

fn between_markers(stdout: &[u8]) -> Option<OsString> {
    let marker = MARKER.as_bytes();
    let start = find(stdout, marker)? + marker.len();
    let rest = stdout.get(start..)?;
    let end = find(rest, marker)?;
    let path = rest.get(..end)?.trim_ascii();
    (!path.is_empty()).then(|| OsStr::from_bytes(path).to_os_string())
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Where Claude Code's installers, Nix and the usual package managers put
/// `claude`, for when the login shell's `PATH` doesn't have it.
pub(crate) fn fallback_directories(home: Option<&Path>, user: Option<&OsStr>) -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(home) = home {
        directories.extend(
            [
                ".local/bin",
                ".claude/local",
                ".nix-profile/bin",
                ".local/state/nix/profile/bin",
                ".npm-global/bin",
                ".bun/bin",
                ".volta/bin",
            ]
            .map(|directory| home.join(directory)),
        );
    }
    if let Some(user) = user {
        directories.push(Path::new("/etc/profiles/per-user").join(user).join("bin"));
    }
    directories.extend(
        [
            "/run/current-system/sw/bin",
            "/nix/var/nix/profiles/default/bin",
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/usr/bin",
        ]
        .map(PathBuf::from),
    );
    directories
}

/// The first executable `name` in `directories`.
pub(crate) async fn find_executable(name: &str, directories: &[PathBuf]) -> Option<PathBuf> {
    for directory in directories {
        let candidate = directory.join(name);
        let executable = tokio::fs::metadata(&candidate)
            .await
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0);
        if executable {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::{
        between_markers, fallback_directories, find_executable, login_shell_path, with_directory_of,
    };

    fn write_file(path: &Path, mode: u32) {
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn the_path_is_read_from_between_the_markers() {
        let stdout = b"Welcome back!\n\x1b]0;title\x07__CONCIERGE_LOGIN_PATH__\n/a/bin:/b/bin\n__CONCIERGE_LOGIN_PATH__\n";

        assert_eq!(
            between_markers(stdout).as_deref(),
            Some(OsStr::new("/a/bin:/b/bin"))
        );
    }

    #[test]
    fn output_without_both_markers_or_with_an_empty_path_gives_nothing() {
        for stdout in [
            b"".as_slice(),
            b"/a/bin\n",
            b"__CONCIERGE_LOGIN_PATH__\n/a/bin\n",
            b"__CONCIERGE_LOGIN_PATH__\n\n__CONCIERGE_LOGIN_PATH__\n",
        ] {
            assert_eq!(between_markers(stdout), None);
        }
    }

    #[test]
    fn claudes_own_directory_goes_on_the_path_its_processes_get() {
        let program = Path::new("/home/user/.npm-global/bin/claude");

        assert_eq!(
            with_directory_of(program, "/usr/bin:/bin".into()),
            "/home/user/.npm-global/bin:/usr/bin:/bin"
        );
        assert_eq!(
            with_directory_of(program, "/usr/bin:/home/user/.npm-global/bin".into()),
            "/usr/bin:/home/user/.npm-global/bin"
        );
    }

    #[test]
    fn the_fallbacks_cover_the_installers_nix_and_package_managers() {
        let directories =
            fallback_directories(Some(Path::new("/home/user")), Some(OsStr::new("user")));

        for expected in [
            "/home/user/.local/bin",
            "/home/user/.nix-profile/bin",
            "/home/user/.npm-global/bin",
            "/etc/profiles/per-user/user/bin",
            "/run/current-system/sw/bin",
            "/nix/var/nix/profiles/default/bin",
            "/opt/homebrew/bin",
        ] {
            assert!(directories.contains(&PathBuf::from(expected)), "{expected}");
        }
    }

    #[tokio::test]
    async fn the_first_executable_found_wins_and_plain_files_are_skipped() {
        let root = tempfile::tempdir().unwrap();
        let [plain, first, second] =
            ["plain", "first", "second"].map(|name| root.path().join(name));
        for directory in [&plain, &first, &second] {
            fs::create_dir(directory).unwrap();
        }
        write_file(&plain.join("claude"), 0o644);
        write_file(&first.join("claude"), 0o755);
        write_file(&second.join("claude"), 0o755);
        fs::create_dir(root.path().join("claude")).unwrap();

        let directories = [root.path().to_owned(), plain, first.clone(), second];

        assert_eq!(
            find_executable("claude", &directories).await,
            Some(first.join("claude"))
        );
        assert_eq!(find_executable("missing", &directories).await, None);
    }

    #[tokio::test]
    async fn a_login_shell_reports_its_path() {
        let path = login_shell_path(Path::new("/bin/sh")).await.unwrap();

        assert!(!path.is_empty());
    }

    #[tokio::test]
    async fn a_shell_that_cannot_run_reports_nothing() {
        assert_eq!(
            login_shell_path(Path::new("/nonexistent/shell")).await,
            None
        );
    }
}
