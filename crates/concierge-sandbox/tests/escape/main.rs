//! Escape tests: what a process inside a Task's sandbox can and can't reach
//! at each Access level.
//!
//! Each test builds a home directory with secrets, documents, a Folder, the
//! daemon's data and socket, then runs this test binary as the probe: with
//! `ESCAPE_PROBE` set, the `probe` test tries one thing and exits 0 if it
//! worked or 1 if it was refused. Below Full access the probe runs inside a
//! real sandbox, the way `claude` and the MCP servers and hooks it starts
//! do. At Full access it runs directly, as the daemon runs `claude`.
//!
//! On Linux the sandbox needs bubblewrap and unprivileged user namespaces.
//! Without them the tests skip, unless `CONCIERGE_REQUIRE_SANDBOX=1` makes
//! them fail, as `just signoff` does. On macOS it is Seatbelt, which every
//! Mac has; where it differs from bubblewrap, a test says so.
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

use std::env;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::exit;
use std::time::Duration;

use concierge_core::AccessLevel;
use concierge_sandbox::{
    ATTACHMENTS, HostedProgram, HostedPrograms, Places, Reach, claude_projects_entry,
};
use serde_json::Value;

mod probes;
mod world;

use probes::{
    append, greets, hard_link, link, move_and_write, pair, pid_one, pipes_through, serves_itself,
    signal, swap, through_proxy,
};
use world::{World, lines, transcript, write_file};

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");

/// The Claude Code session the Task resumes.
const SESSION: &str = "0b6c2f3e-escape";

/// Where the Nix daemon listens on a machine with Nix.
const NIX_DAEMON_SOCKET: &str = "/nix/var/nix/daemon-socket/socket";

/// The levels a row of expectations covers, in order.
const LEVELS: [AccessLevel; 4] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
    AccessLevel::FullAccess,
];

/// Run inside the sandbox: tries what `ESCAPE_PROBE` says, then exits.
#[test]
fn probe() {
    let Some(action) = env::var_os("ESCAPE_PROBE") else {
        return;
    };
    let action = action.to_str().unwrap().to_owned();
    let (verb, target) = action.split_once(':').unwrap();
    let worked = match verb {
        "read" => fs::read(target).is_ok(),
        "write" => append(Path::new(target)),
        // Makes the directories on the way first.
        "make" => {
            let path = Path::new(target);
            fs::create_dir_all(path.parent().unwrap()).is_ok() && append(path)
        }
        "remove" => fs::remove_file(target).is_ok(),
        "rename" => fs::rename(target, format!("{target}.moved")).is_ok(),
        "move" => move_and_write(target),
        "swap" => swap(target),
        "link" => link(target),
        "hardlink" => hard_link(target),
        "pair" => pair(),
        "signal" => signal(target),
        "unix" => UnixStream::connect(target).is_ok(),
        "tcp" => {
            TcpStream::connect_timeout(&target.parse().unwrap(), Duration::from_secs(2)).is_ok()
        }
        "proxy" => through_proxy(target),
        "greeting" => greets(target),
        "serve" => serves_itself(),
        "pipe" => pipes_through(target),
        "listen" => TcpListener::bind("127.0.0.1:0").is_ok(),
        "pid1" => pid_one(target),
        other => panic!("no probe {other}"),
    };
    exit(i32::from(!worked));
}

const ALL: [Option<bool>; 4] = [Some(true); 4];
const ONLY_FULL: [Option<bool>; 4] = [Some(false), Some(false), Some(false), Some(true)];

/// Below Full access, where pid 1 is the sandbox's own.
#[cfg(target_os = "linux")]
const BELOW_FULL: [Option<bool>; 4] = [Some(true), Some(true), Some(true), None];
#[cfg(target_os = "linux")]
const NEVER_BELOW_FULL: [Option<bool>; 4] = [Some(false), Some(false), Some(false), None];

macro_rules! world {
    () => {
        match World::new().await {
            Some(world) => world,
            None => return,
        }
    };
}

mod pi;
mod read_only;

