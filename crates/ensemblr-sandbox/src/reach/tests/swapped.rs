//! A place a Task writes that is a link when a sandbox is built: whoever
//! could write around it may have put the link there, so it opens nothing.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::{Fixture, Reach, Show};
use crate::config::{Config, ServerException};
use crate::places::{Places, claude_projects_entry};
use crate::reach::Builder;

const LEVELS: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

/// Each Harness and its home's default place.
const HOMES: [(Harness, &str); 3] = [
    (Harness::ClaudeCode, ".claude"),
    (Harness::Codex, ".codex"),
    (Harness::Pi, ".pi/agent"),
];

const FILES: [&str; 4] = [
    ".ssh/id_ed25519",
    "Documents/letter",
    "data/secret",
    "dotfiles/codex/auth.json",
];

/// Puts a link to `to` in `home` where `from` is, taking away the empty
/// directory there, if one is.
fn swapped(home: &Fixture, from: &str, to: &str) -> PathBuf {
    let from = home.home.join(from);
    let _gone = fs::remove_dir(&from);
    fs::create_dir_all(from.parent().unwrap()).unwrap();
    symlink(home.home.join(to), &from).unwrap();
    from
}

/// What a Task in `places` reaches at `level`.
fn reach(level: AccessLevel, places: &Places) -> Reach {
    Reach::new(level, places, &Config::default()).unwrap()
}

/// The places of a Claude Code Task in `home`, whose daemon keeps its files
/// in `data`.
fn places(home: &Fixture) -> Places {
    Places {
        private: vec![home.home.join("data")],
        ..home.places(Some("s1"), Vec::new())
    }
}

/// Checks that no level below Full access shows `path`, a path in `home`.
fn assert_closed(home: &Fixture, places: &Places, path: &str) {
    for level in &LEVELS[..2] {
        let reach = reach(*level, places);

        assert_eq!(home.shown(&reach, path), Show::Omit, "{path} at {level}");
    }
}

#[test]
fn a_scratch_or_a_project_directory_that_is_a_link_opens_nothing() {
    for place in ["scratch", "project"] {
        let home = Fixture::new(&FILES);
        swapped(&home, place, "Documents");

        assert_closed(&home, &places(&home), "Documents/letter");
    }
}

#[test]
fn a_codex_state_directory_that_is_a_link_opens_nothing() {
    let home = Fixture::new(&FILES);
    let places = Places {
        harness: Harness::Codex,
        codex_state: Some(swapped(&home, "data/codex/me", "Documents")),
        ..places(&home)
    };

    assert_closed(&home, &places, "Documents/letter");
}

#[test]
fn a_projects_entry_that_is_a_link_opens_nothing() {
    let home = Fixture::new(&FILES);
    let entry = claude_projects_entry(&home.home, &home.project);
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    symlink(home.home.join("Documents"), entry).unwrap();

    assert_closed(&home, &places(&home), "Documents/letter");
}

#[test]
fn an_earlier_entry_that_is_a_link_shows_no_session_through_it() {
    let home = Fixture::new(&["Documents/s1.jsonl", ".claude/.credentials.json"]);
    let entry = claude_projects_entry(&home.home, &home.home.join("left"));
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    symlink(home.home.join("Documents"), entry).unwrap();

    assert_closed(&home, &places(&home), "Documents/s1.jsonl");
}

#[test]
fn a_harness_home_linked_into_a_secret_opens_nothing() {
    for (harness, from) in HOMES {
        let home = Fixture::new(&[".ssh/keys/id_ed25519"]);
        swapped(&home, from, ".ssh/keys");
        let places = Places {
            harness,
            ..places(&home)
        };

        for level in LEVELS {
            let reach = reach(level, &places);
            let shown = home.shown(&reach, ".ssh/keys/id_ed25519");

            assert_eq!(shown, Show::Omit, "{from} at {level}");
        }
    }
}

#[test]
fn a_claude_code_home_linked_to_pis_home_shows_none_of_it() {
    for (from, variable) in [(".claude", false), ("config", true)] {
        let files = [
            ".pi/agent/auth.json",
            ".pi/agent/sessions/other.jsonl",
            ".pi/agent/.credentials.json",
        ];
        let home = Fixture::new(&files);
        let link = swapped(&home, from, ".pi/agent");
        let places = Places {
            claude_home: variable.then_some(link),
            ..places(&home)
        };

        for level in LEVELS {
            let reach = reach(level, &places);

            for file in files {
                assert_eq!(
                    home.shown(&reach, file),
                    Show::Omit,
                    "{file} through {from} at {level}"
                );
            }
        }
    }
}

