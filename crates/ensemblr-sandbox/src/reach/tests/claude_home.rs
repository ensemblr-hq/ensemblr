//! A Claude Code home `CLAUDE_CONFIG_DIR` moved, which gets the rules of
//! `~/.claude` (ADR 0301).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::{Places, claude_projects_entry};
use crate::rules::claude_settings;

const BELOW_FULL: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

const SESSION: &str = "0b6c2f3e";

/// What a Claude Code home holds, under its own directory.
const FILES: [&str; 7] = [
    "settings.json",
    ".claude.json",
    ".config.json",
    ".credentials.json",
    "history.jsonl",
    "shell-snapshots/a.sh",
    "projects/-elsewhere/x.jsonl",
];

/// A fixture with a Claude Code home at each of `homes`, under its home
/// directory.
fn fixture(homes: &[&str]) -> Fixture {
    let files: Vec<String> = homes
        .iter()
        .flat_map(|home| FILES.iter().map(move |file| format!("{home}/{file}")))
        .collect();
    Fixture::new(&files.iter().map(String::as_str).collect::<Vec<_>>())
}

/// A Claude Code Task's places with `claude` as `CLAUDE_CONFIG_DIR`.
fn places(home: &Fixture, claude: &Path) -> Places {
    Places {
        claude_home: Some(claude.to_owned()),
        ..home.places(Some(SESSION), vec![home.folder.clone()])
    }
}

/// What a Task in `places` reaches at `level`.
fn reach(level: AccessLevel, places: &Places) -> Reach {
    Reach::new(level, places, &Config::default()).unwrap()
}

/// `directory`'s entry in the Claude Code home at `claude`.
fn entry(home: &Fixture, claude: &Path, directory: &Path) -> PathBuf {
    let name = claude_projects_entry(&home.home, directory);
    claude.join("projects").join(name.file_name().unwrap())
}

/// Checks each of `rows`, under `root`, against how `reach` shows it.
fn expect(reach: &Reach, root: &Path, rows: &[(&str, Show)]) {
    for (path, show) in rows {
        assert_eq!(
            reach.shown().get(&root.join(path)),
            *show,
            "{} at {}",
            root.join(path).display(),
            reach.level()
        );
    }
}

/// The rows every moved home of a Claude Code Task's own has.
const OWN: [(&str, Show); 11] = [
    ("settings.json", Show::Read),
    (".claude.json", Show::Read),
    (".config.json", Show::Read),
    ("hooks", Show::Omit),
    ("plugins", Show::Omit),
    ("skills", Show::Omit),
    ("history.jsonl", Show::Omit),
    ("shell-snapshots/a.sh", Show::Omit),
    ("projects/-elsewhere/x.jsonl", Show::Omit),
    (".credentials.json", Show::Write),
    ("plugin-state/x", Show::Write),
];

#[test]
fn a_moved_home_gets_the_rules_of_the_default_one_wherever_it_is() {
    let home = fixture(&[
        ".config/claude",
        "elsewhere/claude",
        "folder/claude",
        "project/claude",
        "../outside",
    ]);
    let linked = home.home.join("linked");
    symlink(home.home.join("elsewhere/claude"), &linked).unwrap();
    let values = [
        ".config/claude",
        "elsewhere/claude",
        "folder/claude",
        "project/claude",
        "../outside",
        "linked",
    ];
    for value in values {
        let value = home.home.join(value);
        let real = fs::canonicalize(&value).unwrap();
        let places = places(&home, &value);
        fs::create_dir_all(entry(&home, &real, &home.project)).unwrap();
        let earlier = entry(&home, &real, &home.home).join(format!("{SESSION}.jsonl"));
        fs::create_dir_all(earlier.parent().unwrap()).unwrap();
        fs::write(&earlier, "").unwrap();
        for level in BELOW_FULL {
            let reach = reach(level, &places);

            expect(&reach, &real, &OWN);
            assert_eq!(
                reach.shown().get(&entry(&home, &real, &home.project)),
                Show::Write
            );
            assert_eq!(reach.shown().get(&earlier), Show::Write, "{level}");
            for file in ["settings.json", ".credentials.json", "new.txt"] {
                assert!(!reach.editable().get(&real.join(file)), "{file} {level}");
            }
        }
    }
}

#[test]
fn claude_codes_file_tools_are_denied_a_moved_home() {
    let home = fixture(&["elsewhere/claude"]);
    let moved = home.home.join("elsewhere/claude");
    for level in BELOW_FULL {
        let settings = claude_settings(&reach(level, &places(&home, &moved))).to_string();
        let history = moved.join("history.jsonl").display().to_string();
        assert!(settings.contains(&format!("Read(/{history}")), "{settings}");
        let listed = moved.join("settings.json");
        assert!(super::moved::denies(&home, &settings, "Edit", &listed));
    }
}

