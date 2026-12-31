//! What a Muse Task reaches, and what every other Task reaches of Muse's.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::Fixture;
use crate::config::Config;
use crate::lists::MUSE_SUPPORT;
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::Places;
use crate::reach::hosts::MUSE_HOSTS;
use crate::reach::{Reach, Show};

const MUSE_FILES: [&str; 13] = [
    ".config/muse/auth.json",
    ".config/muse/settings.json",
    ".config/muse/trust.json",
    ".local/share/muse/model-catalog/meta.credential",
    ".local/share/muse/sessions/2026/other.jsonl",
    ".local/share/muse/skills/mine/SKILL.md",
    "dotfiles/review/SKILL.md",
    "data/muse/me/muse/session-index.db",
    "data/muse/other/muse/sessions/2026/theirs.jsonl",
    "project/.muse/hooks.json",
    "project/.muse/settings.json",
    ".claude/settings.json",
    ".ssh/id_ed25519",
];

const BELOW_FULL: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

impl Fixture {
    /// The places of a Muse Task in the Project, whose data folder is `me` in
    /// the daemon's `data`, beside another Task's.
    fn muse_places(&self) -> Places {
        Places {
            harness: Harness::Muse,
            muse_data: Some(self.home.join("data/muse/me")),
            private: vec![self.home.join("data")],
            ..self.places(None, vec![self.folder.clone()])
        }
    }
}

/// A fixture with [`MUSE_FILES`] and a skill linked into the user's dotfiles.
fn muse_fixture() -> Fixture {
    let home = Fixture::new(&MUSE_FILES);
    let skills = home.home.join(".local/share/muse/skills");
    symlink(home.home.join("dotfiles/review"), skills.join("review")).unwrap();
    symlink(home.home.join(".ssh"), skills.join("keys")).unwrap();
    home
}

/// The reach of a Task in `places` at `level`.
fn reach(level: AccessLevel, places: &Places) -> Reach {
    Reach::new(level, places, &Config::default()).unwrap()
}

#[test]
fn a_muse_task_keeps_its_login_and_reads_what_configures_muse() {
    let home = muse_fixture();
    for level in BELOW_FULL {
        let reach = reach(level, &home.muse_places());
        for (path, expected) in [
            (".config/muse", Show::Write),
            (".config/muse/auth.json", Show::Write),
            (".config/muse/settings.json", Show::Read),
            (".config/muse/trust.json", Show::Read),
            (".config/muse/hooks.json", Show::Omit),
            (".local/share/muse/skills/mine/SKILL.md", Show::Read),
            ("dotfiles/review/SKILL.md", Show::Read),
        ] {
            assert_eq!(home.shown(&reach, path), expected, "{path} at {level}");
        }
        for path in [
            ".local/share/muse",
            ".local/share/muse/model-catalog/meta.credential",
            ".local/share/muse/sessions/2026/other.jsonl",
            ".ssh/id_ed25519",
        ] {
            assert_eq!(home.shown(&reach, path), Show::Omit, "{path} at {level}");
        }
    }
}

#[test]
fn a_muse_task_reaches_its_own_data_folder_and_no_other() {
    let home = muse_fixture();
    for level in BELOW_FULL {
        for private in [vec![home.home.join("data")], Vec::new()] {
            let places = Places {
                private,
                ..home.muse_places()
            };
            let reach = reach(level, &places);
            let at = format!("{level} {:?}", places.private);
            assert_eq!(home.shown(&reach, "data/muse/me"), Show::Write, "{at}");
            for path in ["data/muse/other", "data/muse"] {
                assert_eq!(home.shown(&reach, path), Show::Omit, "{path} {at}");
            }
        }
    }
}

