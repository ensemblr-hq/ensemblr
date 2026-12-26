//! Finding a Harness's program the way the user's login shell would.
//!
//! A daemon started by a systemd user unit or a launchd agent gets a
//! minimal environment, so a plain lookup misses Nix profiles,
//! `~/.local/bin` and npm prefixes, and the program itself misses what the
//! user exports in their startup files: an API key, a cloud provider's
//! credentials, a proxy. The login shell knows all of it; ask it for its
//! whole environment, and fall back to its `PATH` alone, then to where the
//! installers put the program, when it won't say.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::time;
use uuid::Uuid;

use crate::error::LocateError;

/// The variable the binary is looked up on.
const PATH: &str = "PATH";

/// Brackets the `PATH` in the login shell's output, which can also carry a
/// greeting or terminal escapes from the user's startup files.
const MARKER: &str = "__CONCIERGE_LOGIN_PATH__";

/// Starts the markers before and after the environment dump. A random part
/// follows, so nothing in the dump can pass for them.
const ENVIRONMENT_MARKER: &str = "__CONCIERGE_ENV_";

/// Variables that describe the shell's own state, not the user's setup.
const SHELL_ONLY: [&[u8]; 4] = [b"PWD", b"OLDPWD", b"SHLVL", b"_"];

/// How long the login shell gets. Interactive startup files can be slow.
const SHELL_TIMEOUT: Duration = Duration::from_secs(10);

/// The shell to ask when `SHELL` isn't set, as for some launchd agents.
#[cfg(target_os = "macos")]
const DEFAULT_SHELL: &str = "/bin/zsh";
#[cfg(target_os = "linux")]
const DEFAULT_SHELL: &str = "/bin/sh";

/// A program found the way the user's login shell would find it, and the
/// environment its processes run with: the login shell's, with the
/// program's own directory on its `PATH`.
///
/// The variables can be secrets, so `Debug` prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Located {
    /// The program.
    pub program: PathBuf,
    /// The variables its processes get on top of this process's own.
    pub environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Located {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Located")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

/// Finds the program `name` the way the user's login shell would: on the
/// login shell's `PATH`, then this process's, then where installers, Nix
/// and the usual package managers put programs.
///
/// # Errors
///
/// [`LocateError::NotFound`] when none of those has an executable `name`.
pub async fn locate_program(name: &str) -> Result<Located, LocateError> {
    let environment = user_login_environment().await;
    tracing::debug!(
        variables = environment.len(),
        "read the login shell's environment"
    );
    let login_path = environment
        .iter()
        .find_map(|(name, value)| (name == PATH).then(|| value.clone()));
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

    let Some(program) = find_executable(name, &searched).await else {
        return Err(LocateError::NotFound {
            program: name.to_owned(),
            searched,
        });
    };
    tracing::debug!(program = %program.display(), "found {name}");
    // No login shell PATH: give the processes everything searched instead.
    let home = env::var_os("HOME");
    let path = login_path
        .or_else(|| env::join_paths(&searched).ok())
        .map(|path| with_directory_of(&program, path))
        .map(|path| match home.as_deref() {
            Some(home) => with_local_bin(&path, Path::new(home)),
            None => path,
        });
    Ok(Located {
        program,
        environment: with_path(environment, path),
    })
}

/// Where the program `name` is, looking only at this process's `PATH` and
/// where the installers put it, without starting the login shell: cheap
/// enough to repeat every few seconds, and blind to a program that only the
/// login shell's `PATH` has.
pub async fn find_quickly(name: &str) -> Option<PathBuf> {
    let directories: Vec<PathBuf> = env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .chain(fallback_directories(
            env::var_os("HOME").as_deref().map(Path::new),
            env::var_os("USER").as_deref(),
        ))
        .filter(|directory| directory.is_absolute())
        .collect();
    find_executable(name, &directories).await
}

/// `path` with the directories where installers, Nix and the usual package
/// managers put programs after it, each once, and no empty entry: a
/// launchd agent's `PATH`, `/usr/bin:/bin:/usr/sbin:/sbin`, has neither
/// Homebrew's nor Nix's, so the programs a daemon runs by name, such as
/// `gh`, would go unfound. Nothing already on `path` is shadowed.
#[must_use]
pub fn with_install_directories(path: &OsStr) -> OsString {
    let fallbacks = fallback_directories(
        env::var_os("HOME").as_deref().map(Path::new),
        env::var_os("USER").as_deref(),
    );
    appended(path, &fallbacks)
}

/// `path` with `home`'s `~/.local/bin` last, unless it is on it already:
/// where Claude Code's and `gh`'s Installs put their programs (ADR 0199), so
/// what runs under the daemon finds them whether or not the user's shell
/// startup files list the directory. The user's own entries stay first.
#[must_use]
pub fn with_local_bin(path: &OsStr, home: &Path) -> OsString {
    appended(path, &[home.join(".local/bin")])
}

/// `path`'s entries but the empty ones, then each of `more` it lacks.
fn appended(path: &OsStr, more: &[PathBuf]) -> OsString {
    let first: Vec<PathBuf> = env::split_paths(path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .collect();
    let added = more.iter().filter(|directory| !first.contains(directory));
    env::join_paths(first.iter().chain(added)).unwrap_or_else(|_| path.to_owned())
}

/// The environment the user's login shell, `SHELL`'s, sets up, as
/// [`locate_program`] reads it: the whole of it, else its `PATH` alone,
/// else nothing when the shell won't say in time. The values can be
/// secrets.
pub async fn user_login_environment() -> Vec<(OsString, OsString)> {
    let shell = env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_SHELL), PathBuf::from);
    login_environment(&shell, SHELL_TIMEOUT).await
}