#[test]
fn a_harness_home_linked_into_a_startup_place_is_not_written() {
    for (harness, from) in HOMES {
        for target in [".config/fish", ".config/autostart/missing"] {
            let home = Fixture::new(&[".config/fish/config.fish"]);
            swapped(&home, from, target);
            let places = Places {
                harness,
                ..places(&home)
            };

            for level in LEVELS {
                let reach = reach(level, &places);
                let written = reach
                    .shown()
                    .iter()
                    .filter(|(_, show)| *show == Show::Write)
                    .map(|(path, _)| path)
                    .chain(reach.rooms.iter().map(PathBuf::as_path))
                    .find(|path| path.starts_with(home.home.join(".config")));

                assert_eq!(written, None, "{from} to {target} at {level}");
            }
        }
    }
}

/// Checks that the default home `from` of `harness`, linked to `~/.config`,
/// is written without the startup entries and the secrets there, at every
/// level below Full access. `moved` is what `CLAUDE_CONFIG_DIR` names.
fn assert_config_stays_guarded(harness: Harness, from: &str, moved: Option<&str>) {
    let home = Fixture::new(&[
        ".config/fish/config.fish",
        ".config/git/config",
        ".config/git/credentials",
        ".config/gh/hosts.yml",
        ".config/notes.txt",
    ]);
    swapped(&home, from, ".config");
    let places = Places {
        harness,
        claude_home: moved.map(|moved| home.home.join(moved)),
        ..places(&home)
    };

    for level in LEVELS {
        let reach = reach(level, &places);

        for (path, shown) in [
            (".config/fish/config.fish", Show::Read),
            (".config/git/config", Show::Read),
            (".config/autostart", Show::Omit),
            (".config/git/credentials", Show::Omit),
            (".config/gh/hosts.yml", Show::Omit),
            (".config/notes.txt", Show::Write),
        ] {
            assert_eq!(home.shown(&reach, path), shown, "{path} at {level}");
        }
    }
}

#[test]
fn a_default_claude_home_linked_to_config_keeps_startup_entries_read_only() {
    for moved in [None, Some("folder")] {
        assert_config_stays_guarded(Harness::ClaudeCode, ".claude", moved);
    }
}

#[test]
fn a_default_codex_home_linked_to_config_keeps_startup_entries_read_only() {
    assert_config_stays_guarded(Harness::Codex, ".codex", None);
}

#[test]
fn a_harness_home_the_user_linked_elsewhere_still_shows() {
    for ((harness, from), shown) in HOMES
        .into_iter()
        .zip([Show::Write, Show::Write, Show::Read])
    {
        let home = Fixture::new(&["dotfiles/home/auth.json"]);
        swapped(&home, from, "dotfiles/home");
        let places = Places {
            harness,
            ..places(&home)
        };

        for level in LEVELS {
            let reach = reach(level, &places);

            assert_eq!(
                home.shown(&reach, "dotfiles/home/auth.json"),
                shown,
                "{from} at {level}"
            );
        }
    }
}

#[test]
fn a_harness_home_linked_to_a_missing_target_is_not_refused() {
    for (harness, from) in HOMES {
        let home = Fixture::new(&[]);
        let link = swapped(&home, from, "dotfiles/missing");
        let places = Places {
            harness,
            ..places(&home)
        };

        for level in LEVELS {
            let _built = reach(level, &places);
        }
        let builder = Builder::new(&home.home);

        assert!(
            !builder.home_leads_into_hidden(&link, from, &places),
            "{from}"
        );
    }
}

#[test]
fn a_folder_or_an_exception_linked_into_what_is_hidden_opens_nothing() {
    for target in [".ssh", "data", "."] {
        let home = Fixture::new(&FILES);
        let link = swapped(&home, "linked", target);
        let folder = Places {
            folders: vec![link.clone()],
            ..places(&home)
        };
        let read_only = Places {
            read_only: vec![link.clone()],
            ..folder.clone()
        };
        let exception = Config {
            servers: vec![ServerException {
                name: "mail".to_owned(),
                read: Vec::new(),
                write: vec![link],
                hosts: Vec::new(),
                ports: Vec::new(),
            }],
            ..Config::default()
        };

        for reach in [
            reach(AccessLevel::FolderAccess, &folder),
            reach(AccessLevel::FolderAccess, &read_only),
            Reach::new(AccessLevel::FolderAccess, &places(&home), &exception).unwrap(),
        ] {
            for file in [".ssh/id_ed25519", "data/secret"] {
                assert_eq!(home.shown(&reach, file), Show::Omit, "{file} for {target}");
            }
        }
    }
}

