//! The Install pipeline's tests. The ones that run it run on macOS alone,
//! where Installs run (ADR 0199): it leans on `/bin/bash`, and the fakes on
//! the tools a `PATH` of `/usr/bin:/bin` finds, which NixOS doesn't have.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use super::{
    InstallContext, InstallError, InstallPlan, InstallWay, install_command, remove_ensemblr,
    start_install,
};

const PLAN: InstallPlan = InstallPlan {
    script_url: "https://example.test/install.sh",
    interpreter: "/bin/sh",
    script_env: &[("FAKE_NON_INTERACTIVE", "1")],
    cask: "fake-cask",
};

fn executable(path: &Path, script: &str) -> PathBuf {
    fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_path_buf()
}

/// Waits for `found` to answer something, for up to 30 s.
#[cfg(target_os = "macos")]
async fn eventually<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let wait = async {
        loop {
            if let Some(value) = found() {
                return value;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(30), wait)
        .await
        .expect("it happens")
}

/// A temp home, and a context whose `curl` serves `served` and whose `brew`
/// records what it was asked.
struct Rig {
    _directory: tempfile::TempDir,
    #[cfg_attr(
        not(target_os = "macos"),
        expect(
            dead_code,
            reason = "only the macOS tests that run the pipeline read it"
        )
    )]
    home: PathBuf,
    context: InstallContext,
}

fn rig(curl: &str, brew: &str) -> Rig {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let curl = executable(&directory.path().join("curl"), curl);
    let brew = executable(&directory.path().join("brew"), brew);
    let context = InstallContext::new(&home, "/usr/bin:/bin")
        .with_curl(curl)
        .with_brew(brew);
    Rig {
        _directory: directory,
        home,
        context,
    }
}

/// A `curl` that prints a script, which installs `fake` into the home it
/// runs with.
#[cfg(target_os = "macos")]
const SERVES_AN_INSTALLER: &str = r#"
echo 'mkdir -p "$HOME/.local/bin"'
echo 'echo "non-interactive=$FAKE_NON_INTERACTIVE" > "$HOME/.local/bin/fake"'
echo 'echo installed'
"#;