/// The login shell's environment, or its `PATH` alone when it ran but
/// printed no environment: `env -0` may be missing. A shell that couldn't
/// run or took too long isn't asked a second time; that would only double
/// the wait.
async fn login_environment(shell: &Path, limit: Duration) -> Vec<(OsString, OsString)> {
    match login_shell_environment(shell, limit).await {
        Some(environment) if environment.is_empty() => login_shell_path(shell, limit)
            .await
            .map(|path| vec![(OsString::from(PATH), path)])
            .unwrap_or_default(),
        Some(environment) => environment,
        None => Vec::new(),
    }
}

/// `environment` with its `PATH` replaced by `path`, if there is one.
fn with_path(
    environment: Vec<(OsString, OsString)>,
    path: Option<OsString>,
) -> Vec<(OsString, OsString)> {
    let replaced = path.is_some();
    environment
        .into_iter()
        .filter(|(name, _)| !replaced || name != PATH)
        .chain(path.map(|path| (OsString::from(PATH), path)))
        .collect()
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

/// Runs `script` in the user's login shell, in `cwd` if given, and returns
/// what it printed, or `None` if the shell can't run or doesn't finish
/// within `limit`, when its whole process group is killed. Runs it
/// interactive as well, because zsh and bash users often set `PATH`, and
/// more, in `.zshrc` or `.bashrc`. No inherited `ENSEMBLR_*` variable and
/// none of the AppImage runtime's reaches it, so none is in what it prints
/// unless a startup file sets it. On a timeout the whole group is killed, so
/// what its startup files started goes with it.
///
/// # Arguments
///
/// * `shell` - the login shell.
/// * `cwd` - the folder to run it in, if any.
/// * `script` - what it runs.
/// * `markers` - what the script prints before and after the part that is
///   wanted; output is read until both are there.
/// * `limit` - how long it may take.
/// * `extra` - variables set in its environment after the inherited ones are
///   cleared.
///
/// # Returns
///
/// What the script printed, or `None` when the shell can't run or isn't done
/// in time.
async fn run_login_shell(
    shell: &Path,
    cwd: Option<&Path>,
    script: &str,
    markers: (&str, &str),
    limit: Duration,
    extra: &[(OsString, OsString)],
) -> Option<Vec<u8>> {
    let mut command = Command::new(shell);
    command
        .args(["-l", "-i", "-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .kill_on_drop(true);
    crate::without_inherited_ensemblr(&mut command);
    ensemblr_base::appimage::scrub(command.as_std_mut());
    command.envs(extra.iter().map(|(name, value)| (name, value)));
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, shell = %shell.display(), "couldn't run the login shell");
            return None;
        }
    };
    let group = child.id().and_then(|pid| i32::try_from(pid).ok());
    match time::timeout(limit, printed_between(&mut child, markers)).await {
        Ok(Ok(printed)) => Some(printed),
        Ok(Err(error)) => {
            tracing::warn!(%error, shell = %shell.display(), "couldn't run the login shell");
            None
        }
        Err(_) => {
            if let Some(group) = group.and_then(rustix::process::Pid::from_raw) {
                let _gone =
                    rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            }
            tracing::warn!(shell = %shell.display(), "the login shell took too long to start");
            None
        }
    }
}

