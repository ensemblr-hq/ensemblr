//! Whether a Harness runs here (spec 3): its program found at
//! config.json's override or on the login shell's `PATH`, its version read
//! and its sign-in checked, each failure a [`Readiness`] code (ADR 0115).
//! Pi has no sign-in; whether it offers a model is the catalogue's to say.
//! A Codex or Muse Code older than its driver runs safely is `TooOld`, never
//! `Ready`.

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_claude::Cli;
use ensemblr_codex::Codex;
use ensemblr_core::HarnessId;
use ensemblr_core::config::{RepoLayer, RuleMatch, UserConfig};
use ensemblr_harness::{CliError, CliVersion, LoginStatus};
use ensemblr_muse::Muse;
use ensemblr_pi::Pi;
use ensemblr_protocol::{Readiness, VersionFit};

/// A Harness's program, found.
#[derive(Debug, Clone)]
pub(super) enum Program {
    /// `claude`.
    Claude(Cli),
    /// `codex`.
    Codex(Codex),
    /// `pi`.
    Pi(Pi),
    /// `muse`.
    Muse(Muse),
}

impl Program {
    /// Where it is.
    pub(super) fn path(&self) -> &Path {
        match self {
            Self::Claude(cli) => cli.program(),
            Self::Codex(codex) => codex.program(),
            Self::Pi(pi) => pi.program(),
            Self::Muse(muse) => muse.program(),
        }
    }
}

/// What a probe found of one Harness.
#[derive(Debug, Clone)]
pub(super) struct Probed {
    /// Whether it runs.
    pub(super) readiness: Readiness,
    /// The program, once found.
    pub(super) program: Option<Program>,
}

impl Probed {
    /// Combines the supplied readiness and optional program into a probe result.
    fn not(readiness: Readiness, program: Option<Program>) -> Self {
        Self { readiness, program }
    }
}

/// The program config.json names for `harness`: `repositoryDefaults`',
/// unless a rule for every repository names another (the last such rule
/// wins, as in the layering). The probe runs once for the daemon, not per
/// Project, so a rule matching some paths only doesn't count.
pub(super) fn program_override(config: &UserConfig, harness: HarnessId) -> Option<PathBuf> {
    let named = |layer: &RepoLayer| match harness {
        HarnessId::ClaudeCode => layer.claude_executable_path.clone(),
        HarnessId::Codex => layer.codex_executable_path.clone(),
        HarnessId::Pi => layer.pi_executable_path.clone(),
        HarnessId::Muse => layer.muse_executable_path.clone(),
        HarnessId::Fake => None,
    };
    config
        .repository_rules
        .iter()
        .rev()
        .filter(|rule| rule.matches == RuleMatch::All)
        .find_map(|rule| named(&rule.settings))
        .or_else(|| named(&config.repository_defaults))
}

/// Finds `harness`'s program, at `at` if config.json names one, reads its
/// version and checks its sign-in. Returns its readiness and the program,
/// if it was found.
pub(super) async fn probe(harness: HarnessId, at: Option<PathBuf>) -> Probed {
    let program = match find(harness, at).await {
        Ok(program) => program,
        Err(probed) => return probed,
    };
    let version = match version(&program).await {
        Ok(version) => version,
        Err(error) => {
            tracing::info!(harness = harness.word(), %error, "couldn't read a Harness's version");
            let readiness = failed(&error, program.path(), Readiness::VersionUnreadable);
            return Probed::not(readiness, Some(program));
        }
    };
    if let Some(needed) = oldest_that_starts(&program).filter(|oldest| version < *oldest) {
        let readiness = Readiness::TooOld {
            version: version.to_string(),
            needed: needed.to_string(),
        };
        return Probed::not(readiness, Some(program));
    }
    if let Err(readiness) = signed_in(&program).await {
        return Probed::not(readiness, Some(program));
    }
    Probed {
        readiness: Readiness::Ready {
            version: version.to_string(),
            fit: fit(&program, version),
        },
        program: Some(program),
    }
}

/// The program at `at`, or on the login shell's `PATH`.
async fn find(harness: HarnessId, at: Option<PathBuf>) -> Result<Program, Probed> {
    let Some(at) = at else {
        return locate(harness).await;
    };
    match tokio::fs::metadata(&at).await {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Err(Probed::not(Readiness::NotInstalled, None))
        }
        Ok(metadata) if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 => {
            Ok(at_path(harness, at))
        }
        _ => Err(Probed::not(Readiness::NotExecutable { path: at }, None)),
    }
}

/// The program at `at` for `harness`.
fn at_path(harness: HarnessId, at: PathBuf) -> Program {
    match harness {
        HarnessId::Muse => Program::Muse(Muse::new(at)),
        HarnessId::Codex => Program::Codex(Codex::at(at)),
        HarnessId::Pi => Program::Pi(Pi::at(at)),
        HarnessId::ClaudeCode | HarnessId::Fake => Program::Claude(Cli::at(at)),
    }
}

