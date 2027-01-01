//! Installing Claude Code and Codex, and signing in to Codex, when the user
//! asks (ADR 0199), against fake programs in a temp home: a `curl` that
//! prints the script a test wants run, a `brew`, a `sudo` that records being
//! called, and a stand-in `codex`. Nothing here runs a real installer or
//! signs in to a real account.
//!
//! The tests that run an Install run on macOS alone, where Installs run:
//! the pipeline leans on its `/bin/bash`, and the fakes on the tools a `PATH`
//! of `/usr/bin:/bin` finds, which NixOS doesn't have. The Sign-ins run on
//! Linux too.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[cfg(target_os = "macos")]
use crate::claude_setup::gone;
#[cfg(target_os = "macos")]
use crate::support::PATIENCE;
use crate::support::until;
use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(target_os = "macos")]
use concierge_client::{ClaudeStatus, InstallProgress};
use concierge_client::{
    Client, FixAction, HarnessCheck, HarnessFix, HarnessStatus, InstallWay, SetupCheck, SignInCode,
    SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use concierge_daemon::{ClaudeSearch, Config, Daemon};
use ensemblr_codex::Codex;
use ensemblr_harness::InstallContext;
use ensemblr_muse::Muse;
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

fn executable(path: &Path, script: &str) {
    fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A stand-in `claude` that is signed out, which an Install puts in place.
const FAKE_CLAUDE: &str = r#"case "$1 $2" in
'--version '*) echo '2.1.296 (Claude Code)' ;;
'auth status') echo '{"loggedIn": false, "authMethod": "none"}'; exit 1 ;;
esac"#;

/// A stand-in `codex`: version, `login status` that follows the file
/// `signed-in` beside it, can't say while a file `unsure` is, and is signed in
/// right after it said otherwise when a file `late` is, and a `login` that runs
/// `login`.
fn fake_codex(program: &Path, login: &str) {
    executable(
        program,
        &format!(
            r#"dir=$(dirname "$0")
case "$1" in
--version) echo 'codex-cli 0.166.0' ;;
login)
  if [ "$2" = status ]; then
    [ -f "$dir/unsure" ] && exit 2
    if [ -f "$dir/late" ]; then
      rm "$dir/late"; touch "$dir/signed-in"
      while [ ! -f "$dir/pid" ]; do sleep 0.02; done
      while kill -0 "$(cat "$dir/pid")" 2>/dev/null; do sleep 0.02; done
      echo 'Not logged in' >&2; exit 1
    fi
    [ -f "$dir/signed-in" ] && exit 0
    echo 'Not logged in' >&2; exit 1
  fi
  {login} ;;
*) exit 2 ;;
esac"#
        ),
    );
}

/// A daemon without any Harness, whose Installs run in a temp home with the
/// fake programs a test writes in its directory.
struct Rig {
    directory: TempDir,
    daemon: Daemon,
    client: Client,
}

impl Rig {
    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// The temp home an Install runs in.
    #[cfg(target_os = "macos")]
    fn home(&self) -> PathBuf {
        self.path("home")
    }

    /// A daemon with `script` as what `curl` downloads, and a `sudo` that
    /// records being called. `brew` gives it Homebrew too.
    async fn start(curl: &str, brew: bool, codex: Option<&str>) -> Self {
        Self::start_with(curl, brew, codex, None).await
    }

    /// A daemon with a fake `muse` whose user is signed out.
    async fn muse() -> Self {
        Self::start_with("exit 0", false, None, Some("installed/muse")).await
    }

