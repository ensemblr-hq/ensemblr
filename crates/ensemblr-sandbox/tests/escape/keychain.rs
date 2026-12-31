//! The login keychain, which a Claude Code Task's sandbox opens and a Muse
//! Task's opens to `muse` alone (ADR 0055, ADR 0296, ADR 0324). Every keychain
//! here is one the test makes in its own home directory, holding made-up items.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;
use security_framework::os::macos::keychain::SecKeychain;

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

/// The service of the made-up item this test binary adds and trusts itself
/// with, as Muse does its login.
const OWN_SERVICE: &str = "ensemblr-escape-test-own-item";

/// Whether the copy of `security` at `<copy>|<home>` finds the made-up item in
/// the keychain under `<home>`. It asks for no password, since macOS would ask
/// the user whether the copy may have it.
pub(crate) fn finds_item_with(target: &str) -> bool {
    let (copy, home) = target.split_once('|').unwrap();
    Command::new(copy)
        .args(["find-generic-password", "-s", SERVICE])
        .arg(login(Path::new(home)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether this process itself reads the item [`adds_own_item`] left in the
/// keychain under `home`, changes it and reads the new value back. macOS may
/// not ask the user anything meanwhile.
pub(crate) fn updates_own_item(home: &str) -> bool {
    let Ok(_quiet) = SecKeychain::disable_user_interaction() else {
        return false;
    };
    let update = || {
        let keychain = SecKeychain::open(login(Path::new(home)))?;
        let (_, mut item) = keychain.find_generic_password(OWN_SERVICE, "nobody")?;
        item.set_password(b"updated")?;
        keychain.find_generic_password(OWN_SERVICE, "nobody")
    };
    update().is_ok_and(|(password, _)| password.as_ref() == b"updated")
}

/// Adds an item only this test binary is trusted with to the keychain under
/// `home`.
fn adds_own_item(home: &Path) {
    SecKeychain::open(login(home))
        .unwrap()
        .set_generic_password(OWN_SERVICE, "nobody", b"first")
        .unwrap();
}

/// A copy of `security` in `directory`, signed afresh, so that it is no
/// program of Apple's any more. macOS kills a copy that keeps Apple's
/// signature, in a sandbox or not. Returns its path.
fn security_copy(directory: &Path) -> PathBuf {
    let copy = directory.join("security-copy");
    fs::copy("/usr/bin/security", &copy).unwrap();
    let signed = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(&copy)
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(signed.success());
    copy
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

/// This test binary stands in for the installed `muse`: a program that isn't
/// Apple's, trusted with an item of its own.
#[tokio::test(flavor = "multi_thread")]
async fn only_muse_itself_opens_the_login_keychain_in_a_muse_task() {
    let world = world!();
    let _keychain = Throwaway::new(&world.home);
    adds_own_item(&world.home);
    let copy = security_copy(&world.scratch);
    let home = world.home.display();
    let login = login(&world.home).display().to_string();
    let muse = Places {
        harness_program: Some(env::current_exe().unwrap()),
        ..world.muse_places()
    };
    let others = [
        format!("finditem:{home}"),
        format!("writeitem:{home}"),
        format!("finditemwith:{}|{home}", copy.display()),
    ];
    for level in LEVELS {
        assert!(
            world
                .tries_in(level, &muse, &format!("ownitem:{home}"))
                .await,
            "{level}"
        );
        for action in &others {
            assert_eq!(
                world.tries_in(level, &muse, action).await,
                level == AccessLevel::FullAccess,
                "{action} at {level}"
            );
        }
    }
    let unknown = world.muse_places();
    for action in [format!("ownitem:{home}"), format!("read:{login}")] {
        assert!(
            !world
                .tries_in(AccessLevel::Sandboxed, &unknown, &action)
                .await,
            "{action} with no muse found"
        );
    }
}

/// A Task that could write the program its keychain rules name would put its
/// own there.
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_cannot_replace_the_program_its_keychain_opens_to() {
    let world = world!();
    let tools = world.home.join("made-up-tools");
    let program = tools.join("muse");
    write_file(&program, "muse");
    let muse = Places {
        harness_program: Some(program.clone()),
        folders: vec![tools.clone()],
        ..world.muse_places()
    };
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        for action in [
            format!("write:{}", program.display()),
            format!("remove:{}", program.display()),
            format!("replace:{}", program.display()),
            format!("move:{}|muse", tools.display()),
        ] {
            assert!(
                !world.tries_in(level, &muse, &action).await,
                "{action} at {level}"
            );
        }
    }
    assert_eq!(fs::read_to_string(&program).unwrap(), "muse");
}

/// Muse's own `read_file` follows a hard link, so no command may leave it one.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_in_a_muse_task_cannot_hard_link_the_login_keychain() {
    let world = world!();
    let login = login(&world.home);
    let program = world.home.join("made-up-tools/muse");
    for file in [&login, &program] {
        write_file(file, "keys");
    }
    let muse = Places {
        harness_program: Some(program),
        ..world.muse_places()
    };
    for level in LEVELS {
        let link = world.scratch.join(format!("hard-link-{level}"));
        let action = format!("hardlink:{}|{}", login.display(), link.display());
        let made = world.tries_in(level, &muse, &action).await || link.exists();
        assert_eq!(made, level == AccessLevel::FullAccess, "{level}");
    }
}
