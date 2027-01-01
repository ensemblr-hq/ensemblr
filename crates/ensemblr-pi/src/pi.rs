//! The user's `pi` binary and what it says about itself.

use std::ffi::OsString;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use ensemblr_harness::{CliError, CliVersion, LocateError, Located, Wrapper, ask, wrapped_command};
use tokio::process::Command;

/// The binary's name.
const PROGRAM: &str = "pi";

/// The variable that moves Pi's home away from `~/.pi/agent`.
const HOME_VARIABLE: &str = "PI_CODING_AGENT_DIR";

/// Pi's home under the user's home when [`HOME_VARIABLE`] doesn't move it.
const DEFAULT_HOME: &str = ".pi/agent";

/// The oldest Pi release Concierge supports: the first it was checked
/// against.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(1, 3, 0);

/// The releases RPC mode was checked against: Pi 1.3 through 1.12. Move it
/// when the fixtures and the live smoke test move to a newer Pi.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(1, 12, u32::MAX);

/// The user's own `pi` CLI and the environment its processes run with:
/// the login shell's, as for `claude` and `codex`.
///
/// The variables can be secrets, such as a provider's API key, so `Debug`
/// prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Pi {
    program: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Pi {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Pi")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

impl Pi {
    /// Finds `pi` the way the user's login shell would, as
    /// `ensemblr-claude`'s `Cli::locate` finds `claude`.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when no directory searched has an
    /// executable `pi`.
    pub async fn locate() -> Result<Self, LocateError> {
        let Located {
            program,
            environment,
        } = ensemblr_harness::locate_program(PROGRAM).await?;
        Ok(Self {
            program,
            environment,
        })
    }

    /// A `pi` at a known path, run with this process's own environment.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            environment: Vec::new(),
        }
    }

    /// The binary.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Pi's home, where it keeps its settings, sign-ins, extensions and
    /// sessions: the login shell's `PI_CODING_AGENT_DIR` when it sets an
    /// absolute one, or one starting `~` or `~/`, which Pi takes as
    /// `user_home`; else `.pi/agent` under `user_home`.
    #[must_use]
    pub fn home_directory(&self, user_home: &Path) -> PathBuf {
        self.environment
            .iter()
            .find(|(name, _)| name == HOME_VARIABLE)
            .and_then(|(_, value)| expand_home(Path::new(value), user_home))
            .filter(|home| home.is_absolute())
            .unwrap_or_else(|| user_home.join(DEFAULT_HOME))
    }

    /// Where this `pi` looks for its sign-ins, which [`HomeWatch`] follows:
    /// [`Pi::home_directory`] for `user_home`, unless only this process's own
    /// `PI_CODING_AGENT_DIR` moves it, which `pi` inherits.
    ///
    /// [`HomeWatch`]: crate::HomeWatch
    #[must_use]
    pub fn sign_in_directory(&self, user_home: &Path) -> PathBuf {
        self.sign_ins_under(user_home, std::env::var_os(HOME_VARIABLE))
    }

    /// [`Pi::sign_in_directory`] for `user_home`, where this process's own
    /// `PI_CODING_AGENT_DIR` is `inherited`.
    fn sign_ins_under(&self, user_home: &Path, inherited: Option<OsString>) -> PathBuf {
        let named = self
            .environment
            .iter()
            .any(|(name, _)| name == HOME_VARIABLE);
        inherited
            .filter(|_| !named)
            .and_then(|value| expand_home(Path::new(&value), user_home))
            .filter(|home| home.is_absolute())
            .unwrap_or_else(|| self.home_directory(user_home))
    }

    /// A command that runs the binary through `wrapper`, when there is one,
    /// with the login shell's environment, without the AppImage runtime's
    /// variables, `extra` on top of it, and the wrapper's variables on top
    /// of both. Arguments added to it go to `pi`.
    ///
    /// `CFProcessPath` is removed: nextest sets it to a nonexistent bundle
    /// path, which crashes Node in CoreFoundation when Pi sets its title.
    pub(crate) fn command_through(
        &self,
        wrapper: Option<&Wrapper>,
        extra: &[(OsString, OsString)],
    ) -> Command {
        let mut command = wrapped_command(&self.program, &self.environment, wrapper, extra);
        command.env_remove("CFProcessPath");
        command
    }

    /// The version `pi --version` reports, such as `1.3.0`.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something that isn't a version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let output = ask(&self.program, &self.environment, &["--version"]).await?;
        parse_version(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| CliError::unexpected(&self.program, &output))
    }

    /// The version, with a warning in the log when it's outside
    /// [`TESTED_VERSIONS`].
    ///
    /// # Errors
    ///
    /// The same as [`Pi::version`].
    pub async fn check_version(&self) -> Result<CliVersion, CliError> {
        ensemblr_harness::check_version(self.version(), &TESTED_VERSIONS, "Pi").await
    }
}

