//! A Codex or Claude Code home a variable moved, as the other Harnesses'
//! Tasks reach it (ADR 0087, ADR 0089).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::Places;
use crate::rules::claude_settings;

const BELOW_FULL: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

impl Fixture {
    /// The places of a Task on `harness` with `claude` and `codex` as the
    /// login shell's `CLAUDE_CONFIG_DIR` and `CODEX_HOME`.
    fn moved_places(
        &self,
        harness: Harness,
        claude: Option<PathBuf>,
        codex: Option<PathBuf>,
    ) -> Places {
        Places {
            harness,
            claude_home: claude,
            codex_home: codex,
            ..self.places(None, vec![self.folder.clone()])
        }
    }
}

/// What a Task in `places` reaches at `level`.
fn reach(level: AccessLevel, places: &Places) -> Reach {
    Reach::new(level, places, &Config::default()).unwrap()
}

#[test]
fn a_moved_home_is_out_of_the_other_harnesses_reach() {
    let home = Fixture::new(&[
        ".config/moved/auth.json",
        "folder/moved/auth.json",
        "elsewhere/real/auth.json",
    ]);
    symlink(
        home.home.join("elsewhere/real"),
        home.home.join(".config/link"),
    )
    .unwrap();
    for (value, real) in [
        (".config/moved", ".config/moved"),
        ("folder/moved", "folder/moved"),
        (".config/link", "elsewhere/real"),
    ] {
        let value = Some(home.home.join(value));
        let login = home.home.join(real).join("auth.json");
        for places in [
            home.moved_places(Harness::ClaudeCode, None, value.clone()),
            home.moved_places(Harness::Pi, None, value.clone()),
            home.moved_places(Harness::Codex, value.clone(), None),
            home.moved_places(Harness::Pi, value.clone(), None),
        ] {
            for level in BELOW_FULL {
                let reach = reach(level, &places);

                assert!(!reach.shows(&login), "{real} {:?} {level}", places.harness);
                assert!(!reach.editable().get(&login), "{real} {level}");
            }
        }
    }
}

/// An edit may be denied by a rule for a directory above the home: below
/// Home access nothing there is writable.
#[test]
fn claude_codes_file_tools_are_denied_a_moved_codex_home() {
    let home = Fixture::new(&[".config/moved/auth.json"]);
    let moved = home.home.join(".config/moved");
    let places = home.moved_places(Harness::ClaudeCode, None, Some(moved.clone()));

    for level in BELOW_FULL {
        let settings = claude_settings(&reach(level, &places)).to_string();

        for tool in ["Read", "Edit"] {
            assert!(
                denies(&home, &settings, tool, &moved),
                "{tool} {level}: {settings}"
            );
        }
    }
}

/// A Claude Code Task reaches its own moved home as far as it did without
/// the other Harness.
#[test]
fn a_task_keeps_its_home_when_another_harness_shares_it_or_is_around_it() {
    let home = Fixture::new(&["agents/auth.json", "agents/own/auth.json"]);
    let around = home.home.join("agents");
    let own = home.home.join("agents/own");
    let login = "agents/own/auth.json";
    for other in [&own, &around] {
        for level in BELOW_FULL {
            let codex = home.moved_places(Harness::Codex, Some(other.clone()), Some(own.clone()));
            let codex_beside_pi = Places {
                pi_home: Some(other.clone()),
                ..home.moved_places(Harness::Codex, None, Some(own.clone()))
            };
            let pi = Places {
                pi_home: Some(own.clone()),
                ..home.moved_places(Harness::Pi, None, Some(other.clone()))
            };

            assert_eq!(home.shown(&reach(level, &codex), login), Show::Write);
            assert_eq!(
                home.shown(&reach(level, &codex_beside_pi), login),
                Show::Write
            );
            assert_eq!(home.shown(&reach(level, &pi), login), Show::Read);
        }
        for level in BELOW_FULL {
            let alone = home.moved_places(Harness::ClaudeCode, Some(own.clone()), None);
            let shared =
                home.moved_places(Harness::ClaudeCode, Some(own.clone()), Some(other.clone()));

            assert_eq!(
                home.shown(&reach(level, &shared), login),
                home.shown(&reach(level, &alone), login),
                "{level}"
            );
        }
    }
}

#[test]
fn the_default_homes_stay_hidden_when_a_variable_points_elsewhere() {
    let home = Fixture::new(&[
        ".claude/.credentials.json",
        ".codex/auth.json",
        "claude-home/auth.json",
        "codex-home/auth.json",
    ]);
    let claude = Some(home.home.join("claude-home"));
    let codex = Some(home.home.join("codex-home"));
    for level in BELOW_FULL {
        let pi = reach(
            level,
            &home.moved_places(Harness::Pi, claude.clone(), codex.clone()),
        );
        let claude_task = reach(
            level,
            &home.moved_places(Harness::ClaudeCode, None, codex.clone()),
        );
        let codex_task = reach(
            level,
            &home.moved_places(Harness::Codex, claude.clone(), None),
        );

        assert_eq!(home.shown(&pi, ".claude/.credentials.json"), Show::Omit);
        assert_eq!(home.shown(&pi, ".codex/auth.json"), Show::Omit);
        assert_eq!(home.shown(&claude_task, ".codex/auth.json"), Show::Omit);
        assert_eq!(
            home.shown(&codex_task, ".claude/.credentials.json"),
            Show::Omit
        );
    }
}

