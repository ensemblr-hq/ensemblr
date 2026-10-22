//! What a Task reaches of its Project's Memory and of Concierge Skills
//! (ADR 0090).

use std::os::unix::fs::symlink;

use concierge_core::{AccessLevel, Harness};

use super::Fixture;
use crate::config::Config;
use crate::places::Places;
use crate::reach::{Reach, Show};

#[test]
fn a_task_writes_its_own_projects_memory_reads_the_skills_and_sees_no_other_memory() {
    let home = Fixture::new(&[
        "data/memory/mine/MEMORY.md",
        "data/memory/theirs/MEMORY.md",
        "data/skills/skills/report/SKILL.md",
        "data/secret",
    ]);
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
        ] {
            let places = Places {
                harness,
                memory: Some(home.home.join("data/memory/mine")),
                skills: Some(home.home.join("data/skills")),
                private: vec![home.home.join("data")],
                ..home.places(None, Vec::new())
            };
            let reach = Reach::new(level, &places, &Config::default()).unwrap();
            let at = format!("{harness:?} at {level}");

            assert_eq!(
                home.shown(&reach, "data/memory/mine/MEMORY.md"),
                Show::Write,
                "{at}"
            );
            assert!(
                reach
                    .editable()
                    .get(&home.home.join("data/memory/mine/new.md")),
                "{at}"
            );
            assert_eq!(
                home.shown(&reach, "data/memory/theirs/MEMORY.md"),
                Show::Omit,
                "{at}"
            );
            assert_eq!(
                home.shown(&reach, "data/skills/skills/report/SKILL.md"),
                Show::Read,
                "{at}"
            );
            assert!(
                !reach
                    .editable()
                    .get(&home.home.join("data/skills/skills/report/SKILL.md")),
                "{at}"
            );
            assert_eq!(home.shown(&reach, "data/secret"), Show::Omit, "{at}");
        }
    }
}

#[test]
fn a_link_left_in_the_memorys_place_shows_nothing() {
    let home = Fixture::new(&["data/memory/real/MEMORY.md", "data/secret"]);
    symlink(home.home.join("data"), home.home.join("data/memory/mine")).unwrap();
    let places = Places {
        memory: Some(home.home.join("data/memory/mine")),
        private: vec![home.home.join("data")],
        ..home.places(None, Vec::new())
    };
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();

    assert_eq!(home.shown(&reach, "data/secret"), Show::Omit);
    assert_eq!(home.shown(&reach, "data/memory/real/MEMORY.md"), Show::Omit);
}

#[test]
fn a_task_in_no_project_sees_no_memory() {
    let home = Fixture::new(&["data/memory/theirs/MEMORY.md"]);
    let places = Places {
        private: vec![home.home.join("data")],
        project: None,
        ..home.places(None, Vec::new())
    };
    let reach = Reach::new(AccessLevel::HomeAccess, &places, &Config::default()).unwrap();

    assert_eq!(
        home.shown(&reach, "data/memory/theirs/MEMORY.md"),
        Show::Omit
    );
}