/// What `child` printed, read until it holds both markers or the output
/// ends, once `child` has exited.
///
/// The end of the output can't be waited for: a process a startup file left
/// running holds the pipe open long after the shell is gone. What comes after
/// the markers is still drained until the shell exits, so a logout script
/// that writes more than the pipe holds can't block it.
///
/// # Arguments
///
/// * `child` - the shell, its stdout piped.
/// * `markers` - what comes before and after the wanted part.
///
/// # Returns
///
/// Everything read.
///
/// # Errors
///
/// When the output can't be read or the shell can't be waited for.
async fn printed_between(child: &mut Child, (start, end): (&str, &str)) -> io::Result<Vec<u8>> {
    let mut printed = Vec::new();
    let Some(mut stdout) = child.stdout.take() else {
        child.wait().await?;
        return Ok(printed);
    };
    while between_markers(&printed, start, end).is_none() {
        if stdout.read_buf(&mut printed).await? == 0 {
            break;
        }
    }
    let mut rest = tokio::io::sink();
    tokio::select! {
        status = child.wait() => status?,
        _drained = tokio::io::copy(&mut stdout, &mut rest) => child.wait().await?,
    };
    Ok(printed)
}

/// The whole environment the user's login shell sets up, without the
/// variables that only describe the shell itself. Empty if the shell ran
/// but didn't print it, and `None` if the shell couldn't run or took
/// longer than `limit`.
///
/// The values can be secrets. Nothing here logs them. The dump sits between
/// two markers, not one: dash sets `_` to the last argument of the command
/// before, so the dump itself holds `_=<start marker>`.
///
/// # Arguments
///
/// * `shell` - the login shell.
/// * `limit` - how long it may take.
///
/// # Returns
///
/// The environment, empty when the shell printed none, or `None` when it
/// couldn't run or took too long.
async fn login_shell_environment(
    shell: &Path,
    limit: Duration,
) -> Option<Vec<(OsString, OsString)>> {
    let id = Uuid::new_v4().simple();
    let start = format!("{ENVIRONMENT_MARKER}{id}_START__");
    let end = format!("{ENVIRONMENT_MARKER}{id}_END__");
    let script = format!("echo {start}; env -0; echo {end}");
    let stdout = run_login_shell(shell, None, &script, (&start, &end), limit, &[]).await?;
    let environment = between_markers(&stdout, &start, &end)
        .map(parse_environment)
        .unwrap_or_default();
    if environment.is_empty() {
        tracing::warn!(shell = %shell.display(), "the login shell didn't print its environment");
    }
    Some(environment)
}

/// The `PATH` the user's login shell sets up, or `None` if it won't say
/// within `limit`. The fallback for when [`login_shell_environment`] gets
/// nothing.
async fn login_shell_path(shell: &Path, limit: Duration) -> Option<OsString> {
    shell_path(shell, None, limit, &[]).await
}