#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_script_way_pipes_what_curl_serves_to_the_interpreter_in_the_given_home() {
    let rig = rig(SERVES_AN_INSTALLER, "exit 1");

    let run = start_install(&PLAN, InstallWay::Script, &rig.context, None).unwrap();
    let ended = run.end().await;

    assert!(ended.succeeded(), "{ended:?}");
    assert_eq!(ended.lines, ["installed"]);
    assert_eq!(
        fs::read_to_string(rig.home.join(".local/bin/fake")).unwrap(),
        "non-interactive=1\n"
    );
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_curl_that_fails_fails_the_install_instead_of_running_an_empty_script() {
    let rig = rig(
        "echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22",
        "exit 1",
    );

    let run = start_install(&PLAN, InstallWay::Script, &rig.context, None).unwrap();
    let ended = run.end().await;

    assert!(!ended.succeeded());
    assert_eq!(
        ended.lines,
        ["curl: (22) The requested URL returned error: 404"]
    );
    assert!(!rig.home.join(".local").exists());
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_homebrew_way_runs_brew_install_cask_with_the_plans_cask() {
    let rig = rig(
        "exit 1",
        r#"echo "brew $@ home=$HOME" ; mkdir -p "$HOME/.local/bin""#,
    );

    let run = start_install(&PLAN, InstallWay::Homebrew, &rig.context, None).unwrap();
    let ended = run.end().await;

    assert!(ended.succeeded(), "{ended:?}");
    assert_eq!(
        ended.lines,
        [format!(
            "brew install --cask fake-cask home={}",
            rig.home.display()
        )]
    );
}

#[tokio::test]
async fn homebrew_without_a_brew_is_refused_before_anything_starts() {
    let context = InstallContext::new("/tmp/nobody", "/usr/bin:/bin");

    let error = start_install(&PLAN, InstallWay::Homebrew, &context, None).unwrap_err();

    assert!(matches!(error, InstallError::NoHomebrew));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn an_install_that_is_stopped_leaves_nothing_running() {
    let rig = rig(
        r#"echo 'echo $$ > "$HOME/pid.tmp"; mv "$HOME/pid.tmp" "$HOME/pid"; exec sleep 60'"#,
        "exit 1",
    );
    let run = start_install(&PLAN, InstallWay::Script, &rig.context, None).unwrap();
    let pid = eventually(|| fs::read_to_string(rig.home.join("pid")).ok()).await;

    run.stop().await;

    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    eventually(|| (!alive()).then_some(())).await;
}

#[test]
fn no_install_command_line_contains_sudo() {
    let rig = rig("exit 1", "exit 1");
    for way in [InstallWay::Script, InstallWay::Homebrew] {
        let command = install_command(&PLAN, way, &rig.context).unwrap();
        let std = command.as_std();
        let line: Vec<String> = std::iter::once(std.get_program())
            .chain(std.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect();

        assert!(
            line.iter().all(|word| !word.contains("sudo")),
            "{line:?} mentions sudo"
        );
    }
}

#[test]
fn an_installer_never_gets_the_appimage_runtimes_variables_and_keeps_its_own() {
    let rig = rig("exit 1", "exit 1");
    for way in [InstallWay::Script, InstallWay::Homebrew] {
        let command = install_command(&PLAN, way, &rig.context).unwrap();
        let envs: Vec<_> = command.as_std().get_envs().collect();

        for name in ensemblr_base::appimage::LEAKED {
            assert!(envs.contains(&(name.as_ref(), None)), "{way:?}: {name}");
        }
        assert!(envs.contains(&("HOME".as_ref(), Some(rig.context.home.as_os_str()))));
        assert!(envs.contains(&("PATH".as_ref(), Some("/usr/bin:/bin".as_ref()))));
        assert_eq!(
            envs.contains(&("FAKE_NON_INTERACTIVE".as_ref(), Some("1".as_ref()))),
            way == InstallWay::Script
        );
    }
}

#[test]
fn the_command_a_person_would_type_names_the_script_or_the_cask() {
    assert_eq!(
        PLAN.command_line(InstallWay::Script),
        "curl -fsSL https://example.test/install.sh | sh"
    );
    assert_eq!(
        PLAN.command_line(InstallWay::Homebrew),
        "brew install --cask fake-cask"
    );
}

#[test]
fn an_update_follows_the_installer_the_resolved_program_came_from() {
    for path in [
        "/opt/homebrew/Caskroom/fake-cask/1.4.0/fake",
        "/usr/local/Caskroom/fake-cask/1.4.0/bin/fake",
    ] {
        assert_eq!(PLAN.update_way(Path::new(path)), InstallWay::Homebrew);
    }
    for path in [
        "/home/user/.local/bin/fake",
        "/opt/homebrew/bin/fake",
        "/opt/homebrew/Caskroom/other/1.4.0/fake",
        "/opt/homebrew/Caskroom/fake-cask-beta/1.4.0/fake",
        "/opt/homebrew/lib/node_modules/fake-cask/bin/fake",
    ] {
        assert_eq!(PLAN.update_way(Path::new(path)), InstallWay::Script);
    }
}

#[tokio::test]
async fn ensemblr_variables_are_removed_from_an_installers_environment_and_others_stay() {
    let mut command = tokio::process::Command::new("/bin/sh");
    command
        .args(["-c", r#"echo "${ENSEMBLR_SECRET-unset} ${KEEP_ME-unset}""#])
        .env("ENSEMBLR_SECRET", "leaked")
        .env("KEEP_ME", "kept");

    remove_ensemblr(
        &mut command,
        ["ENSEMBLR_SECRET", "KEEP_ME"].map(std::ffi::OsString::from),
    );
    let output = command.output().await.unwrap();

    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "unset kept");
}