#[test]
fn config_json_is_configuration_in_the_default_home_too() {
    let home = fixture(&[".claude"]);
    let places = home.places(None, Vec::new());
    for level in BELOW_FULL {
        assert_eq!(
            reach(level, &places)
                .shown()
                .get(&home.home.join(".claude/.config.json")),
            Show::Read
        );
    }
    fs::remove_file(home.home.join(".claude/.config.json")).unwrap();
    fs::remove_file(home.home.join(".claude/.claude.json")).unwrap();
    for level in BELOW_FULL {
        expect(
            &reach(level, &places),
            &home.home,
            &[
                (".claude/.config.json", Show::Omit),
                (".claude.json", Show::Omit),
            ],
        );
    }
}

#[test]
fn a_variable_that_is_relative_or_holds_the_home_directory_changes_nothing() {
    let home = fixture(&[".claude"]);
    let parent = home.home.parent().unwrap().to_owned();
    let rules = |places: &Places, level| {
        reach(level, places)
            .shown()
            .iter()
            .map(|(path, show)| (path.to_owned(), show))
            .collect::<Vec<_>>()
    };
    let unset = home.places(Some(SESSION), vec![home.folder.clone()]);
    for value in [
        PathBuf::new(),
        PathBuf::from("relative"),
        home.home.clone(),
        parent,
        PathBuf::from("/"),
    ] {
        for level in BELOW_FULL {
            assert_eq!(
                rules(&places(&home, &value), level),
                rules(&unset, level),
                "{value:?} {level}"
            );
        }
    }
}

#[test]
fn a_folder_that_is_the_moved_home_stays_closed_to_claude_codes_file_tools() {
    let home = fixture(&["elsewhere/claude"]);
    let moved = home.home.join("elsewhere/claude");
    let places = Places {
        folders: vec![moved.clone()],
        ..places(&home, &moved)
    };

    let reach = reach(AccessLevel::FolderAccess, &places);

    expect(
        &reach,
        &moved,
        &[("settings.json", Show::Read), ("notes.txt", Show::Write)],
    );
    assert!(!reach.editable().get(&moved.join("notes.txt")));
}

#[test]
fn a_moved_home_among_the_secrets_is_still_the_tasks_own() {
    let home = fixture(&[".codex", ".pi/agent"]);
    for value in [".codex", ".pi/agent"] {
        let moved = home.home.join(value);
        for level in BELOW_FULL {
            let reach = reach(level, &places(&home, &moved));

            assert_eq!(
                reach.shown().get(&moved.join(".credentials.json")),
                Show::Write,
                "{value} {level}"
            );
            assert_eq!(reach.shown().get(&moved.join("settings.json")), Show::Read);
        }
    }
}

#[test]
fn a_moved_home_that_is_config_keeps_startup_entries_read_only() {
    let home = fixture(&[".config"]);
    let config = home.home.join(".config");
    fs::create_dir_all(config.join("fish")).unwrap();
    let codex = Places {
        harness: Harness::Codex,
        codex_home: Some(config.clone()),
        ..home.places(None, Vec::new())
    };
    for places in [places(&home, &config), codex] {
        for level in BELOW_FULL {
            expect(
                &reach(level, &places),
                &config,
                &[("fish/x", Show::Read), ("autostart", Show::Omit)],
            );
        }
    }
}

#[test]
fn a_shared_home_keeps_every_harnesss_configuration() {
    let home = fixture(&["agents"]);
    let shared = home.home.join("agents");
    fs::create_dir_all(shared.join("sessions")).unwrap();
    let claude = places(&home, &shared);
    let codex = Places {
        codex_home: Some(shared.clone()),
        ..claude.clone()
    };
    let pi = Places {
        pi_home: Some(shared.clone()),
        ..claude.clone()
    };
    let codex_task = Places {
        harness: Harness::Codex,
        ..codex.clone()
    };
    for level in BELOW_FULL {
        expect(
            &reach(level, &codex),
            &shared,
            &[
                ("config.toml", Show::Omit),
                ("settings.json", Show::Read),
                ("state_5.sqlite", Show::Omit),
                (".credentials.json", Show::Write),
            ],
        );
        expect(
            &reach(level, &pi),
            &shared,
            &[
                ("models.json", Show::Read),
                (".credentials.json", Show::Write),
            ],
        );
        expect(
            &reach(level, &codex_task),
            &shared,
            &[
                ("settings.json", Show::Read),
                ("hooks", Show::Omit),
                ("projects/-elsewhere/x.jsonl", Show::Omit),
                ("shell-snapshots/a.sh", Show::Omit),
                ("sessions/x", Show::Write),
            ],
        );
    }
}

