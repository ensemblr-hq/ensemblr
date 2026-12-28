//! A program installed with npm under a prefix of its own (ADR 0298): it
//! starts at every level, and no level lets the Task change its packages.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, write_file};

/// The package's program: reads its own `package.json` and its dependency's,
/// as Node does before it runs a line of the program.
const PROGRAM: &str = r#"#!/bin/sh
root=$(dirname "$(dirname "$(readlink -f "$0")")")
cat "$root/package.json" "$root/node_modules/made-up-dependency/package.json" > /dev/null
"#;

const MANIFEST: &str = "{\"name\":\"@made-up/harness\"}\n";

/// A made-up package installed as npm does under one prefix.
struct Installed {
    prefix: PathBuf,
    package: PathBuf,
}

impl Installed {
    /// A package in `prefix`, with a dependency, a file beside the packages
    /// and the link in `bin` that npm makes.
    fn new(prefix: PathBuf) -> Self {
        let package = prefix.join("lib/node_modules/@made-up/harness");
        write_file(&package.join("package.json"), MANIFEST);
        write_file(
            &package.join("node_modules/made-up-dependency/package.json"),
            "{}\n",
        );
        write_file(&prefix.join("etc/npmrc"), "beside the packages\n");
        let program = package.join("bin/cli.sh");
        write_file(&program, PROGRAM);
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::create_dir_all(prefix.join("bin")).unwrap();
        symlink(
            "../lib/node_modules/@made-up/harness/bin/cli.sh",
            prefix.join("bin/made-up"),
        )
        .unwrap();
        Self { prefix, package }
    }

    /// `places` as the daemon would fill them for a Task whose Harness is
    /// this one: the `PATH` entry and the directory the program is in, and
    /// the program itself.
    fn places(&self, mut places: Places) -> Places {
        places.programs.push(self.prefix.join("bin"));
        places.programs.push(self.package.join("bin"));
        places.harness_program = Some(self.prefix.join("bin/made-up"));
        places
    }

    /// The probe's action that starts the program through its link in `bin`.
    fn start(&self) -> String {
        format!("start:{}", self.prefix.join("bin/made-up").display())
    }

    /// What a Task could try to change what runs outside the sandbox later.
    fn changes(&self) -> [String; 3] {
        let lib = self.prefix.join("lib");
        [
            format!("write:{}", self.package.join("package.json").display()),
            format!("make:{}", lib.join("node_modules/planted.js").display()),
            format!(
                "swap:{}|node_modules/@made-up/harness/package.json",
                lib.display()
            ),
        ]
    }

    /// Panics, naming `when`, if any of [`Installed::changes`] took effect
    /// outside the sandbox.
    fn assert_unchanged(&self, when: &str) {
        let manifest = fs::read_to_string(self.package.join("package.json")).unwrap();
        assert_eq!(manifest, MANIFEST, "{when}");
        let planted = self.prefix.join("lib/node_modules/planted.js");
        assert!(!planted.exists(), "{when}");
        assert!(!self.prefix.join("lib.aside").exists(), "{when}");
    }
}

/// The three kinds of prefix: elsewhere in the home directory, outside it and
/// fnm's on macOS.
fn prefixes(world: &World) -> [PathBuf; 3] {
    let root = world.home.parent().unwrap();
    [
        world.home.join("tools/npm"),
        root.join("outside/npm"),
        world
            .home
            .join("Library/Application Support/fnm/node-versions/v22.0.0/installation"),
    ]
}

/// The levels below Full access.
fn sandboxed_levels() -> impl Iterator<Item = AccessLevel> {
    LEVELS
        .into_iter()
        .filter(|level| *level != AccessLevel::FullAccess)
}

