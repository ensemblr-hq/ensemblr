//! What Settings' Skills section says, as plain data: the template a new
//! Skill starts from, the question before deleting one, how a Harness's own
//! skills are counted and where they live, and which files are a Skill
//! worth adding (ADR 0090). The view draws them.

use std::path::{Path, PathBuf};

use ensemblr_lang::Msg;

use crate::model::network::shown_path;
use crate::words::{msg, tr, tr_with};

/// The name of the file a Skill is, which an agent writes in its Scratch
/// for the user to add.
pub(crate) const SKILL_FILE: &str = "SKILL.md";

/// What a new Skill starts as: the front matter every Harness reads and a
/// hint of what goes under it.
pub(crate) const TEMPLATE: &str = "\
---
name: my-skill
description: When an agent should use this skill, in one sentence.
---

# My skill

Say what to do, step by step. An agent reads this when the description fits
the job.
";

/// What the section opens with.
pub(crate) const INTRO: Msg = msg("settings-m-skills-intro");

/// What the Concierge Skills' section says under its title.
pub(crate) const CONCIERGE_LINE: Msg = msg("settings-m-skills-concierge-line");

/// What the list says when there are none.
pub(crate) const NONE_YET: Msg = msg("settings-m-skills-none-yet");

/// What the agents' own skills section says under its title.
pub(crate) const HARNESSES_LINE: Msg = msg("settings-m-skills-harnesses-line");

/// What an agent's list says when it holds none.
pub(crate) const NO_OWN: Msg = msg("settings-m-skills-no-own");

/// Whether the file at `path` is a Skill: `SKILL.md`, in any case.
pub(crate) fn is_skill_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(SKILL_FILE))
}

/// The question before deleting the Concierge Skill `name`: its title and
/// what it takes with it.
pub(crate) fn deleting(name: &str) -> (String, &'static str) {
    (
        tr_with("settings-m-skills-delete-title", &[("name", name.into())]),
        tr("settings-m-skills-delete-note"),
    )
}

/// `count` of a Harness's skills, as words: "No skills", "1 skill",
/// "31 skills".
pub(crate) fn counted(count: usize) -> String {
    tr_with("settings-m-skills-counted", &[("count", count.into())])
}

/// Where `harness` keeps its skills, `directories` as the daemon looked:
/// "Looks in `~/.claude/skills`." with each one in backticks, so the view
/// draws them as code.
pub(crate) fn location(directories: &[PathBuf], home: Option<&Path>) -> Option<String> {
    let shown: Vec<String> = directories
        .iter()
        .map(|directory| format!("`{}`", shown_path(directory, home)))
        .collect();
    match shown.as_slice() {
        [] => None,
        [one] => Some(tr_with(
            "settings-m-skills-looks-in-one",
            &[("directory", one.as_str().into())],
        )),
        [first @ .., last] => Some(tr_with(
            "settings-m-skills-looks-in-many",
            &[
                ("first", first.join(", ").into()),
                ("last", last.as_str().into()),
            ],
        )),
    }
}

/// The title of the editor: a new Skill, or the one being edited.
pub(crate) fn editor_title(previous: Option<&str>) -> String {
    previous.map_or_else(
        || tr("settings-m-skills-new-title").to_owned(),
        |name| tr_with("settings-m-skills-edit-title", &[("name", name.into())]),
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{counted, deleting, editor_title, is_skill_file, location};

    #[test]
    fn a_file_named_skill_md_is_a_skill_in_any_case() {
        assert!(is_skill_file(Path::new("/scratch/SKILL.md")));
        assert!(is_skill_file(Path::new("/scratch/skill.md")));
        assert!(is_skill_file(Path::new("/scratch/Skill.MD")));
        assert!(!is_skill_file(Path::new("/scratch/SKILL.md.bak")));
        assert!(!is_skill_file(Path::new("/scratch/my-skill.md")));
        assert!(!is_skill_file(Path::new("/")));
    }

    #[test]
    fn a_harness_counts_its_skills_in_words() {
        assert_eq!(counted(0), "No skills");
        assert_eq!(counted(1), "1 skill");
        assert_eq!(counted(31), "31 skills");
    }

    #[test]
    fn a_harnesss_location_names_every_directory_with_home_as_a_tilde() {
        let home = Path::new("/home/ada");
        let one = [PathBuf::from("/home/ada/.claude/skills")];
        assert_eq!(
            location(&one, Some(home)).as_deref(),
            Some("Looks in `~/.claude/skills`.")
        );
        let two = [
            PathBuf::from("/home/ada/.pi/agent/skills"),
            PathBuf::from("/etc/pi/skills"),
        ];
        assert_eq!(
            location(&two, Some(home)).as_deref(),
            Some("Looks in `~/.pi/agent/skills` and `/etc/pi/skills`.")
        );
        assert_eq!(location(&[], Some(home)), None);
    }

    #[test]
    fn the_deletion_names_the_skill_and_the_editor_the_one_it_edits() {
        assert_eq!(deleting("tax-prep").0, "Delete “tax-prep”?");
        assert_eq!(editor_title(None), "New Skill");
        assert_eq!(editor_title(Some("tax-prep")), "Edit tax-prep");
    }
}