/// Locates `harness` on PATH.
async fn locate(harness: HarnessId) -> Result<Program, Probed> {
    let located = match harness {
        HarnessId::Codex => Codex::locate().await.map(Program::Codex),
        HarnessId::Pi => Pi::locate().await.map(Program::Pi),
        HarnessId::Muse => Muse::locate().await.map(Program::Muse),
        HarnessId::ClaudeCode | HarnessId::Fake => Cli::locate().await.map(Program::Claude),
    };
    located.map_err(|error| {
        tracing::info!(harness = harness.word(), %error, "a Harness isn't installed");
        Probed::not(Readiness::NotInstalled, None)
    })
}

/// The version `program` says it is, or why it couldn't be read.
async fn version(program: &Program) -> Result<CliVersion, CliError> {
    match program {
        Program::Claude(cli) => cli.check_version().await,
        Program::Codex(codex) => codex.check_version().await,
        Program::Pi(pi) => pi.check_version().await,
        Program::Muse(muse) => muse.version().await,
    }
}

/// The oldest version of `program` a Session starts on, for the Harnesses
/// whose tool gate an older one can't verify: Codex (ADR 0224) and Muse Code
/// (ADR 0324). `None` for one that runs at any version.
const fn oldest_that_starts(program: &Program) -> Option<CliVersion> {
    match program {
        Program::Codex(_) => Some(ensemblr_codex::OLDEST_SUPPORTED),
        Program::Muse(_) => Some(ensemblr_muse::OLDEST_SUPPORTED),
        Program::Claude(_) | Program::Pi(_) => None,
    }
}

/// Returns where `version` falls against the range `program`'s driver was
/// tested with.
fn fit(program: &Program, version: CliVersion) -> VersionFit {
    let tested = match program {
        Program::Claude(_) => ensemblr_claude::TESTED_VERSIONS,
        Program::Codex(_) => ensemblr_codex::TESTED_VERSIONS,
        Program::Pi(_) => ensemblr_pi::TESTED_VERSIONS,
        Program::Muse(_) => ensemblr_muse::TESTED_VERSIONS,
    };
    if version < *tested.start() {
        VersionFit::Older
    } else if version > *tested.end() {
        VersionFit::Newer
    } else {
        VersionFit::Tested
    }
}

/// Whether the user is signed in; Pi has no sign-in to check. A check that
/// can't be read goes ahead, as Concierge does: the start says if it was
/// wrong.
async fn signed_in(program: &Program) -> Result<(), Readiness> {
    let status = match program {
        Program::Claude(cli) => cli.login_status().await,
        Program::Codex(codex) => codex.login_status().await,
        Program::Pi(_) => return Ok(()),
        Program::Muse(muse) => muse.signed_in().await.map(|signed_in| {
            if signed_in {
                LoginStatus::LoggedIn
            } else {
                LoginStatus::LoggedOut
            }
        }),
    };
    match status {
        Ok(LoginStatus::LoggedIn) => Ok(()),
        Ok(LoginStatus::LoggedOut) => Err(Readiness::NotSignedIn),
        Err(CliError::Timeout { .. }) => Err(Readiness::ProbeTimedOut),
        Err(error) => {
            tracing::warn!(%error, "couldn't check a Harness's sign-in; going ahead");
            Ok(())
        }
    }
}

