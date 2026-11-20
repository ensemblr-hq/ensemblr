//! `concierge skill`: Concierge Skills, which every Harness gets in a new
//! Task, listed beside each Harness's own (ADR 0090).

use std::fmt::Write as _;
use std::path::PathBuf;

use clap::Subcommand;
use concierge_client::{Client, SkillsList};
use concierge_core::{AccountChoice, front_matter_value};

use crate::memory::{input_text, out_file};
use crate::render::visible;
use crate::{CliError, out};

/// What to do with Skills.
#[derive(Debug, Subcommand)]
pub(crate) enum SkillCommand {
    /// List Concierge Skills, with whether new Tasks get each, then the
    /// skills each Harness keeps itself, which Concierge only reads.
    List,
    /// Print the `SKILL.md` of a Concierge Skill.
    Show {
        /// The Skill's name.
        name: String,
    },
    #[command(verbatim_doc_comment)]
    /// Make or change a Concierge Skill from its `SKILL.md`, read from
    /// `--file` or else stdin, and print its name. The Skill is named by
    /// the file's front matter, and every Harness gets it in new Tasks.
    ///
    /// A `SKILL.md` starts with front matter between two `---` lines:
    ///
    /// ---
    /// name: tidy-invoices
    /// description: Use when the user asks to sort or rename invoices.
    /// ---
    ///
    /// then the instructions in Markdown. `name:` is lowercase letters,
    /// digits and single hyphens, up to 64 of them, and no hyphen at
    /// either end. `description:` says when to use the Skill and is
    /// required. The whole file is at most 64 KiB.
    ///
    /// A Task at Full access makes a Skill this way. Below Full access a
    /// Task can't change one.
    Save {
        /// Rename this Concierge Skill to the one the text names, instead
        /// of making or changing the one it names.
        #[arg(long, value_name = "NAME")]
        replace: Option<String>,
        /// Read the `SKILL.md` from this file instead of stdin.
        #[arg(long = "file", value_name = "PATH")]
        from: Option<PathBuf>,
    },
    /// Give new Tasks a Concierge Skill, on every Harness.
    Enable {
        /// The Skill's name.
        name: String,
    },
    /// Stop giving new Tasks a Concierge Skill. It stays, and `enable`
    /// brings it back.
    Disable {
        /// The Skill's name.
        name: String,
    },
    /// Delete a Concierge Skill, on every Machine.
    Delete {
        /// The Skill's name.
        name: String,
    },
}

/// Carries out a Skill command.
pub(crate) async fn skill(
    client: &Client,
    command: SkillCommand,
    account: Option<AccountChoice>,
) -> Result<(), CliError> {
    match command {
        SkillCommand::List => out(&skill_table(&client.skills().await?)),
        SkillCommand::Show { name } => out_file(&client.read_skill(name).await?),
        SkillCommand::Save { replace, from } => {
            let text = input_text(from.as_deref(), "the SKILL.md")?;
            let name = front_matter_value(&text, "name");
            // Without `--replace` it makes the Skill or changes the one
            // already called so: the daemon refuses that only to a new one.
            client
                .save_skill_in(replace.or_else(|| name.clone()), text, account)
                .await?;
            let name = name.as_deref().map_or_else(String::new, visible);
            // The name is for scripts, so it goes alone on stdout.
            out(&format!("{name}\n"));
        }
        SkillCommand::Enable { name } => {
            client.set_skill_enabled(name.as_str(), true).await?;
            eprintln!("New Tasks get {} on every Harness.", visible(&name));
        }
        SkillCommand::Disable { name } => {
            client.set_skill_enabled(name.as_str(), false).await?;
            eprintln!("New Tasks no longer get {}.", visible(&name));
        }
        SkillCommand::Delete { name } => {
            client.delete_skill(name.as_str()).await?;
            eprintln!("Deleted {}.", visible(&name));
        }
    }
    Ok(())
}

/// Concierge Skills, then each Harness's own, as text.
fn skill_table(list: &SkillsList) -> String {
    let mut table = String::from("Concierge Skills");
    // Writing to a String can't fail.
    let _infallible = writeln!(
        table,
        " ({})",
        visible(&list.directory.display().to_string())
    );
    if list.concierge.is_empty() {
        table.push_str("  None yet. Add one with `concierge skill save --file SKILL.md`.\n");
    }
    let width = list
        .concierge
        .iter()
        .map(|skill| skill.name.chars().count())
        .max()
        .unwrap_or(0);
    for skill in &list.concierge {
        let name = visible(&skill.name);
        let padding = width.saturating_sub(skill.name.chars().count());
        let _infallible = writeln!(
            table,
            "  {name}{:padding$}  {:3}  {}",
            "",
            if skill.enabled { "on" } else { "off" },
            visible(&skill.description)
        );
    }
    for own in &list.harnesses {
        let _infallible = writeln!(table, "\n{}'s own (read-only)", own.harness);
        if own.skills.is_empty() {
            let places: Vec<String> = own
                .directories
                .iter()
                .map(|directory| visible(&directory.display().to_string()))
                .collect();
            let _infallible = writeln!(table, "  None in {}", places.join(", "));
        }
        for skill in &own.skills {
            let _infallible = write!(table, "  {}", visible(&skill.name));
            if let Some(description) = &skill.description {
                let _infallible = write!(table, "  {}", visible(description));
            }
            table.push('\n');
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_client::{ConciergeSkill, HarnessSkill, HarnessSkills};
    use concierge_core::Harness;

    use super::*;

    fn skill(name: &str, enabled: bool, description: &str) -> ConciergeSkill {
        ConciergeSkill {
            name: name.to_owned(),
            description: description.to_owned(),
            enabled,
            account: AccountChoice::ThisMachineOnly,
        }
    }

    fn list(concierge: Vec<ConciergeSkill>, harnesses: Vec<HarnessSkills>) -> SkillsList {
        SkillsList {
            concierge,
            directory: PathBuf::from("/skills"),
            harnesses,
        }
    }

    #[test]
    fn the_list_shows_concierge_skills_on_or_off_then_each_harnesss_own() {
        let list = list(
            vec![
                skill("a", true, "Does A"),
                skill("long-name", false, "Does B"),
            ],
            vec![HarnessSkills {
                harness: Harness::Pi,
                directories: vec![PathBuf::from("/pi")],
                skills: vec![HarnessSkill {
                    name: "p".to_owned(),
                    description: Some("Does P".to_owned()),
                    path: PathBuf::from("/pi/p/SKILL.md"),
                }],
            }],
        );

        assert_eq!(
            skill_table(&list),
            "Concierge Skills (/skills)\n  a          on   Does A\n  long-name  off  Does B\n\nPi's own (read-only)\n  p  Does P\n"
        );
    }

    #[test]
    fn a_harness_without_skills_says_where_it_looked() {
        let list = list(
            Vec::new(),
            vec![HarnessSkills {
                harness: Harness::Codex,
                directories: vec![PathBuf::from("/c1"), PathBuf::from("/c2")],
                skills: Vec::new(),
            }],
        );

        let table = skill_table(&list);

        assert!(table.contains("concierge skill save"), "{table}");
        assert!(table.contains("None in /c1, /c2"), "{table}");
    }

    #[test]
    fn a_description_cannot_repaint_the_terminal() {
        let table = skill_table(&list(vec![skill("a", true, "\u{1b}[2J")], Vec::new()));

        assert!(!table.contains('\u{1b}'));
    }
}