    /// Starts a daemon in a temporary home and connects a client to it. `curl`
    /// is the script `curl` downloads with, `brew` adds Homebrew, `codex` adds a
    /// fake `codex` with that sign-in, and `muse` adds a signed-out fake `muse`
    /// there, which the daemon finds through a link. Returns the rig.
    ///
    /// The daemon looks for `claude` where its installer puts it, so a check
    /// finds it the moment the file is there.
    async fn start_with(curl: &str, brew: bool, codex: Option<&str>, muse: Option<&str>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join("home")).unwrap();
        fs::create_dir(root.join("bin")).unwrap();
        executable(&root.join("claude-stub"), FAKE_CLAUDE);
        executable(
            &root.join("bin/sudo"),
            &format!("echo \"$@\" >> '{}/sudo-called'", root.display()),
        );
        executable(&root.join("bin/curl"), curl);
        let mut context = InstallContext::new(
            root.join("home"),
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .with_curl(root.join("bin/curl"));
        if brew {
            fs::create_dir(root.join("brew-bin")).unwrap();
            executable(
                &root.join("brew-bin/brew"),
                &format!(
                    "echo \"$@\" > '{0}/brew-arguments'\ncp '{0}/claude-stub' '{0}/brew-bin/claude'",
                    root.display()
                ),
            );
            context = context.with_brew(root.join("brew-bin/brew"));
        }
        let socket = root.join("concierge").join("daemon.sock");
        let mut config = Config::new(&socket, root, root.join("home"), None)
            .with_install_context(context)
            .with_claude_search(ClaudeSearch::At(root.join("home/.local/bin/claude")));
        if let Some(login) = codex {
            let program = root.join("codex");
            fake_codex(&program, login);
            config = config.with_codex(Codex::at(program));
        }
        if let Some(place) = muse {
            fs::write(root.join("logged-out"), "").unwrap();
            let program = root.join(place);
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            executable(
                &program,
                &format!(
                    "FAKE_MUSE_DIR='{}' exec /bin/sh '{FAKE_MUSE}' \"$@\"",
                    root.display()
                ),
            );
            symlink(program, root.join("muse")).unwrap();
            config = config.with_muse(Muse::new(root.join("muse")));
        }
        let daemon = Daemon::start(config).unwrap();
        let client = Client::connect(&socket, "tests").await.unwrap();
        Self {
            directory,
            daemon,
            client,
        }
    }

    /// A daemon whose `curl` downloads nothing worth running.
    async fn idle() -> Self {
        Self::start("exit 0", false, None).await
    }

    /// Makes `curl` record its arguments and print `script`, which the
    /// installer runs.
    #[cfg(target_os = "macos")]
    fn downloads(&self, script: &str) {
        let root = self.directory.path().display();
        executable(
            &self.path("bin/curl"),
            &format!("echo \"$@\" > '{root}/curl-arguments'\ncat <<'SCRIPT'\n{script}\nSCRIPT"),
        );
    }

    async fn check(&self) -> SetupCheck {
        self.client.check_setup().await.unwrap()
    }

    /// Checks until `done` holds of the check, and returns that check.
    async fn check_until(&self, done: impl Fn(&SetupCheck) -> bool) -> SetupCheck {
        until("the setup check", || async {
            Some(self.check().await).filter(&done)
        })
        .await
    }

    async fn fix(&self, harness: Harness, action: FixAction) {
        self.client
            .fix_harness(HarnessFix { harness, action })
            .await
            .unwrap();
    }
}

/// The fake `muse` of [`Rig::muse`].
const FAKE_MUSE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-fake-harness/scripts/fake-muse"
);

/// Returns Muse Code's entry in `check`, which must have one.
fn muse_of(check: &SetupCheck) -> &HarnessCheck {
    check
        .harnesses
        .iter()
        .find(|check| check.harness == Harness::Muse)
        .unwrap()
}