/// The code for asking `path` about itself failing as `error` did;
/// `unreadable` when it ran and said something else.
fn failed(error: &CliError, path: &Path, unreadable: Readiness) -> Readiness {
    match error {
        CliError::Run { source, .. } if source.kind() == ErrorKind::NotFound => {
            Readiness::NotInstalled
        }
        CliError::Run { .. } => Readiness::NotExecutable {
            path: path.to_owned(),
        },
        CliError::Timeout { .. } => Readiness::ProbeTimedOut,
        CliError::Unexpected { .. } => unreadable,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use ensemblr_core::HarnessId;
    use ensemblr_core::config::{RepoLayer, RepoRule, RuleMatch, UserConfig};
    use ensemblr_protocol::{Readiness, VersionFit};

    use super::{probe, program_override};

    /// A program at `directory/name` that runs `script`, executable or not.
    fn program(directory: &Path, name: &str, script: &str, executable: bool) -> PathBuf {
        let path = directory.join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        let mode = if executable { 0o755 } else { 0o644 };
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    /// A `claude` that says `version` and whether it is signed in.
    fn claude(directory: &Path, version: &str, signed_in: bool) -> PathBuf {
        let auth = if signed_in {
            "echo '{\"loggedIn\": true, \"authMethod\": \"claude.ai\"}'"
        } else {
            "echo '{\"loggedIn\": false, \"authMethod\": \"none\"}'; exit 1"
        };
        let script = format!("case \"$1\" in --version) echo '{version}' ;; auth) {auth} ;; esac");
        program(directory, "claude", &script, true)
    }

    #[tokio::test]
    async fn each_way_a_harness_fails_to_be_ready_has_its_code() {
        let directory = tempfile::tempdir().unwrap();
        let here = directory.path();
        let missing = here.join("nowhere/claude");
        let unrunnable = program(here, "unrunnable", "exit 0", false);
        let garbled = program(here, "garbled", "echo 'hello there'", true);
        let signed_out = claude(&fs_dir(here, "out"), "2.1.309 (Claude Code)", false);
        let codex_out = program(
            here,
            "codex",
            "case \"$1\" in --version) echo 'codex-cli 0.166.0' ;; login) exit 1 ;; esac",
            true,
        );

        let cases = [
            (HarnessId::ClaudeCode, missing, Readiness::NotInstalled),
            (
                HarnessId::Pi,
                unrunnable.clone(),
                Readiness::NotExecutable { path: unrunnable },
            ),
            (HarnessId::ClaudeCode, garbled, Readiness::VersionUnreadable),
            (HarnessId::ClaudeCode, signed_out, Readiness::NotSignedIn),
            (HarnessId::Codex, codex_out, Readiness::NotSignedIn),
        ];
        for (harness, at, expected) in cases {
            let probed = probe(harness, Some(at.clone())).await;
            assert_eq!(probed.readiness, expected, "{at:?}");
        }
    }

    #[tokio::test]
    async fn a_codex_older_than_its_driver_runs_is_too_old_whether_signed_in_or_not() {
        let directory = tempfile::tempdir().unwrap();
        let too_old = Readiness::TooOld {
            version: "0.165.0".to_owned(),
            needed: "0.166.0".to_owned(),
        };
        let ready = Readiness::Ready {
            version: "0.166.0".to_owned(),
            fit: VersionFit::Tested,
        };
        for (version, login, expected) in [
            ("0.165.0", 0, too_old.clone()),
            ("0.165.0", 1, too_old),
            ("0.166.0", 0, ready),
            ("0.166.0", 1, Readiness::NotSignedIn),
        ] {
            let script = format!(
                "case \"$1\" in --version) echo 'codex-cli {version}' ;; login) exit {login} ;; esac"
            );
            let at = program(directory.path(), "codex", &script, true);

            let probed = probe(HarnessId::Codex, Some(at)).await;

            assert_eq!(probed.readiness, expected, "{version}, login exits {login}");
            assert!(probed.program.is_some());
        }
    }

    fn fs_dir(here: &Path, name: &str) -> PathBuf {
        let directory = here.join(name);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[tokio::test]
    async fn a_signed_in_harness_is_ready_and_says_how_its_version_fits_the_tested_ones() {
        let directory = tempfile::tempdir().unwrap();
        let tested = claude(
            &fs_dir(directory.path(), "a"),
            "2.1.295 (Claude Code)",
            true,
        );
        let old = claude(&fs_dir(directory.path(), "b"), "1.0.0 (Claude Code)", true);
        let new = claude(&fs_dir(directory.path(), "c"), "99.0.0 (Claude Code)", true);

        let tested = probe(HarnessId::ClaudeCode, Some(tested)).await;
        let old = probe(HarnessId::ClaudeCode, Some(old)).await;
        let new = probe(HarnessId::ClaudeCode, Some(new)).await;

        let ready = |version: &str, fit| Readiness::Ready {
            version: version.to_owned(),
            fit,
        };
        assert_eq!(tested.readiness, ready("2.1.295", VersionFit::Tested));
        assert_eq!(old.readiness, ready("1.0.0", VersionFit::Older));
        assert_eq!(new.readiness, ready("99.0.0", VersionFit::Newer));

        let range = ensemblr_claude::TESTED_VERSIONS;
        for (name, edge) in [("d", range.start()), ("e", range.end())] {
            let edge = edge.to_string();
            let at = claude(
                &fs_dir(directory.path(), name),
                &format!("{edge} (Claude Code)"),
                true,
            );
            let found = probe(HarnessId::ClaudeCode, Some(at)).await;
            assert_eq!(found.readiness, ready(&edge, VersionFit::Tested));
        }
    }

    #[test]
    fn the_override_is_the_defaults_unless_a_rule_for_every_repository_names_one() {
        let layer = |path: &str| RepoLayer {
            claude_executable_path: Some(path.into()),
            ..RepoLayer::default()
        };
        let rule = |matches, path| RepoRule {
            matches,
            settings: layer(path),
        };
        let config = UserConfig {
            repository_defaults: layer("/defaults/claude"),
            repository_rules: vec![
                rule(RuleMatch::All, "/first/claude"),
                rule(RuleMatch::All, "/last/claude"),
                rule(RuleMatch::Path("api".to_owned()), "/api/claude"),
            ],
            ..UserConfig::default()
        };

        assert_eq!(
            program_override(&config, HarnessId::ClaudeCode),
            Some("/last/claude".into())
        );
        assert_eq!(program_override(&config, HarnessId::Codex), None);
        let defaults = UserConfig {
            repository_defaults: layer("/defaults/claude"),
            ..UserConfig::default()
        };
        assert_eq!(
            program_override(&defaults, HarnessId::ClaudeCode),
            Some("/defaults/claude".into())
        );
    }
}