#[test]
fn full_access_keeps_a_moved_home_writable_in_a_read_only_folder() {
    let home = fixture(&["folder/claude"]);
    let moved = home.folder.join("claude");
    let places = Places {
        read_only: vec![home.folder.clone()],
        ..places(&home, &moved)
    };

    let reach = reach(AccessLevel::FullAccess, &places);

    expect(
        &reach,
        &home.folder,
        &[("claude/x", Show::Write), ("x", Show::Read)],
    );
}

#[test]
fn a_moved_home_inside_a_mandatory_read_only_root_stops_the_sandbox() {
    let home = fixture(&["folder/claude"]);
    let places = Places {
        mandatory_read_only: vec![home.folder.clone()],
        ..places(&home, &home.folder.join("claude"))
    };
    for level in [AccessLevel::Sandboxed, AccessLevel::FullAccess] {
        assert!(
            reach(level, &places).required_read_only.is_some(),
            "{level}"
        );
    }
}

#[test]
fn a_moved_home_is_laid_over_a_writable_directory_around_it() {
    let home = fixture(&["folder/claude", ".claude"]);
    let moved = home.folder.join("claude");
    let own = places(&home, &moved);
    let hidden = Places {
        harness: Harness::Codex,
        ..own.clone()
    };
    for places in [&own, &hidden] {
        let built = |level| reach(level, places).layered().contains(&moved);
        assert!(built(AccessLevel::FolderAccess));
        assert!(built(AccessLevel::HomeAccess));
        assert!(!built(AccessLevel::Sandboxed));
    }
    let default = home.home.join(".claude");
    let reach = reach(AccessLevel::HomeAccess, &places(&home, &default));
    assert!(!reach.layered().contains(&default));
}

#[test]
fn a_home_the_task_only_reads_is_never_sealed() {
    let home = fixture(&["folder/agents"]);
    let shared = home.folder.join("agents");
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        let places = Places {
            harness,
            pi_home: Some(shared.clone()),
            ..places(&home, &shared)
        };
        let reach = reach(AccessLevel::FolderAccess, &places);
        assert!(!reach.sealed().contains(&shared), "{harness:?}");
        assert!(!reach.layered().contains(&shared), "{harness:?}");
    }
}

#[test]
fn a_moved_home_at_or_below_startup_or_secret_places_is_ignored() {
    let home = fixture(&[
        ".claude",
        ".config/fish",
        ".config/fish/state",
        ".ssh/state",
    ]);
    let unset = home.places(Some(SESSION), vec![home.folder.clone()]);
    for value in [".config/fish", ".config/fish/state", ".ssh/state"] {
        let moved = home.home.join(value);
        for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Muse] {
            let baseline = Places {
                harness,
                ..unset.clone()
            };
            let changed = Places {
                claude_home: (harness == Harness::ClaudeCode).then(|| moved.clone()),
                codex_home: (harness == Harness::Codex).then(|| moved.clone()),
                muse_config: (harness == Harness::Muse).then(|| moved.clone()),
                ..baseline.clone()
            };
            for level in BELOW_FULL {
                let expected = reach(level, &baseline);
                let actual = reach(level, &changed);
                assert_eq!(
                    actual.shown().get(&moved),
                    expected.shown().get(&moved),
                    "{value} {harness:?} {level}"
                );
            }
        }
    }
}

#[test]
fn transcript_rules_never_grant_a_linked_entry_or_its_session() {
    let home = fixture(&[".claude", "outside"]);
    let claude = home.home.join(".claude");
    let target = home.home.join("outside");
    let places = home.places(Some(SESSION), Vec::new());
    fs::create_dir_all(claude.join("projects")).unwrap();
    fs::write(target.join(format!("{SESSION}.jsonl")), "").unwrap();
    for directory in [&places.working_directory, &places.home] {
        symlink(&target, entry(&home, &claude, directory)).unwrap();
    }
    let reach = reach(AccessLevel::Sandboxed, &places);
    assert_eq!(reach.shown().get(&target), Show::Omit);
    assert_eq!(
        reach.shown().get(&target.join(format!("{SESSION}.jsonl"))),
        Show::Omit
    );
}

#[test]
fn a_rejected_moved_home_stays_hidden_from_other_harnesses() {
    let home = fixture(&[".config/fish/state"]);
    let moved = home.home.join(".config/fish/state");
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Muse] {
        let places = Places {
            harness,
            claude_home: (harness != Harness::ClaudeCode).then(|| moved.clone()),
            codex_home: (harness != Harness::Codex).then(|| moved.clone()),
            ..home.places(None, Vec::new())
        };
        let shared = Places {
            claude_home: Some(moved.clone()),
            codex_home: Some(moved.clone()),
            ..places.clone()
        };
        for places in [places, shared] {
            let reach = reach(AccessLevel::HomeAccess, &places);
            assert_eq!(
                reach.shown().get(&moved.join(".credentials.json")),
                Show::Omit
            );
        }
    }
}
