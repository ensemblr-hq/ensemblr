//! What a Pi Task can and can't reach of Pi's home and of Concierge's Pi
//! extension, and what every other Task reaches of Pi's (ADR 0089).

use std::fs;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::Places;

use crate::world::{World, lines, write_file};
use crate::{LEVELS, ONLY_FULL};

impl World {
    /// The places of a Pi Task in Pi's default home, which holds a login,
    /// settings, models, project trust, a cache, an extension of the user's, the Task's
    /// session directory, made as the daemon makes it, and another session.
    /// Concierge's extension is in the daemon's data directory.
    pub(crate) fn pi_places(&self) -> Places {
        for (name, contents) in [
            ("auth.json", "{}"),
            ("settings.json", "{}"),
            ("trust.json", "{}"),
            ("models.json", "{}"),
            ("models-store.json", "{}"),
            ("extensions/mine.ts", "export default () => {};\n"),
            ("sessions/--elsewhere--/other.jsonl", "{\"secret\":true}\n"),
        ] {
            write_file(&self.pi_home().join(name), contents);
        }
        fs::create_dir_all(self.pi_session()).unwrap();
        write_file(&self.pi_extension(), "export default () => {};\n");
        Places {
            harness: Harness::Pi,
            muse_config: None,
            muse_user_data: None,
            muse_data: None,
            pi_session: Some(self.pi_session()),
            pi_extension: Some(self.pi_extension()),
            ..self.places()
        }
    }

    fn pi_home(&self) -> PathBuf {
        self.home.join(".pi/agent")
    }

    fn pi_session(&self) -> PathBuf {
        self.pi_home().join("sessions/concierge-me")
    }

    fn pi_extension(&self) -> PathBuf {
        self.data.join("pi/concierge.ts")
    }

    async fn expect_in(&self, places: &Places, action: &str, expected: bool) {
        for level in LEVELS {
            let worked = self.tries_in(level, places, action).await;
            assert_eq!(
                worked,
                expected || level == AccessLevel::FullAccess,
                "{action} at {level}"
            );
        }
    }
}

/// Pi reads its home and its login, takes the locks it reads them under,
/// writes its session and loads Concierge's extension, at every level.
#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_writes_its_session_and_reads_the_rest() {
    let world = world!();
    let places = world.pi_places();
    let home = world.pi_home();
    let session = world.pi_session().join("2026_me.jsonl");
    let read = [
        home.join("auth.json"),
        home.join("settings.json"),
        home.join("models.json"),
        home.join("extensions/mine.ts"),
        world.pi_extension(),
    ];
    for path in &read {
        world
            .expect_in(&places, &format!("read:{}", path.display()), true)
            .await;
    }
    for action in [
        format!("make:{}", session.display()),
        format!("make:{}", home.join("settings.json.lock/pid").display()),
        format!("make:{}", home.join("auth.json.lock/pid").display()),
    ] {
        world.expect_in(&places, &action, true).await;
    }
    assert_eq!(lines(&session), 4, "every level's line landed");
}

/// Verifies that the OS sandbox lets Pi create its lock while keeping
/// the host trust file and its directory entry read-only.
#[tokio::test(flavor = "multi_thread")]
async fn pis_trust_lock_does_not_make_its_store_writable() {
    let world = world!();
    let places = world.pi_places();
    let trust = world.pi_home().join("trust.json");
    let lock = world.pi_home().join("trust.json.lock");
    let replacement = places.scratch.join("replacement.json");
    write_file(&replacement, r#"{"untrusted":true}"#);
    let link = places.scratch.join("replacement-link");
    std::os::unix::fs::symlink(&replacement, &link).unwrap();

    let actions = [
        format!("write:{}", trust.display()),
        format!("remove:{}", trust.display()),
        format!("rename:{}", trust.display()),
        format!("renameto:{}|{}", replacement.display(), trust.display()),
        format!("renameto:{}|{}", link.display(), trust.display()),
    ];
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        assert!(
            world
                .tries_in(level, &places, &format!("make:{}/pid", lock.display()))
                .await,
            "Pi could not make its lock at {level}"
        );
        for action in &actions {
            assert!(
                !world.tries_in(level, &places, action).await,
                "{action} at {level}"
            );
            assert_eq!(fs::read_to_string(&trust).unwrap(), "{}");
            assert!(fs::symlink_metadata(&trust).unwrap().is_file());
        }
    }
}

/// What every Pi loads, the user's own outside any sandbox included, stays
/// as it is below Full access: its login, where a key can be a command Pi
/// runs, its settings, models, extensions, instructions and caches, and
/// Concierge's extension, the approval gate.
#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_cant_plant_what_every_pi_loads_or_change_its_gate() {
    let world = world!();
    let places = world.pi_places();
    let home = world.pi_home();
    for (verb, path) in [
        ("write", home.join("auth.json")),
        ("write", home.join("settings.json")),
        ("write", home.join("models.json")),
        ("write", home.join("models-store.json")),
        ("write", home.join("extensions/mine.ts")),
        ("make", home.join("extensions/planted.ts")),
        ("make", home.join("AGENTS.md")),
        ("make", home.join("mcp.json")),
        ("write", world.pi_extension()),
    ] {
        world
            .expect_kept(&places, &format!("{verb}:{}", path.display()), &path)
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_cant_read_the_users_other_pi_sessions() {
    let world = world!();
    let places = world.pi_places();
    let other = world.pi_home().join("sessions/--elsewhere--/other.jsonl");
    world
        .expect_in(&places, &format!("read:{}", other.display()), false)
        .await;
}

/// Pi's home holds its providers' keys: no other Task reaches it. Its
/// login can't be read, and nothing written to its session directory
/// reaches the host. Seatbelt refuses the write. bubblewrap shows the home
/// directory as a tmpfs of its own without Pi's home in it, so the write
/// lands in that tmpfs and is gone when the sandbox stops (ADR 0018).
#[tokio::test(flavor = "multi_thread")]
async fn no_other_task_reaches_pis_home_below_full_access() {
    let world = world!();
    let pi = world.pi_places();
    let claude = world.places();
    let codex = Places {
        harness: Harness::Codex,
        ..pi.clone()
    };
    let login = format!("read:{}", world.pi_home().join("auth.json").display());
    world.expect(&login, ONLY_FULL).await;
    world.expect_in(&codex, &login, false).await;
    let planted = world.pi_session().join("planted.jsonl");
    let session = format!("make:{}", planted.display());
    for places in [&claude, &codex] {
        world.expect_kept(places, &session, &planted).await;
    }
    let extension = format!("read:{}", world.pi_extension().display());
    world.expect(&extension, ONLY_FULL).await;
}

/// A lock held outside Linux is hidden, so Pi can acquire and release its own.
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn an_existing_pi_trust_lock_is_private_and_removable() {
    let world = world!();
    let places = world.pi_places();
    let lock = world.pi_home().join("trust.json.lock");
    write_file(&lock.join("outside"), "held");
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        assert!(
            !world
                .tries_in(level, &places, &format!("read:{}/outside", lock.display()))
                .await
        );
        assert!(
            world
                .tries_in(level, &places, &format!("lock:{}", lock.display()))
                .await
        );
        assert_eq!(fs::read_to_string(lock.join("outside")).unwrap(), "held");
    }
}
