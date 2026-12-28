//! Programs installed with npm or pnpm, which need the packages around them
//! (ADR 0298).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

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

/// What a Task at `level` reaches when the user has no programs in `home`.
fn reach_of(home: &Fixture, level: AccessLevel) -> Reach {
    reach(home, level, &[], |_| {})
}

/// What a Task at `level` reaches when its Harness's program is `program`,
/// relative to `home`, and on the `PATH`, after `change` to its places.
fn running(
    home: &Fixture,
    level: AccessLevel,
    program: &str,
    change: impl FnOnce(&mut Places),
) -> Reach {
    let program = home.home.join(program);
    reach(home, level, &[], |places| {
        places.programs = program.parent().map(PathBuf::from).into_iter().collect();
        places.harness_program = Some(program);
        change(places);
    })
}

/// The rules of `reach` as paths and how each is shown.
fn rules(reach: &Reach) -> Vec<(PathBuf, Show)> {
    reach
        .shown()
        .iter()
        .map(|(path, show)| (path.to_owned(), show))
        .collect()
}

/// The layouts: npm's global prefix, a scoped package, a package's own
/// dependency, and pnpm 10's global directory with its store in `.pnpm`.
#[test]
fn npm_and_pnpm_layouts_show_the_outermost_node_modules_read_only() {
    let layouts = [
        ("npm/lib/node_modules", "pi/dist"),
        ("npm/lib/node_modules", "@made-up/pi/dist/cli"),
        (
            "npm/lib/node_modules",
            "@made-up/codex/node_modules/@made-up/codex-native/vendor/bin",
        ),
        (
            "pnpm/global/5/node_modules",
            ".pnpm/pi@1.0.0/node_modules/pi/dist",
        ),
    ];
    for (packages, program) in layouts {
        let program = format!("{packages}/{program}");
        let home = Fixture::new(&[&format!("{program}/cli.js")]);
        for level in LEVELS {
            let reach = running(&home, level, &format!("{program}/cli.js"), |_| {});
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

    let reach = running(&home, AccessLevel::Sandboxed, "pi-dist/cli.js", |_| {});

    assert_eq!(home.shown(&reach, "npm/lib/node_modules"), Show::Read);
    assert_eq!(home.shown(&reach, "npm/lib"), Show::Omit);
}

#[test]
fn a_program_outside_node_modules_and_a_projects_commands_add_only_themselves() {
    let home = Fixture::new(&["native/bin/claude", "work/node_modules/.bin/tsc"]);
    for program in ["native/bin/claude", "work/node_modules/.bin/tsc"] {
        for level in LEVELS {
            let without = rules(&reach(&home, level, &[], |_| {}));
            let with = rules(&running(&home, level, program, |_| {}));

            let added: Vec<_> = with.iter().filter(|rule| !without.contains(rule)).collect();
            let directory = home.home.join(program).parent().unwrap().to_owned();
            assert_eq!(added, [&(directory, Show::Read)], "{level}: {program}");
            assert!(without.iter().all(|rule| with.contains(rule)), "{level}");
        }
    }
}

#[test]
fn only_the_program_of_the_tasks_harness_brings_its_packages() {
    let home = Fixture::new(&[
        "native/bin/claude",
        "npm/lib/node_modules/pi/dist/cli.js",
        "tool/lib/node_modules/tool/bin/tool",
        "pnpm/bin/other",
        "pnpm/global/v11/1a2b/package.json",
        "pnpm/store/v11/links/other/package.json",
    ]);
    let others = [
        "npm/lib/node_modules/pi/dist",
        "pnpm/bin",
        "tool/lib/node_modules/tool/bin",
    ];
    for level in LEVELS {
        let without = rules(&running(&home, level, "native/bin/claude", |_| {}));
        let with = rules(&running(&home, level, "native/bin/claude", |places| {
            places
                .programs
                .extend(others.map(|path| home.home.join(path)));
        }));

        let added: Vec<_> = with.iter().filter(|rule| !without.contains(rule)).collect();
        let themselves = others.map(|path| (home.home.join(path), Show::Read));
        assert_eq!(added, themselves.iter().collect::<Vec<_>>(), "{level}");
        assert!(without.iter().all(|rule| with.contains(rule)), "{level}");
    }
}

#[test]
fn a_pnpm_directory_that_is_or_leads_through_a_link_is_not_shown() {
    let planted = [
        ("global", "secrets"),
        ("global/v11", "secrets/v11"),
        ("store", "secrets"),
        ("store/v11", "secrets/v11"),
        ("store/v11/links", "secrets/v11/links"),
    ];
    for (link, target) in planted {
        for secret in [".ssh", "documents"] {
            let target = target.replace("secrets", secret);
            let home = Fixture::new(&[
                "pnpm/bin/pi",
                ".ssh/v11/links/key",
                "documents/v11/links/letter",
            ]);
            for directory in ["pnpm/global/v11", "pnpm/store/v11/links"] {
                if !Path::new(directory).starts_with(format!("pnpm/{link}")) {
                    fs::create_dir_all(home.home.join(directory)).unwrap();
                }
            }
            let planted = home.home.join("pnpm").join(link);
            fs::create_dir_all(planted.parent().unwrap()).unwrap();
            symlink(home.home.join(&target), &planted).unwrap();
            for level in LEVELS {
                let reach = running(&home, level, "pnpm/bin/pi", |_| {});
                let beyond = format!("{secret}/v11/links");
                let without = reach_of(&home, level);

                assert_eq!(
                    home.shown(&reach, &beyond),
                    home.shown(&without, &beyond),
                    "{level}: {link} -> {target}"
                );
            }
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
        for (program, hidden) in [
            (
                ".codex/lib/node_modules/made-up/bin/cli",
                ".codex/lib/node_modules",
            ),
            ("daemon/node_modules/made-up/bin/cli", "daemon/node_modules"),
            (
                "npm/lib/node_modules/pi/dist/cli.js",
                "npm/lib/node_modules/.ssh-like/key",
            ),
        ] {
            let reach = running(&home, level, program, |places| {
                places.codex_home = Some(home.home.join("npm/.codex"));
                places.private = vec![
                    home.home.join("daemon"),
                    home.home.join("npm/lib/node_modules/.ssh-like"),
                ];
            });

            assert_eq!(home.shown(&reach, hidden), Show::Omit, "{level}: {hidden}");
        }
    }
}

#[test]
fn packages_in_a_folder_stay_read_only_and_a_folder_that_is_them_stays_writable() {
    let home = Fixture::new(&["folder/npm/lib/node_modules/pi/dist/cli.js"]);
    let program = "folder/npm/lib/node_modules/pi/dist/cli.js";
    let packages = home.home.join("folder/npm/lib/node_modules");

    let inside = running(&home, AccessLevel::FolderAccess, program, |_| {});
    let granted = running(&home, AccessLevel::FolderAccess, program, |places| {
        places.folders = vec![packages.clone()];
    });

    assert_eq!(inside.shown().get(&packages), Show::Read);
    assert!(!inside.editable.get(&packages));
    assert_eq!(granted.shown().get(&packages), Show::Write);
}

/// Each place is where `CLAUDE_CONFIG_DIR` put Claude Code's home, and whether
/// the packages of a Codex Task still show.
#[test]
fn packages_and_another_harnesss_moved_home_keep_each_their_own_rule() {
    let home = Fixture::new(&[
        "npm/claude/.credentials.json",
        "npm/lib/node_modules/pi/dist/cli.js",
        "npm/lib/node_modules/claude-home/.credentials.json",
    ]);
    let packages = "npm/lib/node_modules";
    let moved = [
        ("npm/claude", Show::Read),
        ("npm/lib/node_modules/claude-home", Show::Read),
        ("npm/lib", Show::Omit),
        ("npm/lib/node_modules", Show::Omit),
    ];
    for (claude, expected) in moved {
        for level in LEVELS {
            let program = "npm/lib/node_modules/pi/dist/cli.js";
            let reach = running(&home, level, program, |places| {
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
fn a_pnpm_bin_directory_shows_what_its_programs_need_and_leaves_its_cache_a_cache() {
    for pnpm in ["own/pnpm", "Library/pnpm", ".local/share/pnpm"] {
        let home = Fixture::new(&[
            &format!("{pnpm}/bin/pi"),
            &format!("{pnpm}/global/v11/1a2b/package.json"),
            &format!("{pnpm}/global/5/package.json"),
            &format!("{pnpm}/store/v11/links/pi/package.json"),
            &format!("{pnpm}/store/v11/files/00/package"),
            &format!("{pnpm}/rc"),
        ]);
        for level in LEVELS {
            let reach = running(&home, level, &format!("{pnpm}/bin/pi"), |_| {});
            let shown = |name: &str| home.shown(&reach, &format!("{pnpm}/{name}"));
            let beside = if level == AccessLevel::HomeAccess {
                Show::Write
            } else {
                Show::Omit
            };

            assert_eq!(shown("global/v11/1a2b"), Show::Read, "{level}: {pnpm}");
            assert!(!reach.editable.get(&home.home.join(pnpm).join("global/v11")));
            let store = if pnpm == ".local/share/pnpm" {
                [Show::Cache, Show::Cache]
            } else {
                [Show::Read, beside]
            };
            assert_eq!(
                [shown("store/v11/links"), shown("store/v11/files")],
                store,
                "{level}: {pnpm}"
            );
            if pnpm != ".local/share/pnpm" {
                assert_eq!(
                    [shown("global/5"), shown("rc")],
                    [beside, beside],
                    "{level}: {pnpm}"
                );
            }
        }
    }
}
