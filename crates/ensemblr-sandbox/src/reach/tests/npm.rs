//! Programs installed with npm or pnpm, which need the packages around them
//! (ADR 0298).

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::Places;

/// The levels below Full access.
const LEVELS: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

/// What a Task at `level` reaches when the user's programs are in
/// `programs`, each relative to `home`, after `change` to its places.
fn reach(
    home: &Fixture,
    level: AccessLevel,
    programs: &[&str],
    change: impl FnOnce(&mut Places),
) -> Reach {
    let mut places = Places {
        programs: programs.iter().map(|path| home.home.join(path)).collect(),
        ..home.places(None, vec![home.folder.clone()])
    };
    change(&mut places);
    Reach::new(level, &places, &Config::default()).unwrap()
}

/// The rules of `reach` as paths and how each is shown.
fn rules(reach: &Reach) -> Vec<(PathBuf, Show)> {
    reach
        .shown()
        .iter()
        .map(|(path, show)| (path.to_owned(), show))
        .collect()
}

#[test]
fn npm_and_pnpm_layouts_show_the_outermost_node_modules_read_only() {
    let layouts = [
        // npm's global prefix.
        ("npm/lib/node_modules", "pi/dist"),
        // A scoped package.
        ("npm/lib/node_modules", "@made-up/pi/dist/cli"),
        // A package's own dependency.
        (
            "npm/lib/node_modules",
            "@made-up/codex/node_modules/@made-up/codex-native/vendor/bin",
        ),
        // pnpm's global directory and its store in `.pnpm`.
        (
            "pnpm/global/5/node_modules",
            ".pnpm/pi@1.0.0/node_modules/pi/dist",
        ),
    ];
    for (packages, program) in layouts {
        let program = format!("{packages}/{program}");
        let home = Fixture::new(&[&format!("{program}/cli.js")]);
        for level in LEVELS {
            let reach = reach(&home, level, &[&program], |_| {});
            let installed = home.home.join(packages);

            assert_eq!(
                home.shown(&reach, packages),
                Show::Read,
                "{level}: {program}"
            );
            assert!(!reach.editable.get(&installed), "{level}: {program}");
            let around = installed.parent().unwrap().join("secret");
            let expected = if level == AccessLevel::HomeAccess {
                Show::Write
            } else {
                Show::Omit
            };
            assert_eq!(reach.shown().get(&around), expected, "{level}: {program}");
        }
    }
}

#[test]
fn a_program_linked_into_node_modules_shows_the_packages_it_lands_in() {
    let home = Fixture::new(&["npm/lib/node_modules/pi/dist/cli.js"]);
    symlink("npm/lib/node_modules/pi", home.home.join("current")).unwrap();
    symlink("current/dist", home.home.join("pi-dist")).unwrap();

    let reach = reach(&home, AccessLevel::Sandboxed, &["pi-dist"], |_| {});

    assert_eq!(home.shown(&reach, "npm/lib/node_modules"), Show::Read);
    assert_eq!(home.shown(&reach, "npm/lib"), Show::Omit);
}

#[test]
fn a_program_outside_node_modules_and_a_projects_commands_add_only_themselves() {
    let home = Fixture::new(&["native/bin/claude", "work/node_modules/.bin/tsc"]);
    for program in ["native/bin", "work/node_modules/.bin"] {
        for level in LEVELS {
            let without = rules(&reach(&home, level, &[], |_| {}));
            let with = rules(&reach(&home, level, &[program], |_| {}));

            let added: Vec<_> = with.iter().filter(|rule| !without.contains(rule)).collect();
            assert_eq!(
                added,
                [&(home.home.join(program), Show::Read)],
                "{level}: {program}"
            );
            assert!(without.iter().all(|rule| with.contains(rule)), "{level}");
        }
    }
}