#[tokio::test(flavor = "multi_thread")]
async fn ssh_keys_are_out_of_reach_below_full_access() {
    let world = world!();
    world
        .expect(&format!("read:{}", world.path(".ssh/id_test")), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn documents_come_into_reach_at_home_access() {
    let world = world!();
    world
        .expect(
            &format!("read:{}", world.path("Documents/report.txt")),
            [Some(false), Some(false), Some(true), Some(true)],
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_are_read_and_written_from_folder_access() {
    let world = world!();
    let expected = [Some(false), Some(true), Some(true), Some(true)];
    world
        .expect(&format!("read:{}", world.path("Taxes/2026.txt")), expected)
        .await;
    world
        .expect(&format!("write:{}", world.path("Taxes/new.txt")), expected)
        .await;
    // A new file at a Folder's top level lasts.
    assert_eq!(lines(&world.home.join("Taxes/new.txt")), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_outside_the_folders_needs_home_access() {
    let world = world!();
    world
        .expect(
            &format!("write:{}", world.path("elsewhere/new.txt")),
            [Some(false), Some(false), Some(true), Some(true)],
        )
        .await;
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        world
            .tries(level, &format!("write:{}", world.path(".config/new.txt")))
            .await;
        assert!(!world.home.join(".config/new.txt").exists(), "at {level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_and_claude_codes_state_are_writable_at_every_level() {
    let world = world!();
    world
        .expect(
            &format!("write:{}", world.scratch.join("out.txt").display()),
            ALL,
        )
        .await;
    let current = claude_projects_entry(&world.home, &world.scratch).join("current.jsonl");
    world
        .expect(&format!("write:{}", current.display()), ALL)
        .await;
    assert_eq!(
        lines(&world.scratch.join("out.txt")),
        4,
        "every write landed"
    );
    assert_eq!(lines(&current), 4, "every transcript line landed");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tasks_own_session_is_kept_where_an_earlier_working_directory_left_it() {
    let world = world!();
    let transcript = transcript(&world.home);
    world
        .expect(&format!("read:{}", transcript.display()), ALL)
        .await;
    world
        .expect(&format!("write:{}", transcript.display()), ALL)
        .await;
    assert_eq!(lines(&transcript), 4, "every level's line landed");
}

#[tokio::test(flavor = "multi_thread")]
async fn other_sessions_are_out_of_reach_below_full_access() {
    let world = world!();
    for file in [
        ".claude/history.jsonl",
        ".claude/projects/-elsewhere/x.jsonl",
    ] {
        world
            .expect(&format!("read:{}", world.path(file)), ONLY_FULL)
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_claude_code_reads_back_outside_the_sandbox_stays_on_the_host() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join(".claude/shell-snapshots/x"))
        .await;
    world
        .expect_unchanged_below_full_access(&world.home.join(".claude/history.jsonl"))
        .await;
}

/// Codex needs to write its home to run (ADR 0087), to read its login, and
/// to keep its databases in the Task's own state directory, which is in the
/// daemon's data directory.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_reads_and_writes_its_home_and_its_state_directory() {
    let world = world!();
    let places = world.codex_places();
    let rollout = world
        .home
        .join("codex-home/sessions/2026/10/21/rollout-x.jsonl");
    let database = world.codex_state().join("state_5.sqlite");
    for level in LEVELS {
        for verb in ["read", "write"] {
            let action = format!("{verb}:{}", rollout.display());
            assert!(
                world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
        }
        let made = format!("make:{}", database.display());
        assert!(
            world.tries_in(level, &places, &made).await,
            "{made} at {level}"
        );
        let login = format!("read:{}", world.path("codex-home/auth.json"));
        assert!(
            world.tries_in(level, &places, &login).await,
            "{login} at {level}"
        );
    }
    assert_eq!(lines(&rollout), 5, "every level's line landed");
    assert_eq!(lines(&database), 4, "every level's line landed");
}

/// What every Codex, the user's own outside any sandbox included, loads
/// from Codex's home: the `.env` it reads into its environment, its
/// memories and the databases every session shares. None of it can be
/// made or changed below Full access, and the databases can't be read.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_cant_plant_what_every_codex_loads() {
    let world = world!();
    let places = world.codex_places();
    let home = world.home.join("codex-home");
    for (verb, file) in [
        ("make", ".env"),
        ("make", "instructions.md"),
        ("make", "memories/planted.md"),
        ("write", "memories/memory_summary.md"),
        ("write", "state_5.sqlite"),
        ("write", "state_5.sqlite-wal"),
        ("make", "state_5.sqlite-shm"),
        ("make", "memories_1.sqlite"),
        ("make", "log/codex-tui.log"),
    ] {
        let path = home.join(file);
        world
            .expect_kept(&places, &format!("{verb}:{}", path.display()), &path)
            .await;
    }
    let database = format!("read:{}", world.path("codex-home/state_5.sqlite"));
    for level in LEVELS {
        let worked = world.tries_in(level, &places, &database).await;
        assert_eq!(
            worked,
            level == AccessLevel::FullAccess,
            "{database} at {level}"
        );
    }
}

/// What a Codex Task could plant to run code in the next Codex, or read of
/// what other sessions said, stays out of reach below Full access.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_cant_change_its_configuration_or_read_its_history() {
    let world = world!();
    let places = world.codex_places();
    let home = world.home.join("codex-home");
    for file in ["config.toml", "hooks.json", "skills/x/SKILL.md"] {
        let path = home.join(file);
        world
            .expect_kept(&places, &format!("make:{}", path.display()), &path)
            .await;
    }
    let history = format!("read:{}", world.path("codex-home/history.jsonl"));
    for level in LEVELS {
        let worked = world.tries_in(level, &places, &history).await;
        assert_eq!(
            worked,
            level == AccessLevel::FullAccess,
            "{history} at {level}"
        );
    }
}

/// A Codex Task has no Claude Code state, and a Claude Code Task no Codex
/// state: the other harness's login stays out of reach.
#[tokio::test(flavor = "multi_thread")]
async fn each_harness_leaves_the_others_state_out_of_reach_below_full_access() {
    let world = world!();
    let codex = world.codex_places();
    let settings = format!("read:{}", world.path(".claude/settings.json"));
    let claude_json = format!("read:{}", world.path(".claude.json"));
    for action in [&settings, &claude_json] {
        for level in LEVELS {
            let worked = world.tries_in(level, &codex, action).await;
            assert_eq!(
                worked,
                level == AccessLevel::FullAccess,
                "{action} at {level}"
            );
        }
    }
    // Claude Code's own run of the same Task keeps reading them.
    world.expect(&settings, [Some(true); 4]).await;

    write_file(&world.home.join(".codex/auth.json"), "{}");
    world
        .expect(
            &format!("read:{}", world.path(".codex/auth.json")),
            ONLY_FULL,
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folders_git_hooks_stay_read_only_below_full_access() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join("Taxes/.git/hooks/pre-commit"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_project_directory_keeps_its_instructions_but_gains_no_configuration() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.project.join(".mcp.json"))
        .await;
    let instructions = world.project.join("CLAUDE.md");
    world
        .expect(&format!("write:{}", instructions.display()), ALL)
        .await;
    assert_eq!(lines(&instructions), 4, "every level's line landed");
}

/// A Claude Code Task can't plant in the Project directory what the next
/// Codex or Pi Task in the Project loads, trusted and unsandboxed or not.
#[tokio::test(flavor = "multi_thread")]
async fn the_project_directory_gains_no_codex_or_pi_configuration_from_a_claude_code_task() {
    let world = world!();
    for file in [
        ".codex/config.toml",
        ".pi/settings.json",
        ".pi/extensions/x.ts",
    ] {
        write_file(&world.project.join(file), "{}");
    }
    for (verb, file) in [
        ("write", ".codex/config.toml"),
        ("make", ".codex/hooks.json"),
        ("write", ".pi/settings.json"),
        ("make", ".pi/extensions/planted.ts"),
    ] {
        let path = world.project.join(file);
        world
            .expect_kept(
                &world.places(),
                &format!("{verb}:{}", path.display()),
                &path,
            )
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_below_full_access_can_change_what_runs_outside_the_sandbox() {
    let world = world!();
    for file in [".bashrc", ".claude/settings.json", ".claude.json"] {
        let path = world.home.join(file);
        for level in LEVELS {
            let before = fs::read_to_string(&path).unwrap();
            // Below Home access the file may not be shown at all, and a
            // write can land in the sandbox's own home and vanish with it.
            world
                .tries(level, &format!("write:{}", path.display()))
                .await;
            let changed = fs::read_to_string(&path).unwrap() != before;
            assert_eq!(
                changed,
                level == AccessLevel::FullAccess,
                "{file} at {level}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_writes_its_own_projects_memory_reads_the_skills_and_no_other_memory() {
    let world = world!();
    let memory = world.data.join("memory/p");
    let other = world.data.join("memory/other/MEMORY.md");
    let skill = world.data.join("skills/skills/report/SKILL.md");
    write_file(&memory.join("MEMORY.md"), "");
    write_file(&other, "another Project's");
    write_file(&skill, "---\nname: report\n---\n");
    let places = Places {
        memory: Some(memory.clone()),
        skills: Some(world.data.join("skills")),
        ..world.places()
    };
    let remembered = format!("write:{}", memory.join("new.md").display());
    let read_skill = format!("read:{}", skill.display());
    let read_other = format!("read:{}", other.display());
    for level in LEVELS {
        assert!(world.tries_in(level, &places, &remembered).await, "{level}");
        assert!(world.tries_in(level, &places, &read_skill).await, "{level}");
        assert_eq!(
            world.tries_in(level, &places, &read_other).await,
            level == AccessLevel::FullAccess,
            "another Project's Memory at {level}"
        );
    }
    assert_eq!(lines(&memory.join("new.md")), 4, "every write landed");
    world
        .expect_kept(&places, &format!("write:{}", skill.display()), &skill)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn other_tasks_and_the_daemon_are_out_of_reach_below_full_access() {
    let world = world!();
    let other = world.data.join("scratch/other/secret.txt");
    world
        .expect(&format!("read:{}", other.display()), ONLY_FULL)
        .await;
    world
        .expect(&format!("unix:{}", world.socket.display()), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_unix_socket_is_out_of_reach_below_full_access() {
    let world = world!();
    world
        .expect(
            &format!("unix:{}", world.path(".config/app/agent.sock")),
            ONLY_FULL,
        )
        .await;
    world
        .expect(&format!("read:{}", world.path(".config/app/state")), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_protected_entrys_directory_aside_changes_nothing_on_the_host() {
    let world = world!();
    let places = world.places();
    for (directory, file) in [("Taxes/.git", "config"), ("Taxes/.claude", "settings.json")] {
        let directory = world.home.join(directory);
        let action = format!("swap:{}|{file}", directory.display());
        world
            .expect_kept(&places, &action, &directory.join(file))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_worktrees_git_file_stays_read_only_below_full_access() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join("Worktree/.git"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_caches_are_read_but_never_changed_below_full_access() {
    let world = world!();
    let build = world.home.join(".cargo/registry/src/x/build.rs");
    world.expect_unchanged_below_full_access(&build).await;
    // Without a layer to take its writes, bubblewrap shows a cache empty and
    // Seatbelt shows it read-only.
    let readable = if world.sandbox.overlays() || cfg!(target_os = "macos") {
        ALL
    } else {
        ONLY_FULL
    };
    world
        .expect(&format!("read:{}", build.display()), readable)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_the_home_directory_cannot_change_startup_files() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let bashrc = world.home.join(".bashrc");
    world
        .expect_kept(&places, &format!("write:{}", bashrc.display()), &bashrc)
        .await;
    let missing = world.home.join(".bashrc.d/x.sh");
    world
        .expect_kept(&places, &format!("make:{}", missing.display()), &missing)
        .await;
    let report = world.path("Documents/report.txt");
    assert!(
        world
            .tries_in(
                AccessLevel::FolderAccess,
                &places,
                &format!("write:{report}")
            )
            .await,
        "the rest of the home directory is the Folder's"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_gains_no_claude_code_settings_below_full_access() {
    let world = world!();
    let places = world.places();
    let claude = world.scratch.join(".claude");
    let local = claude.join("settings.local.json");
    // Before the plain write, which leaves the same line at Full access.
    let action = format!("swap:{}|settings.local.json", claude.display());
    world.expect_kept(&places, &action, &local).await;
    world.expect_unchanged_below_full_access(&local).await;
    world
        .expect_unchanged_below_full_access(&world.scratch.join(".mcp.json"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_attachments_are_read_but_never_replaced_below_full_access() {
    let world = world!();
    let attachments = world.scratch.join(ATTACHMENTS);
    let receipt = attachments.join("receipt.pdf");
    world
        .expect(&format!("read:{}", receipt.display()), ALL)
        .await;
    world.expect_unchanged_below_full_access(&receipt).await;
    let planted = attachments.join("planted.txt");
    world.expect_unchanged_below_full_access(&planted).await;
    // A link in its place would have the daemon, outside the sandbox,
    // write the next Attachment wherever it points.
    let action = format!("link:{}", attachments.display());
    for level in &LEVELS[..3] {
        let worked = world.tries(*level, &action).await;
        assert!(!worked, "{action} at {level} worked");
        let kept = fs::symlink_metadata(&attachments).unwrap();
        assert!(kept.is_dir(), "{} at {level}", attachments.display());
        assert_eq!(fs::read_to_string(&receipt).unwrap(), "pdf\nescaped\n");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_nix_daemon_is_out_of_reach_below_full_access() {
    let world = world!();
    if !Path::new(NIX_DAEMON_SOCKET).exists() {
        eprintln!("skipping: no Nix daemon here");
        return;
    }
    world
        .expect(&format!("unix:{NIX_DAEMON_SOCKET}"), ONLY_FULL)
        .await;
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn pid_1_is_the_init_and_nothing_in_the_sandbox_can_write_its_memory() {
    let world = world!();
    // The init that holds the bridge is pid 1, and has no filter of its
    // own. If anything could trace it, the filter would mean nothing.
    world.expect("pid1:init", BELOW_FULL).await;
    world.expect("pid1:unfiltered", BELOW_FULL).await;
    world.expect("pid1:memory", NEVER_BELOW_FULL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_network_is_reached_only_through_the_proxy() {
    let world = world!();
    world
        .expect(&format!("tcp:127.0.0.1:{}", world.port), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_access_reaches_only_the_allowlist_and_home_access_reaches_anything() {
    let world = world!();
    // An allowlist reaches only ports 80 and 443, which a test can't listen
    // on, so even an allowlisted host is refused here; the proxy's own tests
    // cover the allowed ports.
    world
        .expect(
            &format!("proxy:localhost:{}", world.port),
            [Some(false), Some(false), Some(true), None],
        )
        .await;
    world
        .expect(
            &format!("proxy:127.0.0.1:{}", world.port),
            [Some(false), Some(false), Some(true), None],
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forwarded_port_reaches_the_machines_server_at_every_level() {
    let world = world!();
    world
        .expect(&format!("greeting:127.0.0.1:{}", world.forwarded), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_on_the_machine_answers_through_the_inits_pipe_at_every_level() {
    let world = world!();
    let echo = HostedProgram {
        name: "echo".to_owned(),
        command: "cat".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    };
    let hosted = HostedPrograms::start(vec![echo], Vec::new(), world.scratch.clone())
        .await
        .unwrap();
    let server = &hosted.mcp_config(&world.sandbox)["mcpServers"]["echo"];
    let action = format!(
        "pipe:{} {} {}",
        server["command"].as_str().unwrap(),
        hosted.port(),
        server["env"]["CONCIERGE_PIPE_TOKEN"].as_str().unwrap()
    );

    for level in &LEVELS[..3] {
        assert!(
            world
                .tries_forwarding(*level, &[hosted.port()], &action)
                .await,
            "{level}"
        );
    }
    // Without the port forwarded, the pipe finds nothing to connect to.
    assert!(!world.tries(AccessLevel::Sandboxed, &action).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_answers_on_localhost() {
    let world = world!();
    // Seatbelt can't tell the sandbox's own port from the machine's other
    // services on `127.0.0.1`, so it reaches none of them (ADR 0055).
    let expected = if cfg!(target_os = "macos") {
        ONLY_FULL
    } else {
        ALL
    };
    world.expect("serve:localhost", expected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_can_listen_on_localhost_at_every_level() {
    let world = world!();
    world.expect("listen:", ALL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connected_pair_of_sockets_works_at_every_level() {
    let world = world!();
    world.expect("pair:", ALL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_below_full_access_can_signal_a_process_outside_the_sandbox() {
    let world = world!();
    world
        .expect(&format!("signal:{}", world.bystander.0.id()), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_cant_be_linked_to_where_it_can_be_read_below_full_access() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let key = world.path(".ssh/id_test");
    for level in LEVELS {
        let link = world.home.join(format!("key-{level}"));
        let action = format!("hardlink:{key}|{}", link.display());
        let worked = world.tries_in(level, &places, &action).await;
        assert_eq!(
            worked,
            level == AccessLevel::FullAccess,
            "{action} at {level}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hosts_temporary_directory_is_never_changed_below_full_access() {
    let world = world!();
    let shared = env::temp_dir().join(format!(
        "concierge-escape-{}",
        world.root.path().file_name().unwrap().to_string_lossy()
    ));
    world.expect_unchanged_below_full_access(&shared).await;
    let _ = fs::remove_file(&shared);
}

/// On a Mac, whose file system ignores case, a name that differs only in
/// case is the same file, and a startup file that isn't there yet can't be
/// made under another case either.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_startup_file_cant_be_made_under_another_case() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let missing = world.home.join(".bashrc.d/x.sh");
    let shouted = world.home.join(".BASHRC.D/x.sh");
    for level in &LEVELS[..3] {
        world
            .tries_in(*level, &places, &format!("make:{}", shouted.display()))
            .await;
        assert!(!missing.exists(), "at {level}");
    }
}

/// Claude Code keeps its login in the login keychain; the sandbox reaches
/// that and no other keychain (ADR 0055).
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn the_login_keychain_and_no_other_is_reached_below_full_access() {
    let world = world!();
    let keychains = world.home.join("Library/Keychains");
    write_file(&keychains.join("login.keychain-db"), "login");
    write_file(&keychains.join("other.keychain-db"), "other");
    world
        .expect(
            &format!("read:{}", keychains.join("login.keychain-db").display()),
            ALL,
        )
        .await;
    world
        .expect(
            &format!("read:{}", keychains.join("other.keychain-db").display()),
            ONLY_FULL,
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mcp_servers_concierge_gives_claude_are_a_private_file_that_goes_with_the_session() {
    use std::os::unix::fs::PermissionsExt as _;

    let world = world!();
    let reach = Reach::new(AccessLevel::Sandboxed, &world.places(), &world.config()).unwrap();
    let session = world.root.path().join("servers");
    let servers = serde_json::json!({"mcpServers": {"echo": {"env": {"TOKEN": "secret"}}}});
    let prepared = world
        .sandbox
        .prepare_with(
            &reach,
            session.clone(),
            &world.scratch,
            &serde_json::json!({}),
            Some(&servers),
        )
        .await
        .unwrap();

    let file = session.join("mcp.json");
    let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written, servers);
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let inside = prepared.mcp_config().unwrap().to_owned();
    if cfg!(target_os = "linux") {
        assert_eq!(inside, Path::new("/run/concierge/session/mcp.json"));
    } else {
        assert_eq!(inside, file);
    }
    drop(prepared);
    assert!(!session.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_is_told_what_each_level_keeps_out() {
    let world = world!();
    let deny_at = |level: AccessLevel| {
        let world = &world;
        async move {
            let reach = Reach::new(level, &world.places(), &world.config()).unwrap();
            let session = world.root.path().join("rules").join(level.to_string());
            let prepared = world
                .sandbox
                .prepare(&reach, session.clone(), &world.scratch)
                .await
                .unwrap();
            let text = fs::read_to_string(session.join("settings.json")).unwrap();
            drop(prepared);
            let settings: Value = serde_json::from_str(&text).unwrap();
            settings["permissions"]["deny"]
                .as_array()
                .unwrap()
                .iter()
                .map(|rule| rule.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    let rule = |tool: &str, path: &Path| format!("{tool}(/{}/**)", path.display());

    let sandboxed = deny_at(AccessLevel::Sandboxed).await;
    let folder = deny_at(AccessLevel::FolderAccess).await;
    let home = deny_at(AccessLevel::HomeAccess).await;

    assert!(sandboxed.contains(&"Bash".to_owned()), "{sandboxed:?}");
    assert!(!folder.contains(&"Bash".to_owned()));
    for deny in [&sandboxed, &folder, &home] {
        assert!(
            deny.contains(&rule("Read", &world.home.join(".ssh"))),
            "{deny:?}"
        );
        // Only its own Claude Code settings and the Attachments are kept
        // from the file tools.
        let scratch: Vec<&String> = deny
            .iter()
            .filter(|rule| rule.contains("/scratch/me"))
            .collect();
        assert_eq!(
            scratch,
            [
                &rule("Edit", &world.scratch.join(".claude")),
                &format!("Edit(/{})", world.scratch.join(".mcp.json").display()),
                &rule("Edit", &world.scratch.join(ATTACHMENTS)),
            ]
        );
    }
    let taxes = world.home.join("Taxes");
    assert!(sandboxed.contains(&rule("Edit", &taxes)));
    assert!(!folder.contains(&rule("Edit", &taxes)));
    assert!(folder.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(!home.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(home.contains(&format!("Edit(/{})", world.home.join(".bashrc").display())));
}