/// `value` with a leading `~` or `~/` as `user_home`, as Pi expands it;
/// `None` when it is empty, which Pi ignores.
fn expand_home(value: &Path, user_home: &Path) -> Option<PathBuf> {
    if value.as_os_str().is_empty() {
        return None;
    }
    if value == Path::new("~") {
        return Some(user_home.to_owned());
    }
    // Pi expands `~/` only, never `~user`.
    let rest = value
        .to_str()
        .and_then(|text| text.strip_prefix("~/"))
        .map(|rest| user_home.join(rest));
    Some(rest.unwrap_or_else(|| value.to_owned()))
}

/// The version in `pi --version`'s output: its last word.
fn parse_version(text: &str) -> Option<CliVersion> {
    text.split_whitespace().last()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use ensemblr_harness::CliVersion;

    use super::{HOME_VARIABLE, Pi, TESTED_VERSIONS, parse_version};

    /// Checks that Pi gets neither AppImage variables nor a synthetic bundle path.
    #[test]
    fn pi_never_gets_the_appimage_runtimes_variables() {
        let pi = Pi {
            program: "/usr/bin/pi".into(),
            environment: vec![
                ("APPIMAGE".into(), "/a/C.AppImage".into()),
                ("CFProcessPath".into(), "/var/empty/test".into()),
            ],
        };

        let command = pi.command_through(None, &[]);

        let envs: Vec<_> = command.as_std().get_envs().collect();
        assert!(envs.contains(&("CFProcessPath".as_ref(), None)));
        for name in ensemblr_base::appimage::LEAKED {
            assert!(envs.contains(&(name.as_ref(), None)), "{name}");
        }
    }

    /// Checks Pi's version output and both edges of the tested releases.
    #[test]
    fn the_version_is_the_last_word_pi_prints() {
        assert_eq!(parse_version("1.3.0\n"), Some(CliVersion::new(1, 3, 0)));
        assert_eq!(parse_version("\n"), None);
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(1, 2, u32::MAX)));
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(1, 3, 0)));
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(1, 12, u32::MAX)));
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(1, 13, 0)));
    }

    #[tokio::test]
    async fn a_fake_pi_reports_its_version() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pi");
        fs::write(&path, "#!/bin/sh\necho 1.3.0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();

        let pi = Pi::at(path);

        assert_eq!(pi.check_version().await.unwrap(), CliVersion::new(1, 3, 0));
    }

    #[test]
    fn pis_home_is_the_shells_absolute_variable_or_under_the_users_home() {
        let user = Path::new("/home/user");
        let with = |value: &str| Pi {
            program: PathBuf::from("/bin/pi"),
            environment: vec![(OsString::from("PI_CODING_AGENT_DIR"), OsString::from(value))],
        };

        assert_eq!(
            Pi::at("/bin/pi").home_directory(user),
            Path::new("/home/user/.pi/agent")
        );
        assert_eq!(with("/srv/pi").home_directory(user), Path::new("/srv/pi"));
        assert_eq!(
            with("relative/pi").home_directory(user),
            Path::new("/home/user/.pi/agent")
        );
        assert_eq!(
            with("~/work/pi").home_directory(user),
            Path::new("/home/user/work/pi")
        );
        assert_eq!(with("~").home_directory(user), Path::new("/home/user"));
        assert_eq!(
            with("~other/pi").home_directory(user),
            Path::new("/home/user/.pi/agent")
        );
        assert_eq!(
            with("").home_directory(user),
            Path::new("/home/user/.pi/agent")
        );
    }

    #[test]
    fn sign_ins_are_where_the_login_shell_says_else_where_this_process_says() {
        let user = Path::new("/home/user");
        let mine = || Some(OsString::from("/srv/mine"));
        let plain = Pi::at("/bin/pi");
        let named = Pi {
            environment: vec![(HOME_VARIABLE.into(), "/srv/shell".into())],
            ..plain.clone()
        };

        assert_eq!(
            plain.sign_ins_under(user, None),
            Path::new("/home/user/.pi/agent")
        );
        assert_eq!(plain.sign_ins_under(user, mine()), Path::new("/srv/mine"));
        assert_eq!(named.sign_ins_under(user, mine()), Path::new("/srv/shell"));
    }
}
