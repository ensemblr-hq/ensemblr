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

#[test]
fn claude_codes_file_tools_are_denied_a_moved_codex_home() {
    let home = Fixture::new(&[".config/moved/auth.json"]);
    let moved = home.home.join(".config/moved");
    let places = home.moved_places(Harness::ClaudeCode, None, Some(moved.clone()));

    for level in BELOW_FULL {
        let settings = claude_settings(&reach(level, &places)).to_string();

        for tool in ["Read", "Edit"] {
            // At Sandboxed and Folder access all of `.config` is read, so
            // the rule names the home itself; an edit is denied higher up.
            let denied = moved
                .ancestors()
                .take_while(|path| path.starts_with(&home.home))
                .any(|path| settings.contains(&format!("{tool}(/{}/**)", path.display())));
            assert!(denied, "{tool} {level}: {settings}");
        }
    }
}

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
        // A Claude Code Task reaches its own moved home as far as it did
        // without the other Harness.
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
                // A Task's own home isn't the point here.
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