fn codex_of(check: &SetupCheck) -> &HarnessCheck {
    check
        .harnesses
        .iter()
        .find(|check| check.harness == Harness::Codex)
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_without_homebrew_offers_the_vendors_installer_alone() {
    let rig = Rig::idle().await;

    let check = rig.check().await;

    assert_eq!(check.claude.fixes.install_ways, [InstallWay::Vendor]);
    assert_eq!(codex_of(&check).fixes.install_ways, [InstallWay::Vendor]);
    let pi = check
        .harnesses
        .iter()
        .find(|h| h.harness == Harness::Pi)
        .unwrap();
    assert_eq!(pi.fixes.install_ways, []);
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn claudes_install_fetches_anthropics_script_into_the_temp_home_and_is_found() {
    let rig = Rig::idle().await;
    rig.downloads(&format!(
        "mkdir -p \"$HOME/.local/bin\"\ncp '{}' \"$HOME/.local/bin/claude\"",
        rig.path("claude-stub").display()
    ));

    install(&rig, Harness::ClaudeCode).await;
    let found = rig.check_until(|check| check.claude.restarting).await;

    assert_eq!(found.claude.status, ClaudeStatus::LoggedOut);
    assert_eq!(
        found.claude.program,
        Some(rig.home().join(".local/bin/claude"))
    );
    assert_eq!(found.claude.fixes.install, None);
    assert_eq!(
        fs::read_to_string(rig.path("curl-arguments"))
            .unwrap()
            .trim(),
        "-fsSL https://claude.ai/install.sh"
    );
    assert!(!rig.path("sudo-called").exists());
    timeout(PATIENCE, rig.daemon.restart_due())
        .await
        .expect("the daemon restarts once it found claude");
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn codexs_install_runs_non_interactive_and_the_daemon_restarts_to_use_it() {
    let rig = Rig::idle().await;
    let stub = rig.path("codex-stub");
    fake_codex(&stub, "exit 0");
    rig.downloads(&format!(
        "echo \"non-interactive=$CODEX_NON_INTERACTIVE\" > '{}/ran'\nmkdir -p \"$HOME/.local/bin\"\ncp '{}' \"$HOME/.local/bin/codex\"",
        rig.directory.path().display(),
        stub.display()
    ));

    install(&rig, Harness::Codex).await;
    let found = rig.check_until(|check| codex_of(check).restarting).await;

    assert_eq!(codex_of(&found).fixes.install, None);
    assert_eq!(
        fs::read_to_string(rig.path("ran")).unwrap().trim(),
        "non-interactive=1"
    );
    assert_eq!(
        fs::read_to_string(rig.path("curl-arguments"))
            .unwrap()
            .trim(),
        "-fsSL https://chatgpt.com/codex/install.sh"
    );
    assert!(!rig.path("sudo-called").exists());
    timeout(PATIENCE, rig.daemon.restart_due())
        .await
        .expect("the daemon restarts once it found codex");
}

/// Makes `curl` print Claude Code's installer for its URL and Codex's for
/// any other. Each copies its program into place, then waits for the file
/// `release-<name>` before it ends, when `holds` names it.
#[cfg(target_os = "macos")]
fn installers(rig: &Rig, holds: &[&str]) {
    use crate::support::wait_for_file;

    let root = rig.directory.path().display();
    let script = |name: &str, stub: &str| {
        let wait = if holds.contains(&name) {
            wait_for_file(&rig.directory.path().join(format!("release-{name}")))
        } else {
            String::new()
        };
        format!(
            "mkdir -p \"$HOME/.local/bin\"\ncp '{root}/{stub}' \"$HOME/.local/bin/{name}\"\n{wait}"
        )
    };
    let (claude, codex) = (
        script("claude", "claude-stub"),
        script("codex", "codex-stub"),
    );
    executable(
        &rig.path("bin/curl"),
        &format!(
            "case \"$*\" in\n*claude.ai*) cat <<'SCRIPT'\n{claude}\nSCRIPT\n;;\n*) cat <<'SCRIPT'\n{codex}\nSCRIPT\n;;\nesac"
        ),
    );
    fake_codex(&rig.path("codex-stub"), "exit 0");
}

#[cfg(target_os = "macos")]
async fn install(rig: &Rig, harness: Harness) {
    rig.fix(
        harness,
        FixAction::Install {
            way: InstallWay::Vendor,
        },
    )
    .await;
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_restart_waits_for_an_install_still_running_when_another_ends() {
    let rig = Rig::idle().await;
    installers(&rig, &["codex"]);

    install(&rig, Harness::Codex).await;
    install(&rig, Harness::ClaudeCode).await;
    rig.check_until(|check| check.claude.restarting).await;

    let early = timeout(Duration::from_secs(1), rig.daemon.restart_due()).await;
    assert!(early.is_err(), "the restart cut Codex's installer off");
    fs::write(rig.path("release-codex"), "").unwrap();
    rig.check_until(|check| codex_of(check).restarting).await;
    timeout(PATIENCE, rig.daemon.restart_due())
        .await
        .expect("the restart comes once the last Install ended");
    let refused = rig
        .client
        .fix_harness(HarnessFix {
            harness: Harness::Codex,
            action: FixAction::Install {
                way: InstallWay::Vendor,
            },
        })
        .await;
    assert!(refused.is_err(), "a fix started after the restart closed");
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_program_found_before_its_installer_ends_doesnt_restart_the_daemon() {
    let rig = Rig::idle().await;
    installers(&rig, &["claude"]);

    install(&rig, Harness::ClaudeCode).await;
    rig.check_until(|check| check.claude.restarting).await;

    let early = timeout(Duration::from_secs(1), rig.daemon.restart_due()).await;
    assert!(early.is_err(), "the restart cut the installer off");
    fs::write(rig.path("release-claude"), "").unwrap();
    timeout(PATIENCE, rig.daemon.restart_due())
        .await
        .expect("the restart comes once the installer ended");
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn homebrew_is_a_second_way_and_runs_the_cask() {
    let rig = Rig::start("exit 0", true, None).await;
    assert_eq!(
        rig.check().await.claude.fixes.install_ways,
        [InstallWay::Vendor, InstallWay::Homebrew]
    );

    rig.fix(
        Harness::ClaudeCode,
        FixAction::Install {
            way: InstallWay::Homebrew,
        },
    )
    .await;
    let found = rig.check_until(|check| check.claude.restarting).await;

    assert_eq!(
        found.claude.program,
        Some(rig.path("brew-bin/claude")),
        "Homebrew's own directory is searched"
    );
    assert_eq!(
        fs::read_to_string(rig.path("brew-arguments"))
            .unwrap()
            .trim(),
        "install --cask claude-code"
    );
    assert!(!rig.path("sudo-called").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_from_homebrew_is_updated_by_homebrew_first() {
    for (place, ways) in [
        (
            "Caskroom/muse-code/1.4.0/muse",
            [InstallWay::Homebrew, InstallWay::Vendor],
        ),
        (
            "home/.local/share/muse/muse",
            [InstallWay::Vendor, InstallWay::Homebrew],
        ),
    ] {
        let rig = Rig::start_with("exit 0", true, None, Some(place)).await;

        let check = rig.check().await;

        assert_eq!(muse_of(&check).fixes.install_ways, ways, "{place}");
        assert_eq!(
            check.claude.fixes.install_ways,
            [InstallWay::Vendor, InstallWay::Homebrew],
            "{place}"
        );
    }
}

/// Moves `rig`'s `codex` to where Homebrew's cask puts one, with a link in its
/// place, and returns where it went.
fn from_cask(rig: &Rig) -> PathBuf {
    let program = rig.path("Caskroom/codex/0.165.0/codex");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::rename(rig.path("codex"), &program).unwrap();
    symlink(&program, rig.path("codex")).unwrap();
    program
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_from_homebrew_is_updated_by_homebrew_first() {
    let rig = Rig::start("exit 0", true, Some("exit 0")).await;
    assert_eq!(
        codex_of(&rig.check().await).fixes.install_ways,
        [InstallWay::Vendor, InstallWay::Homebrew]
    );

    from_cask(&rig);
    let check = rig.check().await;

    assert_eq!(
        codex_of(&check).fixes.install_ways,
        [InstallWay::Homebrew, InstallWay::Vendor]
    );
    assert_eq!(
        check.claude.fixes.install_ways,
        [InstallWay::Vendor, InstallWay::Homebrew]
    );
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn an_old_codex_from_homebrew_is_too_old_until_the_cask_updated_it() {
    let rig = Rig::start("exit 0", true, Some("exit 0")).await;
    let program = from_cask(&rig);
    let current = fs::read_to_string(&program).unwrap();
    fs::copy(&program, rig.path("codex-new")).unwrap();
    fs::write(&program, current.replace("0.166.0", "0.165.0")).unwrap();
    executable(
        &rig.path("brew-bin/brew"),
        &format!(
            "echo \"$@\" > '{0}/brew-arguments'\nmv '{0}/codex-new' '{1}'",
            rig.directory.path().display(),
            program.display()
        ),
    );
    let old = rig.check().await;
    assert!(codex_of(&old).outdated);
    assert_eq!(codex_of(&old).version.as_deref(), Some("0.165.0"));
    assert_eq!(codex_of(&old).oldest_supported, "0.166.0");

    rig.fix(
        Harness::Codex,
        FixAction::Install {
            way: InstallWay::Homebrew,
        },
    )
    .await;
    let updated = rig
        .check_until(|check| codex_of(check).version.as_deref() == Some("0.166.0"))
        .await;

    assert!(!codex_of(&updated).outdated);
    assert_eq!(
        fs::read_to_string(rig.path("brew-arguments"))
            .unwrap()
            .trim(),
        "install --cask codex"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn homebrew_is_refused_when_it_isnt_found() {
    let rig = Rig::start("exit 0", false, None).await;

    let refused = rig
        .client
        .fix_harness(HarnessFix {
            harness: Harness::ClaudeCode,
            action: FixAction::Install {
                way: InstallWay::Homebrew,
            },
        })
        .await;

    assert!(refused.is_err());
    assert_eq!(rig.check().await.claude.fixes.install, None);
}

/// Stopping forgets how it failed.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_install_keeps_the_last_lines_and_the_command_to_copy() {
    let rig = Rig::start(
        "echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22",
        false,
        None,
    )
    .await;

    install(&rig, Harness::ClaudeCode).await;
    let failed = rig
        .check_until(|check| {
            matches!(
                check.claude.fixes.install,
                Some(InstallProgress::Failed { .. })
            )
        })
        .await;

    let Some(InstallProgress::Failed {
        way,
        message,
        lines,
        command,
    }) = failed.claude.fixes.install
    else {
        unreachable!("waited for it");
    };
    assert_eq!(way, InstallWay::Vendor);
    assert_eq!(message, "The installer failed (exit code 22).");
    assert_eq!(lines, ["curl: (22) The requested URL returned error: 404"]);
    assert_eq!(command, "curl -fsSL https://claude.ai/install.sh | bash");
    assert_eq!(failed.claude.status, ClaudeStatus::Missing);
    assert!(!rig.path("sudo-called").exists());

    rig.fix(Harness::ClaudeCode, FixAction::StopInstall).await;
    assert_eq!(rig.check().await.claude.fixes.install, None);
}

/// Codex's Install is its own program's: it isn't held up by Claude's.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn an_install_runs_one_at_a_time_and_stop_ends_it() {
    let rig = Rig::idle().await;
    rig.downloads(&format!(
        "echo $$ > '{}/pid'\necho started\nexec sleep 60",
        rig.directory.path().display()
    ));
    let install = FixAction::Install {
        way: InstallWay::Vendor,
    };

    rig.fix(Harness::ClaudeCode, install.clone()).await;
    let running = rig
        .check_until(|check| {
            matches!(
                &check.claude.fixes.install,
                Some(InstallProgress::Running { lines, .. }) if *lines == ["started"]
            )
        })
        .await;
    let pid = fs::read_to_string(rig.path("pid")).unwrap();
    let again = rig
        .client
        .fix_harness(HarnessFix {
            harness: Harness::ClaudeCode,
            action: install,
        })
        .await;
    self::install(&rig, Harness::Codex).await;
    rig.fix(Harness::ClaudeCode, FixAction::StopInstall).await;
    rig.fix(Harness::Codex, FixAction::StopInstall).await;
    gone(pid.trim()).await;

    assert!(again.is_err());
    assert!(running.claude.fixes.install.is_some());
    assert_eq!(rig.check().await.claude.fixes.install, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_to_codex_waits_for_the_browser_and_ends_when_codex_does() {
    let rig = Rig::start(
        "exit 0",
        false,
        Some("echo 'Starting local login server on http://localhost:1455'; sleep 1; touch \"$dir/signed-in\""),
    )
    .await;
    assert_eq!(
        codex_of(&rig.check().await).status,
        HarnessStatus::LoggedOut
    );

    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;
    let waiting = rig
        .check_until(|check| {
            matches!(&codex_of(check).sign_in, Some(SignInProgress::Waiting { lines, .. }) if !lines.is_empty())
        })
        .await;
    let ready = rig
        .check_until(|check| codex_of(check).status == HarnessStatus::Ready)
        .await;

    assert_eq!(
        codex_of(&waiting).sign_in,
        Some(SignInProgress::Waiting {
            method: SignInMethod::Browser,
            lines: vec!["Starting local login server on http://localhost:1455".to_owned()],
            code: None,
        })
    );
    assert_eq!(codex_of(&ready).sign_in, None);
}

/// Codex goes on saying it is signed in once its login ran out.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_sign_in_that_renews_a_login_outlives_the_old_ones_word() {
    let rig = Rig::start("exit 0", false, Some("exec sleep 60")).await;
    fs::write(rig.path("signed-in"), "").unwrap();
    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;

    let check = rig.check().await;
    rig.fix(Harness::Codex, FixAction::StopSignIn).await;

    assert_eq!(codex_of(&check).status, HarnessStatus::Ready);
    assert!(
        matches!(
            codex_of(&check).sign_in,
            Some(SignInProgress::Waiting { .. })
        ),
        "{check:?}"
    );
    assert_eq!(codex_of(&rig.check().await).sign_in, None);
}

/// The sign-in ends after Codex said that it is signed out, and before the check
/// asks how the sign-in goes: the fake holds its answer until the sign-in's process
/// is gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_sign_in_that_ends_while_codex_is_asked_shows_signed_in() {
    let login = r#"echo $$ > "$dir/pid.tmp"; mv "$dir/pid.tmp" "$dir/pid"
while [ ! -f "$dir/signed-in" ]; do sleep 0.02; done"#;
    let rig = Rig::start("exit 0", false, Some(login)).await;
    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;
    fs::write(rig.path("late"), "").unwrap();

    let check = rig.check().await;

    assert_eq!(codex_of(&check).status, HarnessStatus::Ready);
    assert_eq!(codex_of(&check).sign_in, None);
}

/// A Codex that couldn't be asked may claim its old login a moment later.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_sign_in_started_while_codex_cannot_say_outlives_its_word() {
    let rig = Rig::start("exit 0", false, Some("exec sleep 60")).await;
    fs::write(rig.path("signed-in"), "").unwrap();
    fs::write(rig.path("unsure"), "").unwrap();
    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;

    fs::remove_file(rig.path("unsure")).unwrap();
    let check = rig.check().await;
    rig.fix(Harness::Codex, FixAction::StopSignIn).await;

    assert_eq!(codex_of(&check).status, HarnessStatus::Ready);
    assert!(
        matches!(
            codex_of(&check).sign_in,
            Some(SignInProgress::Waiting { .. })
        ),
        "{check:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_sign_in_shows_the_code_and_the_page_and_ends_signed_in() {
    let rig = Rig::muse().await;
    assert_eq!(muse_of(&rig.check().await).status, HarnessStatus::LoggedOut);

    rig.fix(
        Harness::Muse,
        FixAction::SignIn {
            method: SignInMethod::DeviceCode,
        },
    )
    .await;
    let waiting = rig
        .check_until(|check| {
            matches!(
                &muse_of(check).sign_in,
                Some(SignInProgress::Waiting { code: Some(_), .. })
            )
        })
        .await;
    fs::write(rig.path("finished"), "").unwrap();
    let ready = rig
        .check_until(|check| muse_of(check).status == HarnessStatus::Ready)
        .await;

    assert_eq!(
        muse_of(&waiting).sign_in,
        Some(SignInProgress::Waiting {
            method: SignInMethod::DeviceCode,
            lines: Vec::new(),
            code: Some(SignInCode {
                code: "ABCD-1234".to_owned(),
                url: "https://example.test/device".to_owned(),
            }),
        })
    );
    assert_eq!(muse_of(&ready).sign_in, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_muse_sign_in_is_forgotten() {
    let rig = Rig::muse().await;
    rig.fix(
        Harness::Muse,
        FixAction::SignIn {
            method: SignInMethod::DeviceCode,
        },
    )
    .await;

    rig.fix(Harness::Muse, FixAction::StopSignIn).await;

    assert_eq!(muse_of(&rig.check().await).sign_in, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_sign_in_that_ends_lets_a_waiting_restart_go_with_no_client_polling() {
    let rig = Rig::start("exit 0", false, Some("sleep 1; touch \"$dir/signed-in\"")).await;
    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;
    rig.client.restart_daemon(false).await.unwrap();

    // No `check_setup` from here on: only the watcher can take the end in.
    timeout(Duration::from_secs(10), rig.daemon.restart_due())
        .await
        .expect("the restart waited for a sign-in that had ended");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_codex_sign_in_says_why_until_it_is_stopped() {
    let rig = Rig::start(
        "exit 0",
        false,
        Some("echo 'Error: access denied' >&2; exit 1"),
    )
    .await;

    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;
    let failed = rig
        .check_until(|check| matches!(codex_of(check).sign_in, Some(SignInProgress::Failed { .. })))
        .await;

    assert_eq!(
        codex_of(&failed).sign_in,
        Some(SignInProgress::Failed {
            method: SignInMethod::Browser,
            message: "codex login failed (exit code 1).".to_owned(),
            why: None,
            lines: vec!["Error: access denied".to_owned()],
        })
    );
    rig.fix(Harness::Codex, FixAction::StopSignIn).await;
    assert_eq!(codex_of(&rig.check().await).sign_in, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_a_codex_sign_in_kills_codex_login() {
    let rig = Rig::start("exit 0", false, Some("sleep 1; touch \"$dir/signed-in\"")).await;

    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;
    rig.fix(Harness::Codex, FixAction::StopSignIn).await;
    sleep(Duration::from_millis(1500)).await;

    let check = rig.check().await;
    assert_eq!(codex_of(&check).sign_in, None);
    assert_eq!(codex_of(&check).status, HarnessStatus::LoggedOut);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_sign_in_stops_once_codex_is_signed_in_another_way() {
    let rig = Rig::start("exit 0", false, Some("sleep 1; touch \"$dir/finished\"")).await;
    rig.fix(
        Harness::Codex,
        FixAction::SignIn {
            method: SignInMethod::Browser,
        },
    )
    .await;

    fs::write(rig.path("signed-in"), "").unwrap();
    let check = rig.check().await;
    sleep(Duration::from_millis(1500)).await;

    assert_eq!(codex_of(&check).status, HarnessStatus::Ready);
    assert_eq!(codex_of(&check).sign_in, None);
    assert!(!rig.path("finished").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_to_a_program_the_daemon_lacks_or_pi_is_refused() {
    let rig = Rig::idle().await;

    for harness in [Harness::Codex, Harness::Pi] {
        let refused = rig
            .client
            .fix_harness(HarnessFix {
                harness,
                action: FixAction::SignIn {
                    method: SignInMethod::Browser,
                },
            })
            .await;
        assert!(refused.is_err(), "{harness}");
    }
    let refused = rig
        .client
        .fix_harness(HarnessFix {
            harness: Harness::Pi,
            action: FixAction::Install {
                way: InstallWay::Vendor,
            },
        })
        .await;
    assert!(refused.is_err());
}

#[test]
fn no_install_path_names_sudo() {
    for source in [
        include_str!("../../src/setup_fixes.rs"),
        include_str!("../../../../../../crates/ensemblr-harness/src/install.rs"),
        include_str!("../../../../../../crates/ensemblr-claude/src/install.rs"),
        include_str!("../../../../../../crates/ensemblr-codex/src/install.rs"),
    ] {
        let code: String = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let code = code.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("sudo"), "an install path calls sudo");
    }
}
