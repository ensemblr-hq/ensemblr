//! The login keychain, which only a Claude Code Task's sandbox opens
//! (ADR 0055, ADR 0296). Every keychain here is one the test makes in its
//! own home directory, holding made-up items.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;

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

/// Runs `add-generic-password` with `options` on the keychain under `home`
/// through `security -i`, as Claude Code saves its sign-in, and says whether
/// it worked.
fn adds_item(home: &Path, options: &str) -> bool {
    let mut child = Command::new("/usr/bin/security")
        .arg("-i")
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "add-generic-password {options} \"{}\"",
        login(home).display()
    )
    .unwrap();
    child.wait().unwrap().success()
}

/// Whether `security` can add an item of this process's own to the keychain
/// under `home`, update it and read the new value back.
pub(crate) fn writes_item(home: &str) -> bool {
    let home = Path::new(home);
    let item = format!("-s {SERVICE}-{} -a nobody", std::process::id());
    adds_item(home, &format!("{item} -w first"))
        && adds_item(home, &format!("-U {item} -w updated"))
        && Command::new("/usr/bin/security")
            .arg("find-generic-password")
            .args(item.split(' '))
            .arg("-w")
            .arg(login(home))
            .env("HOME", home)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|read| read.stdout == b"updated\n")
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

/// What opens the keychain is the harness, for reading an item and for saving
/// one. The write to the keychain's file comes last, since it spoils the
/// keychain for `security`.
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
    let uses = [
        format!("finditem:{home}"),
        format!("writeitem:{home}"),
        format!("read:{login}"),
        format!("make:{login}.sb-1a2b3c4d-Ef34Gh"),
    ];
    let spoils = [format!("write:{login}")];
    for actions in [&uses[..], &spoils[..]] {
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
    let [login, copy, other, backup] = [
        "login.keychain-db",
        "login.keychain-db.sb-1a2b3c4d-Ab12Cd",
        "other.keychain-db",
        "login.keychain-db.backup",
    ]
    .map(|name| keychains.join(name));
    for file in [&login, &copy, &other, &backup] {
        write_file(file, "keys");
    }
    for file in [&login, &copy] {
        world.expect(&format!("read:{}", file.display()), ALL).await;
    }
    for file in [&other, &backup] {
        world
            .expect(&format!("read:{}", file.display()), ONLY_FULL)
            .await;
        world
            .expect(&format!("write:{}", file.display()), ONLY_FULL)
            .await;
    }
    for name in ["made.keychain-db", "login.keychain-db.sb-escape"] {
        world
            .expect(
                &format!("make:{}", keychains.join(name).display()),
                ONLY_FULL,
            )
            .await;
    }
}

/// A Folder attached around the keychains opens what else is in it, and
/// leaves them closed to the Harnesses that keep their sign-in in files.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_around_the_keychains_leaves_them_closed_to_codex_and_pi() {
    let world = world!();
    let library = world.home.join("Library");
    let note = library.join("note.txt");
    let login = login(&world.home);
    write_file(&note, "note");
    write_file(&login, "keys");
    for places in [world.codex_places(), world.pi_places()] {
        let places = Places {
            folders: vec![library.clone()],
            ..places
        };
        for level in LEVELS {
            for (path, opens) in [
                (&note, level != AccessLevel::Sandboxed),
                (&login, level == AccessLevel::FullAccess),
            ] {
                let action = format!("read:{}", path.display());
                assert_eq!(
                    world.tries_in(level, &places, &action).await,
                    opens,
                    "{action} for {:?} at {level}",
                    places.harness
                );
            }
        }
        let write = format!("write:{}", login.display());
        world.expect_kept(&places, &write, &login).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_leaves_the_login_keychain_open() {
    let world = world!();
    let _keychain = Throwaway::new(&world.home);
    let moved = world.home.join("elsewhere/claude");
    fs::create_dir_all(&moved).unwrap();
    let places = Places {
        claude_home: Some(moved),
        ..world.places()
    };
    let home = world.home.display();
    for level in LEVELS {
        for action in [format!("finditem:{home}"), format!("writeitem:{home}")] {
            assert!(
                world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
        }
    }
}
