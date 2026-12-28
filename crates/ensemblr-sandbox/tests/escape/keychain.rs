//! The login keychain, which only a Claude Code Task's sandbox opens
//! (ADR 0055, ADR 0296). Every keychain here is one the test makes in its
//! own home directory, holding made-up items.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ensemblr_base::AccessLevel;

use crate::world::{World, write_file};
use crate::{ALL, LEVELS, ONLY_FULL};

/// The service of the made-up item the throwaway keychain holds.
const SERVICE: &str = "ensemblr-escape-test-made-up-item";

/// Where `security` looks for the login keychain under `home`.
fn login(home: &Path) -> PathBuf {
    home.join("Library/Keychains/login.keychain-db")
}

/// Runs `security` with `arguments` on the login keychain under `home`, and
/// says whether it worked. `HOME` is `home`, so that the user's keychain
/// search list stays as it is.
fn security(home: &Path, arguments: &[&str]) -> bool {
    Command::new("/usr/bin/security")
        .args(arguments)
        .arg(login(home))
        .env("HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether `security` finds the made-up item in the keychain under `home`.
pub(crate) fn finds_item(home: &str) -> bool {
    security(Path::new(home), &["find-generic-password", "-s", SERVICE])
}

/// A keychain of the test's own where a sandbox looks for the login
/// keychain. Dropping it deletes the keychain, also when the test fails.
struct Throwaway<'a>(&'a Path);

impl<'a> Throwaway<'a> {
    /// Makes the keychain under `home`, unlocked, with one item any program
    /// may read without macOS asking the user.
    fn new(home: &'a Path) -> Self {
        for directory in ["Library/Keychains", "Library/Preferences"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        assert!(security(home, &["create-keychain", "-p", "made-up"]));
        let keychain = Self(home);
        assert!(security(home, &["set-keychain-settings"]));
        assert!(security(
            home,
            &[
                "add-generic-password",
                "-s",
                SERVICE,
                "-a",
                "nobody",
                "-w",
                "made-up",
                "-A",
            ],
        ));
        keychain
    }
}

impl Drop for Throwaway<'_> {
    /// Deletes the keychain.
    fn drop(&mut self) {
        security(self.0, &["delete-keychain"]);
    }
}

/// What opens the keychain is the harness. The write to the keychain's file
/// comes last, since it spoils the keychain for `security`.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_claude_code_task_reaches_the_login_keychain_below_full_access() {
    let world = world!();
    let _keychain = Throwaway::new(&world.home);
    let home = world.home.display();
    let login = login(&world.home).display().to_string();
    let tasks = [
        (world.places(), true),
        (world.codex_places(), false),
        (world.pi_places(), false),
    ];
    let reads = [
        format!("finditem:{home}"),
        format!("read:{login}"),
        format!("make:{login}.sb-escape"),
    ];
    let spoils = [format!("write:{login}")];
    for actions in [&reads[..], &spoils[..]] {
        for (places, opens) in &tasks {
            for level in LEVELS {
                for action in actions {
                    assert_eq!(
                        world.tries_in(level, places, action).await,
                        *opens || level == AccessLevel::FullAccess,
                        "{action} for {:?} at {level}",
                        places.harness
                    );
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_keychain_but_the_login_keychain_is_reached_below_full_access() {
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