/// Only the other Harnesses' variables are set, never the Task's own.
#[test]
fn a_home_that_is_relative_missing_or_holds_the_home_directory_changes_nothing() {
    let home = Fixture::new(&[".codex/auth.json", ".claude/settings.json", "Documents/x"]);
    fs::create_dir_all(home.home.join("relative")).unwrap();
    let parent = home.home.parent().unwrap().to_owned();
    let rules = |places: &Places, level| {
        reach(level, places)
            .shown()
            .iter()
            .map(|(path, show)| (path.to_owned(), show))
            .collect::<Vec<_>>()
    };
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        for value in [
            PathBuf::from("relative"),
            home.home.join("missing"),
            home.home.clone(),
            parent.clone(),
            Path::new("/").to_owned(),
        ] {
            for level in BELOW_FULL {
                let claude = (harness != Harness::ClaudeCode).then(|| value.clone());
                let codex = (harness != Harness::Codex).then(|| value.clone());
                let moved = home.moved_places(harness, claude, codex);
                let unmoved = home.moved_places(harness, None, None);

                assert_eq!(
                    rules(&moved, level),
                    rules(&unmoved, level),
                    "{harness:?} {value:?} {level}"
                );
            }
        }
    }
}

/// Links `from` in `home`, replacing nothing, to `to` in it.
fn link(home: &Fixture, from: &str, to: &str) {
    let from = home.home.join(from);
    fs::create_dir_all(from.parent().unwrap()).unwrap();
    symlink(home.home.join(to), from).unwrap();
}

/// Whether `settings` deny `tool` on `path` in `home`, by a rule for it or
/// for a directory around it.
pub(super) fn denies(home: &Fixture, settings: &str, tool: &str, path: &Path) -> bool {
    path.ancestors()
        .take_while(|path| path.starts_with(&home.home))
        .any(|path| {
            ["/**", ""]
                .iter()
                .any(|end| settings.contains(&format!("{tool}(/{}{end})", path.display())))
        })
}

#[test]
fn a_protected_link_never_shows_what_the_sandbox_hides() {
    let home = Fixture::new(&[
        ".ssh/id_ed25519",
        ".ssh/cache/key",
        ".codex/auth.json",
        "moved-codex/auth.json",
        "moved-claude/.credentials.json",
        "Documents/letter",
    ]);
    link(&home, "project/.pi", "");
    link(&home, "project/.claude", "moved-codex");
    link(&home, "project/.codex", ".codex");
    link(&home, "project/.mcp.json", ".ssh/id_ed25519");
    link(&home, ".npm", ".ssh/cache");
    link(&home, ".gradle/caches", "moved-codex");
    link(
        &home,
        "codex-own/config.toml",
        "moved-claude/.credentials.json",
    );
    link(&home, "codex-own/AGENTS.md", ".ssh/id_ed25519");
    let claude = home.moved_places(
        Harness::ClaudeCode,
        None,
        Some(home.home.join("moved-codex")),
    );
    let codex = home.moved_places(
        Harness::Codex,
        Some(home.home.join("moved-claude")),
        Some(home.home.join("codex-own")),
    );
    let claude_hidden = [
        "moved-codex/auth.json",
        ".codex/auth.json",
        ".ssh/id_ed25519",
        ".ssh/cache/key",
    ];
    let codex_hidden = [
        "moved-claude/.credentials.json",
        ".ssh/id_ed25519",
        ".ssh/cache/key",
    ];

    for (places, hidden) in [(&claude, &claude_hidden[..]), (&codex, &codex_hidden[..])] {
        for level in BELOW_FULL {
            let reach = reach(level, places);
            let settings = claude_settings(&reach).to_string();

            for file in hidden {
                let path = home.home.join(file);
                assert!(!reach.shows(&path), "{file} {:?} {level}", places.harness);
                for tool in ["Read", "Edit"] {
                    assert!(
                        denies(&home, &settings, tool, &path),
                        "{tool} {file} {:?} {level}: {settings}",
                        places.harness
                    );
                }
            }
            let letter = home.home.join("Documents/letter");
            assert_eq!(reach.shows(&letter), level == AccessLevel::HomeAccess);
        }
    }
}

/// What a link leads to is still read where nothing hides it, so dotfiles kept
/// apart configure the Task, and a Folder that is itself another Harness's
/// home still wins over hiding it.
#[test]
fn a_protected_link_still_shows_what_nothing_hides() {
    let home = Fixture::new(&["dotfiles/claude/settings.json", "moved-codex/auth.json"]);
    link(&home, "project/.claude", "dotfiles/claude");
    link(&home, "project/.codex", "moved-codex");
    let attached = Places {
        folders: vec![home.home.join("moved-codex")],
        ..home.moved_places(
            Harness::ClaudeCode,
            None,
            Some(home.home.join("moved-codex")),
        )
    };

    for level in BELOW_FULL {
        let reach = reach(level, &attached);

        assert_eq!(
            home.shown(&reach, "dotfiles/claude/settings.json"),
            Show::Read,
            "{level}"
        );
        if level.reaches_folders() {
            assert_eq!(home.shown(&reach, "moved-codex/auth.json"), Show::Read);
        }
    }
}