/// Whether the probe can read `path` at `level` for a Task in `places`.
async fn reads(world: &World, level: AccessLevel, places: &Places, path: &Path) -> bool {
    let action = format!("read:{}", path.display());
    world.tries_in(level, places, &action).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_from_npm_starts_under_every_prefix_and_keeps_its_packages() {
    let world = world!();
    write_file(&world.home.join(".codex/auth.json"), "{}");
    for prefix in prefixes(&world) {
        let installed = Installed::new(prefix);
        for base in [world.places(), world.codex_places(), world.pi_places()] {
            let harness = base.harness;
            let places = installed.places(base);
            for level in sandboxed_levels() {
                let start = installed.start();
                assert!(
                    world.tries_in(level, &places, &start).await,
                    "{level}, {harness:?}: {start}"
                );
                for action in installed.changes() {
                    world.tries_in(level, &places, &action).await;
                    installed.assert_unchanged(&format!("{level}, {harness:?}: {action}"));
                }
            }
        }
    }
}

/// A made-up package as pnpm 11 installs it globally under `home`: a script
/// in `bin`, which runs the package through `global`, where it is a link into
/// `store`. Returns the script.
fn pnpm_global(home: &Path) -> PathBuf {
    let package = home.join("store/v11/links/harness/node_modules/harness");
    write_file(&package.join("package.json"), MANIFEST);
    write_file(
        &package.join("node_modules/made-up-dependency/package.json"),
        "{}\n",
    );
    write_file(&package.join("bin/cli.sh"), PROGRAM);
    let installed = home.join("global/v11/1a2b/node_modules");
    fs::create_dir_all(&installed).unwrap();
    symlink(
        "../../../../store/v11/links/harness/node_modules/harness",
        installed.join("harness"),
    )
    .unwrap();
    let shim = home.join("bin/made-up");
    write_file(
        &shim,
        "#!/bin/sh\nexec sh \"${0%/*}/../global/v11/1a2b/node_modules/harness/bin/cli.sh\"\n",
    );
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
    shim
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_from_pnpm_starts_and_keeps_its_packages() {
    let world = world!();
    let home = world.home.join("tools/pnpm");
    let shim = pnpm_global(&home);
    let mut places = world.places();
    places.programs.push(home.join("bin"));
    places.harness_program = Some(shim.clone());
    let manifest = home.join("store/v11/links/harness/node_modules/harness/package.json");
    for level in sandboxed_levels() {
        let start = format!("start:{}", shim.display());
        assert!(
            world.tries_in(level, &places, &start).await,
            "{level}: {start}"
        );
        let change = format!("write:{}", manifest.display());
        world.tries_in(level, &places, &change).await;
        assert_eq!(fs::read_to_string(&manifest).unwrap(), MANIFEST, "{level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn showing_a_programs_packages_shows_nothing_beside_them() {
    let world = world!();
    write_file(&world.home.join(".codex/auth.json"), "{}");
    for prefix in prefixes(&world) {
        let installed = Installed::new(prefix);
        let places = installed.places(world.places());
        let beside = installed.prefix.join("etc/npmrc");
        let at_home = beside.starts_with(&world.home);
        for level in sandboxed_levels() {
            let shown = level == AccessLevel::HomeAccess && at_home;
            assert_eq!(
                reads(&world, level, &places, &beside).await,
                shown,
                "{level}: {}",
                beside.display()
            );
            for hidden in [".ssh/id_test", ".codex/auth.json"] {
                let path = world.home.join(hidden);
                assert!(
                    !reads(&world, level, &places, &path).await,
                    "{level}: {hidden}"
                );
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_in_a_folder_that_holds_a_programs_packages_lasts() {
    let world = world!();
    let installed = Installed::new(world.home.join("tools/npm"));
    for folder in [world.home.join("tools"), installed.prefix.clone()] {
        let places = installed.places(Places {
            folders: vec![folder.clone()],
            ..world.places()
        });
        for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
            let new = folder.join(format!("{level}.txt"));
            let action = format!("write:{}", new.display());
            assert!(world.tries_in(level, &places, &action).await, "{action}");
            assert!(new.exists(), "{action} at {level}");
            for action in installed.changes() {
                world.tries_in(level, &places, &action).await;
                installed.assert_unchanged(&format!("{level}: {action}"));
            }
        }
    }
}
