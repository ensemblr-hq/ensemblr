//! Where the user's `muse` keeps its login and its skills when their login
//! shell moved them and the daemon, started by launchd or systemd, has other
//! paths: every Task's reach and the Skills list go by the login shell's
//! (ADR 0323).
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use concierge_client::Client;
use concierge_core::{AccessLevel, ApprovalMode, Harness};
use concierge_daemon::{Config, Daemon};
use ensemblr_codex::Codex;
use ensemblr_muse::Muse;
use ensemblr_sandbox::Sandbox;

/// Names the made-up home for the run of this binary that has the daemon's
/// variables.
const INSIDE: &str = "CONCIERGE_TEST_MUSE_FOLDERS";

/// Writes `text` to the program `path` and makes it one that runs.
fn write_program(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Writes a made-up login and a skill named `name` below `base`, as `muse`
/// keeps them in the `config` and `data` folders there.
fn write_muse(base: &Path, name: &str) {
    let skill = base.join("data/muse/skills").join(name);
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), format!("---\nname: {name}\n---\n")).unwrap();
    let config = base.join("config/muse");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("made-up-login.json"), "{}").unwrap();
}

#[test]
fn a_login_shell_that_moved_muses_folders_wins_over_the_daemons_paths() {
    if env::var_os(INSIDE).is_some() {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(directory.path()).unwrap();
    let home = root.join("home");
    let [shells, daemons] = ["from-shell", "from-daemon"].map(|name| home.join(name));
    write_muse(&shells, "shells-skill");
    write_muse(&daemons, "daemons-skill");
    fs::write(home.join("made-up-login-notes.md"), "").unwrap();
    for name in ["muse", "codex"] {
        write_program(&home.join("bin").join(name), "#!/bin/sh\nexit 1\n");
    }
    let shell = root.join("shell");
    write_program(
        &shell,
        &format!(
            "#!/bin/sh\nexport XDG_CONFIG_HOME='{0}/config' XDG_DATA_HOME='{0}/data' PATH=\"{1}/bin:$PATH\"\n\
             for last; do :; done\nexec /bin/sh -c \"$last\"\n",
            shells.display(),
            home.display(),
        ),
    );

    let run = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "muse_folders::with_the_daemons_paths",
            "--nocapture",
        ])
        .env(INSIDE, &root)
        .env("SHELL", &shell)
        .env("XDG_CONFIG_HOME", daemons.join("config"))
        .env("XDG_DATA_HOME", daemons.join("data"))
        .output()
        .unwrap();

    let said = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(said.contains("1 passed"), "{said}");
}

/// The half of the test above that runs with the daemon's variables.
#[tokio::test(flavor = "multi_thread")]
async fn with_the_daemons_paths() {
    let Some(root) = env::var_os(INSIDE).map(PathBuf::from) else {
        return;
    };
    let home = root.join("home");
    let muse = Muse::locate().await.unwrap();
    assert_eq!(muse.program(), home.join("bin/muse"));
    let socket = root.join("run/daemon.sock");
    let data = root.join("data");
    fs::create_dir(&data).unwrap();
    let sandbox = Sandbox::new("/nowhere/bwrap".into(), "/nowhere/init".into());
    let config = Config::new(&socket, &data, &home, None)
        .with_muse(muse)
        .with_codex(Codex::at(home.join("bin/codex")))
        .with_sandbox(Ok(sandbox));
    let daemon = Daemon::start(config).unwrap();
    let client = Client::connect(&socket, "concierge-daemon tests")
        .await
        .unwrap();

    let listed = client.skills().await.unwrap().harnesses;
    let muses = listed
        .iter()
        .find(|skills| skills.harness == Harness::Muse)
        .unwrap();
    let names: Vec<&str> = muses.skills.iter().map(|skill| &*skill.name).collect();
    assert_eq!(names, ["shells-skill"]);

    for (harness, reads_login) in [(Harness::Muse, true), (Harness::Codex, false)] {
        let task = client
            .create_task_on(
                Some(harness),
                Some(AccessLevel::HomeAccess),
                Some(ApprovalMode::Ask),
                None,
                Vec::new(),
                None,
            )
            .await
            .unwrap();
        let found = client
            .find_files(task.id, "made-up-login", 50)
            .await
            .unwrap();
        let paths: Vec<_> = found.into_iter().map(|found| found.path).collect();
        assert!(
            paths.contains(&home.join("made-up-login-notes.md")),
            "{paths:?}"
        );
        let login = home.join("from-shell/config/muse/made-up-login.json");
        assert_eq!(
            paths.contains(&login),
            reads_login,
            "{harness:?}: {paths:?}"
        );
    }
    daemon.shutdown().await;
}