/// The `PATH` the user's login shell sets up in `cwd`, where `.nvmrc`,
/// `mise.toml` and the like can change it, or `None` if it won't say
/// within `limit`: what Ensemblr's terminals run scripts with. Nothing it
/// prints but the `PATH` is kept.
pub async fn login_path(shell: &Path, cwd: &Path, limit: Duration) -> Option<OsString> {
    login_path_with(shell, cwd, limit, &[]).await
}

/// [`login_path`] with `extra` set in the shell's environment, after the
/// inherited `ENSEMBLR_*` variables are removed: what an automation's
/// `PATH` probe carries so a startup file's `ensemblr` call is marked as the
/// agent's it is.
///
/// # Arguments
///
/// * `shell` - the login shell.
/// * `cwd` - the folder to ask in.
/// * `limit` - how long the shell gets.
/// * `extra` - the variables to set in its environment.
///
/// # Returns
///
/// The `PATH` it prints, or `None` if it won't say within `limit`.
pub async fn login_path_with(
    shell: &Path,
    cwd: &Path,
    limit: Duration,
    extra: &[(OsString, OsString)],
) -> Option<OsString> {
    shell_path(shell, Some(cwd), limit, extra).await
}

/// Runs the login shell for its `PATH`.
///
/// # Arguments
///
/// * `shell` - the login shell.
/// * `cwd` - the folder to start it in, if any.
/// * `limit` - how long it gets.
/// * `extra` - variables set in its environment.
///
/// # Returns
///
/// The `PATH` it printed, or `None`.
async fn shell_path(
    shell: &Path,
    cwd: Option<&Path>,
    limit: Duration,
    extra: &[(OsString, OsString)],
) -> Option<OsString> {
    let script = format!("echo {MARKER}; printenv PATH; echo {MARKER}");
    let stdout = run_login_shell(shell, cwd, &script, (MARKER, MARKER), limit, extra).await?;
    let path = between_markers(&stdout, MARKER, MARKER)
        .map(<[u8]>::trim_ascii)
        .filter(|path| !path.is_empty())
        .map(|path| OsStr::from_bytes(path).to_os_string());
    if path.is_none() {
        tracing::warn!(shell = %shell.display(), "the login shell didn't print its PATH");
    }
    path
}

/// What `stdout` has between the first `start` and the first `end` after
/// it.
fn between_markers<'a>(stdout: &'a [u8], start: &str, end: &str) -> Option<&'a [u8]> {
    let start = start.as_bytes();
    let from = find(stdout, start)? + start.len();
    let rest = stdout.get(from..)?;
    let to = find(rest, end.as_bytes())?;
    rest.get(..to)
}