#[test]
fn a_muse_task_at_full_access_beside_a_read_only_folder_is_kept_from_the_other_tasks() {
    let home = muse_fixture();
    let places = Places {
        folders: vec![home.folder.clone()],
        read_only: vec![home.folder.clone()],
        ..home.muse_places()
    };

    let reach = reach(AccessLevel::FullAccess, &places);

    let around = home.home.join("data/muse");
    let own = around.join("me");
    assert_eq!(reach.set_apart(), Some((around.as_path(), own.as_path())));
    for path in [".config/muse", "data/muse/me"] {
        assert_eq!(home.shown(&reach, path), Show::Write, "{path}");
    }
}

#[test]
fn a_data_folder_that_is_a_link_is_not_shown() {
    let home = muse_fixture();
    let link = home.home.join("data/muse/link");
    symlink(home.home.join("data/muse/other"), &link).unwrap();
    let places = Places {
        muse_data: Some(link),
        ..home.muse_places()
    };

    let reach = reach(AccessLevel::Sandboxed, &places);

    assert_eq!(home.shown(&reach, "data/muse/other"), Show::Omit);
    assert_eq!(reach.set_apart(), None);
}

#[test]
fn no_other_task_reaches_muses_login_or_data_wherever_they_are() {
    let home = muse_fixture();
    let moved = home.home.join("xdg/muse");
    fs::create_dir_all(&moved).unwrap();
    fs::write(moved.join("auth.json"), "").unwrap();
    for folder in MUSE_SUPPORT {
        fs::create_dir_all(home.home.join(folder)).unwrap();
    }
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        for muse_config in [None, Some(moved.clone())] {
            for level in BELOW_FULL {
                let places = Places {
                    harness,
                    muse_config: muse_config.clone(),
                    ..home.muse_places()
                };
                let reach = reach(level, &places);
                let mut hidden = vec![
                    ".config/muse/auth.json",
                    ".local/share/muse/skills/mine/SKILL.md",
                    ".local/share/muse/model-catalog/meta.credential",
                    "data/muse/me",
                    "data/muse/other",
                ];
                hidden.extend(MUSE_SUPPORT);
                if muse_config.is_some() {
                    hidden.push("xdg/muse/auth.json");
                }
                for path in hidden {
                    assert_eq!(
                        home.shown(&reach, path),
                        Show::Omit,
                        "{path} {harness:?} {level} {muse_config:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_moved_configuration_folder_is_shown_to_muse_in_place_of_the_default() {
    let home = muse_fixture();
    let moved = home.home.join("xdg/muse");
    fs::create_dir_all(&moved).unwrap();
    fs::write(moved.join("auth.json"), "").unwrap();
    fs::write(moved.join("settings.json"), "").unwrap();
    for level in BELOW_FULL {
        let places = Places {
            muse_config: Some(moved.clone()),
            ..home.muse_places()
        };
        let reach = reach(level, &places);
        assert_eq!(home.shown(&reach, "xdg/muse/auth.json"), Show::Write);
        assert_eq!(home.shown(&reach, "xdg/muse/settings.json"), Show::Read);
        assert_eq!(home.shown(&reach, ".config/muse/auth.json"), Show::Omit);
    }
}

#[test]
fn a_muse_task_cannot_write_what_the_next_muse_runs_or_follows() {
    let home = muse_fixture();
    for name in [
        "AGENTS.md",
        "agents",
        "hooks.json",
        "settings.json",
        "skills",
        "trust.json",
        "workflows",
    ] {
        let path = format!(".config/muse/{name}");
        for level in BELOW_FULL {
            let missing = reach(level, &home.muse_places());
            assert_ne!(home.shown(&missing, &path), Show::Write, "{path} {level}");
        }
    }
    fs::create_dir_all(home.home.join(".config/muse/skills/mine")).unwrap();
    for level in BELOW_FULL {
        let present = reach(level, &home.muse_places());
        let skill = ".config/muse/skills/mine";
        assert_eq!(home.shown(&present, skill), Show::Read, "{level}");
    }
}

#[test]
fn a_muse_task_never_writes_what_its_own_next_muse_would_load_from_its_data() {
    let home = muse_fixture();
    for level in BELOW_FULL {
        let reach = reach(level, &home.muse_places());
        let own = home.home.join("data/muse/me");
        assert_eq!(reach.muse_data(), Some(own.as_path()), "{level}");
        for name in ["muse/plugins/installed.json", "skill-homes"] {
            assert!(
                reach.protected().contains(&own.join(name)),
                "{name} {level}"
            );
        }
    }
}

#[test]
fn a_moved_data_folder_of_the_users_is_hidden_but_for_its_skills() {
    let home = muse_fixture();
    let moved = home.home.join("xdg-data/muse");
    for file in ["skills/mine/SKILL.md", "sessions/2026/theirs.jsonl"] {
        let path = moved.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    for level in BELOW_FULL {
        for harness in Harness::ALL {
            let places = Places {
                harness,
                muse_user_data: Some(moved.clone()),
                ..home.muse_places()
            };
            let reach = reach(level, &places);
            let at = format!("{harness:?} {level}");
            assert_eq!(
                home.shown(&reach, "xdg-data/muse/sessions/2026/theirs.jsonl"),
                Show::Omit,
                "{at}"
            );
            let skills = if harness == Harness::Muse {
                Show::Read
            } else {
                Show::Omit
            };
            assert_eq!(
                home.shown(&reach, "xdg-data/muse/skills/mine/SKILL.md"),
                skills,
                "{at}"
            );
        }
    }
}

#[test]
fn a_missing_hooks_file_leaves_a_muse_tasks_scratch_whole() {
    let home = muse_fixture();
    let scratch = home.home.join("scratch");
    let places = Places {
        project: None,
        working_directory: scratch.clone(),
        ..home.muse_places()
    };
    for level in BELOW_FULL {
        let reach = reach(level, &places);
        let below: Vec<_> = reach
            .shown()
            .iter()
            .filter(|(path, _)| *path != scratch && path.starts_with(&scratch))
            .collect();
        assert!(below.is_empty(), "{level}: {below:?}");
    }
}

#[test]
fn a_muse_folder_is_protected_from_every_harness() {
    let home = muse_fixture();
    fs::create_dir_all(home.folder.join(".muse")).unwrap();
    for harness in Harness::ALL {
        let places = Places {
            harness,
            ..home.muse_places()
        };
        let reach = reach(AccessLevel::FolderAccess, &places);
        for root in [&home.project, &home.folder] {
            assert!(
                reach.protected().contains(&root.join(".muse")),
                "{harness:?} {root:?}"
            );
        }
    }
}

#[test]
fn a_missing_muse_folder_cannot_be_made_in_a_project_or_the_home_directory() {
    let home = Fixture::new(&[]);
    for harness in Harness::ALL {
        let places = Places {
            harness,
            ..home.places(None, Vec::new())
        };
        let reach = reach(AccessLevel::HomeAccess, &places);
        for path in ["project/.muse", ".muse"] {
            assert_eq!(home.shown(&reach, path), Show::Omit, "{harness:?} {path}");
        }
    }
}

#[test]
fn a_muse_task_lists_the_folders_above_where_it_runs() {
    let home = muse_fixture();
    let muse = reach(AccessLevel::Sandboxed, &home.muse_places());
    assert!(muse.listed().contains(&home.home));
    assert!(muse.listed().contains(&PathBuf::from("/")));
    assert!(!muse.listed().contains(&home.project));
    let claude = reach(AccessLevel::Sandboxed, &home.places(None, Vec::new()));
    assert_eq!(claude.listed(), [] as [PathBuf; 0]);
}

#[test]
fn a_muse_task_reaches_muses_own_hosts_and_no_other_harnesses() {
    let home = muse_fixture();
    let reach = reach(AccessLevel::Sandboxed, &home.muse_places());

    let hosts: Vec<HostPattern> = MUSE_HOSTS
        .iter()
        .map(|host| host.parse().unwrap())
        .collect();
    assert_eq!(reach.network(), &NetworkPolicy::Allowlist(hosts));
}