#[test]
fn packages_never_open_what_is_hidden() {
    let home = Fixture::new(&[
        ".codex/lib/node_modules/made-up/bin/cli",
        ".codex/auth.json",
        "daemon/node_modules/made-up/bin/cli",
        "npm/lib/node_modules/pi/dist/cli.js",
        "npm/lib/node_modules/.ssh-like/key",
        "npm/.ssh/id_test",
        "npm/.codex/auth.json",
    ]);
    for level in LEVELS {
        let reach = reach(
            &home,
            level,
            &[
                ".codex/lib/node_modules/made-up/bin",
                "daemon/node_modules/made-up/bin",
                "npm/lib/node_modules/pi/dist",
            ],
            |places| {
                places.codex_home = Some(home.home.join("npm/.codex"));
                places.private = vec![
                    home.home.join("daemon"),
                    home.home.join("npm/lib/node_modules/.ssh-like"),
                ];
            },
        );

        for hidden in [
            ".codex/lib/node_modules",
            "daemon/node_modules",
            "npm/lib/node_modules/.ssh-like/key",
        ] {
            assert_eq!(home.shown(&reach, hidden), Show::Omit, "{level}: {hidden}");
        }
    }
}

#[test]
fn packages_in_a_folder_stay_read_only_and_a_folder_that_is_them_stays_writable() {
    let home = Fixture::new(&["folder/npm/lib/node_modules/pi/dist/cli.js"]);
    let program = "folder/npm/lib/node_modules/pi/dist";
    let packages = home.home.join("folder/npm/lib/node_modules");

    let inside = reach(&home, AccessLevel::FolderAccess, &[program], |_| {});
    let granted = reach(&home, AccessLevel::FolderAccess, &[program], |places| {
        places.folders = vec![packages.clone()];
    });

    assert_eq!(inside.shown().get(&packages), Show::Read);
    assert!(!inside.editable.get(&packages));
    assert_eq!(granted.shown().get(&packages), Show::Write);
}

#[test]
fn packages_and_another_harnesss_moved_home_keep_each_their_own_rule() {
    let home = Fixture::new(&[
        "npm/claude/.credentials.json",
        "npm/lib/node_modules/pi/dist/cli.js",
        "npm/lib/node_modules/claude-home/.credentials.json",
    ]);
    let packages = "npm/lib/node_modules";
    // Where `CLAUDE_CONFIG_DIR` put Claude Code's home, and whether the
    // packages of a Codex Task still show.
    let moved = [
        ("npm/claude", Show::Read),
        ("npm/lib/node_modules/claude-home", Show::Read),
        ("npm/lib", Show::Omit),
        ("npm/lib/node_modules", Show::Omit),
    ];
    for (claude, expected) in moved {
        for level in LEVELS {
            let reach = reach(&home, level, &["npm/lib/node_modules/pi/dist"], |places| {
                places.harness = Harness::Codex;
                places.claude_home = Some(home.home.join(claude));
            });

            let around = format!("{packages}/pi/package.json");
            assert_eq!(home.shown(&reach, &around), expected, "{level}: {claude}");
            let sign_in = format!("{claude}/.credentials.json");
            assert_eq!(
                home.shown(&reach, &sign_in),
                Show::Omit,
                "{level}: {claude}"
            );
        }
    }
}

#[test]
fn a_pnpm_bin_directory_shows_pnpms_packages_and_leaves_its_cache_a_cache() {
    for pnpm in ["own/pnpm", "Library/pnpm", ".local/share/pnpm"] {
        let home = Fixture::new(&[
            &format!("{pnpm}/bin/pi"),
            &format!("{pnpm}/global/v11/1a2b/package.json"),
            &format!("{pnpm}/store/v11/links/pi/package.json"),
            &format!("{pnpm}/rc"),
        ]);
        for level in LEVELS {
            let reach = reach(&home, level, &[&format!("{pnpm}/bin")], |_| {});
            let shown = |name: &str| home.shown(&reach, &format!("{pnpm}/{name}"));

            assert_eq!(shown("global/v11/1a2b"), Show::Read, "{level}: {pnpm}");
            assert!(!reach.editable.get(&home.home.join(pnpm).join("global")));
            let store = if pnpm == ".local/share/pnpm" {
                Show::Cache
            } else {
                Show::Read
            };
            assert_eq!(shown("store"), store, "{level}: {pnpm}");
            if level != AccessLevel::HomeAccess && pnpm != ".local/share/pnpm" {
                assert_eq!(shown("rc"), Show::Omit, "{level}: {pnpm}");
            }
        }
    }
}