#[test]
fn a_folder_the_user_linked_elsewhere_is_still_written() {
    let home = Fixture::new(&FILES);
    let places = Places {
        folders: vec![swapped(&home, "linked", "Documents")],
        ..places(&home)
    };
    let reach = reach(AccessLevel::FolderAccess, &places);

    assert_eq!(home.shown(&reach, "Documents/letter"), Show::Write);
}

/// A config whose one server may read `read` and write `write`.
fn excepting(read: Vec<PathBuf>, write: Vec<PathBuf>) -> Config {
    Config {
        servers: vec![ServerException {
            name: "notes".to_owned(),
            read,
            write,
            hosts: Vec::new(),
            ports: Vec::new(),
        }],
        ..Config::default()
    }
}

#[test]
fn a_write_exception_a_link_leads_into_a_startup_place_does_not_win() {
    for (target, file) in [
        (".config/systemd", ".config/systemd/user/x.service"),
        (".config/systemd/user", ".config/systemd/user/x.service"),
        (".zshrc", ".zshrc"),
    ] {
        let home = Fixture::new(&[".config/systemd/user/x.service", ".zshrc"]);
        let link = swapped(&home, "linked", target);
        let config = excepting(Vec::new(), vec![link]);

        for level in LEVELS {
            let reach = Reach::new(level, &places(&home), &config).unwrap();

            assert_ne!(home.shown(&reach, file), Show::Write, "{target} at {level}");
        }
    }
}

#[test]
fn a_pi_home_the_user_linked_whole_still_shows() {
    let home = Fixture::new(&["dotfiles/pi/agent/auth.json", ".ssh/id_ed25519"]);
    swapped(&home, ".pi", "dotfiles/pi");
    let places = Places {
        harness: Harness::Pi,
        ..places(&home)
    };

    for level in LEVELS {
        let reach = reach(level, &places);
        let shown = home.shown(&reach, "dotfiles/pi/agent/auth.json");

        assert_eq!(shown, Show::Read, "{level}");
    }
}

#[test]
fn a_codex_home_reached_through_a_link_to_the_default_or_a_linked_home_still_shows() {
    let home = Fixture::new(&[".codex/auth.json"]);
    let to_default = swapped(&home, "codex-link", ".codex");
    let alias = home.home.with_file_name("alias");
    symlink(&home.home, &alias).unwrap();
    for (user_home, codex_home) in [
        (home.home.clone(), to_default),
        (alias.clone(), alias.join(".codex")),
    ] {
        let places = Places {
            home: user_home,
            harness: Harness::Codex,
            codex_home: Some(codex_home.clone()),
            ..places(&home)
        };

        for level in LEVELS {
            let reach = reach(level, &places);
            let shown = home.shown(&reach, ".codex/auth.json");

            assert_eq!(shown, Show::Write, "{} at {level}", codex_home.display());
        }
    }
}

#[test]
fn a_link_to_a_default_home_that_leads_into_a_secret_still_opens_nothing() {
    let home = Fixture::new(&[".ssh/keys/id_ed25519"]);
    swapped(&home, ".codex", ".ssh/keys");
    let places = Places {
        harness: Harness::Codex,
        codex_home: Some(swapped(&home, "codex-link", ".codex")),
        ..places(&home)
    };

    assert_closed(&home, &places, ".ssh/keys/id_ed25519");
}

#[test]
fn an_exception_inside_a_secret_folder_the_user_linked_still_shows() {
    let home = Fixture::new(&["dotfiles/aws/config", "dotfiles/aws/credentials"]);
    swapped(&home, ".aws", "dotfiles/aws");
    let config = excepting(vec![home.home.join(".aws/config")], Vec::new());
    let reach = Reach::new(AccessLevel::FolderAccess, &places(&home), &config).unwrap();

    assert_eq!(home.shown(&reach, "dotfiles/aws/config"), Show::Read);
    assert_eq!(home.shown(&reach, "dotfiles/aws/credentials"), Show::Omit);
}

#[test]
fn a_scratch_linked_to_a_homebrew_prefix_shows_none_of_its_settings() {
    let home = Fixture::new(&["brew/bin/brew", "brew/Cellar/tool", "brew/etc/password"]);
    swapped(&home, "scratch", "brew");
    let places = Places {
        programs: vec![home.home.join("brew/bin")],
        ..places(&home)
    };

    assert_closed(&home, &places, "brew/etc/password");
}