/// Reads the NUL-separated `NAME=value` entries of an `env -0` dump,
/// skipping the shell-only variables and anything that isn't an entry.
/// Bytes, not text: nothing says the environment is UTF-8.
fn parse_environment(dump: &[u8]) -> Vec<(OsString, OsString)> {
    let dump = dump.strip_prefix(b"\n").unwrap_or(dump);
    dump.split(|byte| *byte == 0)
        .filter_map(|entry| {
            let equals = entry.iter().position(|byte| *byte == b'=')?;
            let name = entry.get(..equals)?;
            let value = entry.get(equals + 1..)?;
            if name.is_empty() || SHELL_ONLY.contains(&name) {
                return None;
            }
            Some((
                OsStr::from_bytes(name).to_os_string(),
                OsStr::from_bytes(value).to_os_string(),
            ))
        })
        .collect()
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
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::{
        MARKER, SHELL_TIMEOUT, appended, between_markers, fallback_directories, find_executable,
        login_environment, login_path, login_path_with, login_shell_environment, login_shell_path,
        parse_environment, with_directory_of, with_local_bin, with_path,
    };

    const START_MARKER: &str = "__CONCIERGE_ENV_test_START__";
    const END_MARKER: &str = "__CONCIERGE_ENV_test_END__";

    #[test]
    fn a_launchd_path_gains_homebrew_and_nix_after_its_own_entries() {
        let installs = fallback_directories(
            Some(Path::new("/Users/someone")),
            Some(OsStr::new("someone")),
        );

        let path = appended(OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin"), &installs);

        let entries: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(
            entries.get(..4),
            Some(&["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from)[..])
        );
        assert!(entries.contains(&PathBuf::from("/opt/homebrew/bin")));
        assert!(entries.contains(&PathBuf::from("/etc/profiles/per-user/someone/bin")));
        assert_eq!(
            entries
                .iter()
                .filter(|entry| **entry == Path::new("/usr/bin"))
                .count(),
            1,
            "a directory already on the PATH isn't added again"
        );
    }

    #[test]
    fn local_bin_goes_last_and_only_once() {
        let home = Path::new("/home/user");

        let added = with_local_bin(OsStr::new("/usr/bin:/opt/bin"), home);
        let again = with_local_bin(&added, home);

        assert_eq!(
            added,
            OsString::from("/usr/bin:/opt/bin:/home/user/.local/bin")
        );
        assert_eq!(again, added);
        let first = with_local_bin(OsStr::new("/home/user/.local/bin:/usr/bin"), home);
        assert_eq!(first, OsString::from("/home/user/.local/bin:/usr/bin"));
    }

    #[test]
    fn an_empty_path_gains_no_entry_for_the_current_directory() {
        let path = appended(OsStr::new(""), &[PathBuf::from("/opt/homebrew/bin")]);

        assert_eq!(path, OsStr::new("/opt/homebrew/bin"));
    }

    fn write_file(path: &Path, mode: u32) {
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// An executable shell script at `path` that runs `body`.
    fn write_script(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn entry(name: &str, value: &str) -> (OsString, OsString) {
        (name.into(), value.into())
    }

    fn value_of<'a>(environment: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsString> {
        environment
            .iter()
            .find_map(|(entry, value)| (entry == name).then_some(value))
    }

    #[test]
    fn the_path_is_read_from_between_the_markers() {
        let stdout = b"Welcome back!\n\x1b]0;title\x07__CONCIERGE_LOGIN_PATH__\n/a/bin:/b/bin\n__CONCIERGE_LOGIN_PATH__\n";

        assert_eq!(
            between_markers(stdout, MARKER, MARKER).map(<[u8]>::trim_ascii),
            Some(b"/a/bin:/b/bin".as_slice())
        );
    }

    #[test]
    fn output_without_both_markers_gives_nothing() {
        for stdout in [
            b"".as_slice(),
            b"/a/bin\n",
            b"__CONCIERGE_LOGIN_PATH__\n/a/bin\n",
        ] {
            assert_eq!(between_markers(stdout, MARKER, MARKER), None);
        }
    }

    #[test]
    fn the_environment_is_read_from_between_the_markers() {
        let stdout = b"Welcome back!\n\x1b]0;title\x07__CONCIERGE_ENV_test_START__\nPATH=/a/bin:/b/bin\0OPTIONS=a=b\0NOTE=first\nsecond\0EMPTY=\0__CONCIERGE_ENV_test_END__\n";

        let dump = between_markers(stdout, START_MARKER, END_MARKER).unwrap();

        assert_eq!(
            parse_environment(dump),
            [
                entry("PATH", "/a/bin:/b/bin"),
                entry("OPTIONS", "a=b"),
                entry("NOTE", "first\nsecond"),
                entry("EMPTY", ""),
            ]
        );
    }

    #[test]
    fn a_dump_that_holds_the_start_marker_is_read_to_the_end() {
        // What dash writes: `_` is the last argument of the `echo` before.
        let stdout =
            b"__CONCIERGE_ENV_test_START__\nA=1\0_=__CONCIERGE_ENV_test_START__\0PATH=/bin\0__CONCIERGE_ENV_test_END__\n";

        let dump = between_markers(stdout, START_MARKER, END_MARKER).unwrap();

        assert_eq!(
            parse_environment(dump),
            [entry("A", "1"), entry("PATH", "/bin")]
        );
    }

    #[test]
    fn values_that_are_not_utf8_survive() {
        let environment = parse_environment(b"\nODD=\xff\xfe\0");

        assert_eq!(
            environment,
            [("ODD".into(), OsStr::from_bytes(b"\xff\xfe").to_os_string())]
        );
    }

    #[test]
    fn variables_that_only_describe_the_shell_are_dropped() {
        let environment =
            parse_environment(b"\nPWD=/x\0OLDPWD=/y\0SHLVL=2\0_=/usr/bin/env\0HOME=/home/user\0");

        assert_eq!(environment, [entry("HOME", "/home/user")]);
    }

    #[test]
    fn malformed_entries_are_skipped() {
        let environment = parse_environment(b"\nNOEQUALS\0=orphan\0\0\0KEPT=yes\0");

        assert_eq!(environment, [entry("KEPT", "yes")]);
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
    fn the_path_the_processes_get_replaces_the_one_captured() {
        let environment = vec![entry("PATH", "/old"), entry("HOME", "/home/user")];

        let replaced = with_path(environment.clone(), Some("/new".into()));

        assert_eq!(value_of(&replaced, "PATH").unwrap(), "/new");
        assert_eq!(value_of(&replaced, "HOME").unwrap(), "/home/user");
        assert_eq!(replaced.len(), 2);
        assert_eq!(with_path(environment.clone(), None), environment);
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
        let path = login_shell_path(Path::new("/bin/sh"), SHELL_TIMEOUT)
            .await
            .unwrap();

        assert!(!path.is_empty());
    }

    #[tokio::test]
    async fn a_login_shell_reports_its_environment() {
        let environment = login_shell_environment(Path::new("/bin/sh"), SHELL_TIMEOUT)
            .await
            .unwrap();

        // Names only: values can be secrets, even in CI.
        let names: Vec<_> = environment
            .iter()
            .map(|(name, _)| name.to_string_lossy())
            .collect();
        assert!(
            value_of(&environment, "PATH").is_some_and(|path| !path.is_empty()),
            "no PATH among {names:?}"
        );
        assert!(
            value_of(&environment, "HOME").is_some(),
            "no HOME among {names:?}"
        );
    }

    #[tokio::test]
    async fn what_the_startup_files_export_is_in_the_environment() {
        let root = tempfile::tempdir().unwrap();
        let shell = root.path().join("shell");
        write_script(
            &shell,
            "export CONCIERGE_TEST_SECRET=from-startup-files\nexec /bin/sh \"$@\"\n",
        );

        let environment = login_environment(&shell, SHELL_TIMEOUT).await;

        assert_eq!(
            value_of(&environment, "CONCIERGE_TEST_SECRET").unwrap(),
            "from-startup-files"
        );
    }

    #[tokio::test]
    async fn a_shell_that_cannot_run_reports_nothing() {
        let shell = Path::new("/nonexistent/shell");

        assert_eq!(login_shell_path(shell, SHELL_TIMEOUT).await, None);
        assert_eq!(login_shell_environment(shell, SHELL_TIMEOUT).await, None);
        assert_eq!(login_environment(shell, SHELL_TIMEOUT).await, []);
    }

    #[tokio::test]
    async fn a_process_left_holding_the_output_does_not_lose_the_environment() {
        let root = tempfile::tempdir().unwrap();
        let shell = root.path().join("shell");
        let left = root.path().join("left");
        write_script(
            &shell,
            &format!(
                "sleep 30 &\necho $! > '{}'\nexec /bin/sh \"$@\"\n",
                left.display()
            ),
        );

        let environment = login_environment(&shell, SHELL_TIMEOUT).await;

        let pid = fs::read_to_string(&left)
            .ok()
            .and_then(|pid| pid.trim().parse().ok())
            .and_then(rustix::process::Pid::from_raw)
            .unwrap();
        let _gone = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        assert!(value_of(&environment, "PATH").is_some_and(|path| !path.is_empty()));
    }

    #[tokio::test]
    async fn a_logout_script_that_writes_a_lot_does_not_lose_the_environment() {
        let root = tempfile::tempdir().unwrap();
        let shell = root.path().join("shell");
        write_script(
            &shell,
            "trap 'head -c 1000000 /dev/zero' EXIT\neval \"$4\"\n",
        );

        let environment = login_environment(&shell, SHELL_TIMEOUT).await;

        assert!(value_of(&environment, "PATH").is_some_and(|path| !path.is_empty()));
    }

    /// A fake login shell in `root` that runs `body`, and counts how often
    /// it was started.
    struct CountingShell {
        path: PathBuf,
        runs: PathBuf,
    }

    impl CountingShell {
        fn new(root: &Path, body: &str) -> Self {
            let path = root.join("shell");
            let runs = root.join("runs");
            write_script(
                &path,
                &format!("echo run >> '{}'\n{body}\n", runs.display()),
            );
            Self { path, runs }
        }

        /// How often the shell got as far as counting itself. A busy machine
        /// can kill it under a short timeout before it does.
        fn runs(&self) -> usize {
            fs::read_to_string(&self.runs).map_or(0, |runs| runs.lines().count())
        }
    }

    #[tokio::test]
    async fn a_shell_that_takes_too_long_is_not_asked_again() {
        let root = tempfile::tempdir().unwrap();
        let shell = CountingShell::new(root.path(), "exec sleep 30");

        let environment = login_environment(&shell.path, Duration::from_millis(500)).await;

        assert_eq!(environment, []);
        // Never twice: one shell that ran out of time is enough.
        assert!(shell.runs() <= 1, "asked {} times", shell.runs());
    }

    #[tokio::test]
    async fn a_login_path_is_asked_for_in_the_folder_given() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("worktree");
        fs::create_dir(&folder).unwrap();
        let shell = CountingShell::new(
            root.path(),
            &format!("printf '%s\\n' {MARKER} \"$PWD/bin\" {MARKER}"),
        );

        let path = login_path(&shell.path, &folder, SHELL_TIMEOUT).await;

        let expected = folder.canonicalize().unwrap().join("bin");
        assert_eq!(path.as_deref(), Some(expected.as_os_str()));
        assert_eq!(shell.runs(), 1);
    }

    #[tokio::test]
    async fn a_login_path_probe_carries_the_variables_it_is_given_and_no_inherited_mark() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("worktree");
        fs::create_dir(&folder).unwrap();
        let shell = CountingShell::new(
            root.path(),
            &format!("printf '%s\\n' {MARKER} \"${{ENSEMBLR_AGENT:-none}}\" {MARKER}"),
        );
        let mark = [(
            OsString::from("ENSEMBLR_AGENT"),
            OsString::from("automation:p/a@sock"),
        )];

        let marked = login_path_with(&shell.path, &folder, SHELL_TIMEOUT, &mark).await;
        let plain = login_path(&shell.path, &folder, SHELL_TIMEOUT).await;

        assert_eq!(marked.as_deref(), Some(OsStr::new("automation:p/a@sock")));
        assert_eq!(plain.as_deref(), Some(OsStr::new("none")));
    }

    #[tokio::test]
    async fn a_shell_that_prints_no_environment_is_asked_for_its_path() {
        let root = tempfile::tempdir().unwrap();
        // It loses the environment dump, as when `env -0` is missing, and
        // answers the `PATH` probe.
        let shell = CountingShell::new(
            root.path(),
            "case \"$*\" in *printenv*) exec /bin/sh \"$@\" ;; esac",
        );

        let environment = login_environment(&shell.path, SHELL_TIMEOUT).await;

        assert_eq!(shell.runs(), 2);
        assert!(value_of(&environment, "PATH").is_some_and(|path| !path.is_empty()));
        assert_eq!(environment.len(), 1);
    }
}
