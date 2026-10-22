//! Concierge Skills (ADR 0090): `SKILL.md`s kept in the log and synced
//! between Machines, which the daemon writes out for every Harness as one
//! directory, a Claude Code plugin whose `skills` holds the enabled ones.
//! Claude Code loads it with `--plugin-dir`, Codex its `skills` as an extra
//! root, and Pi with `--skill`. Below Full access a Task reads it and
//! can't change it.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use concierge_core::{AccountChoice, Harness, Skill, SkillName, front_matter_value};
use concierge_event::{Event, SkillEvent};
use concierge_harness::SKILLS_DIRECTORY;
use concierge_protocol::{
    ConciergeSkill, Failure, FailureKind, HarnessSkill, HarnessSkills, SkillsList,
};
use concierge_store::{Reader, SkillEntry, Thing};
use tokio::sync::Mutex;

use crate::registry::{Registry, Shared, internal};
use crate::remembered;

/// The plugin's manifest, which names it `concierge`, so Claude Code shows
/// its Skills as `concierge:<name>`.
const MANIFEST: &str = "{\n  \"name\": \"concierge\",\n  \"description\": \"Concierge Skills, \
    which every Task gets whichever agent runs it.\"\n}\n";

/// The plugin directory Claude Code reads its manifest from.
const MANIFEST_DIRECTORY: &str = ".claude-plugin";

/// The manifest's file name.
const MANIFEST_FILE: &str = "plugin.json";

/// A skill's file in its directory.
const SKILL_FILE: &str = "SKILL.md";

/// How many of a Harness's own skills a listing carries.
const MAX_LISTED: usize = 200;

/// How the daemon's copy of the Skills directory stands.
#[derive(Debug, Default)]
pub(crate) struct Written {
    /// How many times it was written, so a warm spare that loaded an
    /// earlier copy knows it is stale.
    generation: AtomicU64,
    /// Held while it is written, so two writes never interleave.
    writing: Mutex<()>,
}

impl Written {
    /// How many times the Skills directory was written since the daemon
    /// started.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

/// The directory of Concierge Skills a new Task gets, written now if it
/// hasn't been since the daemon started. `None` when it can't be written;
/// the Task then starts without them, and the reason is logged.
pub(crate) async fn prepared(shared: &Shared) -> Option<PathBuf> {
    if shared.skills.generation() == 0 {
        // Logged there; the Task starts without them.
        let _ = write_out(shared).await;
    }
    (shared.skills.generation() > 0).then(|| shared.layout.skills())
}

/// Writes the enabled Skills the store holds to the Skills directory, and
/// removes the ones it no longer holds: when the daemon starts, and after
/// every Skill event, this Machine's or another's. A failure is logged,
/// the directory stays as it was, and the error says why.
pub(crate) async fn write_out(shared: &Shared) -> Result<(), String> {
    let _writing = shared.skills.writing.lock().await;
    let entries = match shared.store.read(Reader::skills).await {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Concierge Skills; their directory stays as it was");
            return Err(error.to_string());
        }
    };
    let enabled: BTreeMap<String, String> = entries
        .into_iter()
        .filter(|entry| entry.enabled)
        .map(|entry| {
            (
                entry.skill.name().as_str().to_owned(),
                entry.skill.text().to_owned(),
            )
        })
        .collect();
    let directory = shared.layout.skills();
    let written = tokio::task::spawn_blocking(move || write_directory(&directory, &enabled)).await;
    match written {
        Ok(Ok(())) => {
            shared.skills.generation.fetch_add(1, Ordering::AcqRel);
            Ok(())
        }
        Ok(Err(error)) => {
            tracing::warn!(%error, "couldn't write the Concierge Skills for the Harnesses");
            Err(error.to_string())
        }
        Err(error) => {
            tracing::warn!(%error, "writing the Concierge Skills stopped");
            Err(error.to_string())
        }
    }
}

/// Makes `directory` the plugin that holds `enabled`, by name: the
/// manifest, and one `<name>/SKILL.md` each. A file that already holds
/// what it should isn't written again, so a Harness reading a Skill
/// meanwhile reads it whole; one that changes is written beside it and
/// renamed into place. Anything else in `skills` goes, links included,
/// without following them.
fn write_directory(directory: &Path, enabled: &BTreeMap<String, String>) -> io::Result<()> {
    private_directory(directory)?;
    let manifest = directory.join(MANIFEST_DIRECTORY);
    private_directory(&manifest)?;
    write_if_changed(&manifest.join(MANIFEST_FILE), MANIFEST)?;
    let skills = directory.join(SKILLS_DIRECTORY);
    private_directory(&skills)?;
    for entry in fs::read_dir(&skills)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kept = enabled.contains_key(&name) && entry.file_type()?.is_dir();
        if !kept {
            remove(&entry.path())?;
        }
    }
    for (name, text) in enabled {
        let skill = skills.join(name);
        private_directory(&skill)?;
        write_if_changed(&skill.join(SKILL_FILE), text)?;
    }
    Ok(())
}

/// Removes `path` whatever it is, without following a link.
fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Writes `text` to `path` unless it holds exactly that, through a new
/// file renamed into place. A link at `path` is replaced, never followed.
fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    let is_file = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file());
    if is_file && fs::read(path).is_ok_and(|held| held == text.as_bytes()) {
        return Ok(());
    }
    let directory = path.parent().unwrap_or(path);
    let temporary = directory.join(format!(".written.{}", uuid::Uuid::new_v4().simple()));
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        // Nothing to do if it isn't there.
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Makes `directory`, private to the user, if it isn't there.
fn private_directory(directory: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

/// The skills a Harness keeps in `directories`: each `<name>/SKILL.md`,
/// named by its front matter or else its directory, by name.
fn harness_skills(harness: Harness, directories: Vec<PathBuf>) -> HarnessSkills {
    let mut skills: Vec<HarnessSkill> = directories
        .iter()
        .flat_map(|directory| fs::read_dir(directory).into_iter().flatten().flatten())
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|entry| {
            let path = entry.path().join(SKILL_FILE);
            // `metadata` follows links, as the Harnesses do.
            path.metadata().ok().filter(fs::Metadata::is_file)?;
            let front = read_front(&path);
            Some(HarnessSkill {
                name: front_matter_value(&front, "name")
                    .unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned()),
                description: front_matter_value(&front, "description"),
                path,
            })
        })
        .collect();
    skills.sort_by(|left, right| left.name.cmp(&right.name));
    skills.truncate(MAX_LISTED);
    HarnessSkills {
        harness,
        directories,
        skills,
    }
}

/// The start of the file at `path`, enough for its front matter.
fn read_front(path: &Path) -> String {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let _ = fs::File::open(path).and_then(|file| file.take(4 * 1024).read_to_end(&mut bytes));
    String::from_utf8_lossy(&bytes).into_owned()
}

impl Registry {
    /// Concierge Skills, then each installed Harness's own.
    pub(crate) async fn skills(&self) -> Result<SkillsList, Failure> {
        let entries = self
            .shared
            .store
            .read(|reader| {
                let mut entries = Vec::new();
                for entry in reader.skills()? {
                    let home = reader.home(&Thing::Skill(entry.skill.name().clone()))?;
                    entries.push((entry, home.unwrap_or(AccountChoice::ThisMachineOnly)));
                }
                Ok(entries)
            })
            .await
            .map_err(|error| internal(&error))?;
        let places = self.harness_skill_places();
        let harnesses = tokio::task::spawn_blocking(move || {
            places
                .into_iter()
                .map(|(harness, directories)| harness_skills(harness, directories))
                .collect()
        })
        .await
        .map_err(|error| Failure::new(FailureKind::Internal, error.to_string()))?;
        Ok(SkillsList {
            concierge: entries
                .iter()
                .map(|(entry, home)| concierge_skill(entry, *home))
                .collect(),
            directory: self.shared.layout.skills(),
            harnesses,
        })
    }

    /// The whole `SKILL.md` of the Concierge Skill `name`.
    pub(crate) async fn read_skill(&self, name: String) -> Result<String, Failure> {
        let name = skill_name(&name)?;
        Ok(self.skill(&name).await?.skill.text().to_owned())
    }

    /// Keeps the Skill `text` is, under the name its front matter gives.
    /// With `previous` naming another Skill, that one is renamed: the new
    /// name takes its place, on or off as it was.
    pub(crate) async fn save_skill(
        &self,
        previous: Option<String>,
        text: String,
        account: Option<AccountChoice>,
    ) -> Result<SkillsList, Failure> {
        let skill = Skill::parse(text)
            .map_err(|error| Failure::new(FailureKind::InvalidRequest, error.to_string()))?;
        let previous = previous.as_deref().map(skill_name).transpose()?;
        // A Skill saved again, or renamed, stays in its Account; a new one
        // goes in the one picked, or the Default Account (ADR 0097).
        let names: Vec<SkillName> = [Some(skill.name()), previous.as_ref()]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let saved = self
            .shared
            .store
            .read(move |reader| {
                for name in names {
                    if let Some(home) = reader.home(&Thing::Skill(name))? {
                        return Ok(Some(home));
                    }
                }
                Ok(None)
            })
            .await
            .map_err(|error| internal(&error))?;
        let account = match saved {
            Some(home) => home,
            None => remembered::account::choose(&self.shared, account).await?,
        };
        let mut events = Vec::new();
        match previous.filter(|previous| previous != skill.name()) {
            None => events.push(SkillEvent::Saved(skill)),
            Some(previous) => {
                let renamed = self.skill(&previous).await?;
                if self.find(skill.name()).await?.is_some() {
                    return Err(Failure::new(
                        FailureKind::InvalidRequest,
                        format!(
                            "There's already a Skill called {}. Pick another name.",
                            skill.name()
                        ),
                    ));
                }
                let name = skill.name().clone();
                events.push(SkillEvent::Saved(skill));
                if !renamed.enabled {
                    events.push(SkillEvent::Enabled {
                        skill: name,
                        enabled: false,
                    });
                }
                events.push(SkillEvent::Deleted { skill: previous });
            }
        }
        self.record_skills_in(Some(account), events).await
    }

    /// Turns the Skill `name` on or off for new Tasks.
    pub(crate) async fn set_skill_enabled(
        &self,
        name: String,
        enabled: bool,
    ) -> Result<SkillsList, Failure> {
        let name = skill_name(&name)?;
        self.skill(&name).await?;
        self.record_skills(vec![SkillEvent::Enabled {
            skill: name,
            enabled,
        }])
        .await
    }

    /// Deletes the Skill `name` on every Machine.
    pub(crate) async fn delete_skill(&self, name: String) -> Result<SkillsList, Failure> {
        let name = skill_name(&name)?;
        self.skill(&name).await?;
        self.record_skills(vec![SkillEvent::Deleted { skill: name }])
            .await
    }

    /// Records `events`, writes the Skills out again and lists them.
    async fn record_skills(&self, events: Vec<SkillEvent>) -> Result<SkillsList, Failure> {
        self.record_skills_in(None, events).await
    }

    /// [`Registry::record_skills`], with a Skill the events save going in
    /// `account` when it is given.
    async fn record_skills_in(
        &self,
        account: Option<AccountChoice>,
        events: Vec<SkillEvent>,
    ) -> Result<SkillsList, Failure> {
        let events = events.into_iter().map(Event::Skill).collect();
        let store = &self.shared.store;
        match account {
            Some(account) => store.append_in(account, events, Vec::new()).await,
            None => store.append(events).await,
        }
        .map_err(|error| internal(&error))?;
        write_out(&self.shared).await.map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("The Skills are saved, but new Tasks won't get them yet: {error}"),
            )
        })?;
        self.skills().await
    }

    /// The Skill `name`, or a failure that says there is none.
    async fn skill(&self, name: &SkillName) -> Result<SkillEntry, Failure> {
        self.find(name).await?.ok_or_else(|| {
            Failure::new(
                FailureKind::InvalidRequest,
                format!("There's no Skill called {name}."),
            )
        })
    }

    async fn find(&self, name: &SkillName) -> Result<Option<SkillEntry>, Failure> {
        let name = name.clone();
        self.shared
            .store
            .read(move |reader| reader.skill(&name))
            .await
            .map_err(|error| internal(&error))
    }

    /// Where each installed Harness keeps its own skills.
    fn harness_skill_places(&self) -> Vec<(Harness, Vec<PathBuf>)> {
        let shared = &self.shared;
        let home = shared.layout.home();
        let mut places = Vec::new();
        if let Some(backend) = &shared.backend {
            let claude = backend
                .cli()
                .config_directory()
                .map_or_else(|| home.join(".claude"), PathBuf::from);
            places.push((Harness::ClaudeCode, vec![claude.join("skills")]));
        }
        if let Some(backend) = &shared.codex {
            let codex = backend
                .codex()
                .home_directory()
                .map_or_else(|| home.join(".codex"), PathBuf::from);
            places.push((
                Harness::Codex,
                vec![codex.join("skills"), home.join(".agents/skills")],
            ));
        }
        if let Some(backend) = &shared.pi {
            places.push((Harness::Pi, vec![backend.pi_home().join("skills")]));
        }
        places
    }
}

fn concierge_skill(entry: &SkillEntry, account: AccountChoice) -> ConciergeSkill {
    ConciergeSkill {
        name: entry.skill.name().as_str().to_owned(),
        description: entry.skill.description().to_owned(),
        enabled: entry.enabled,
        account,
    }
}

/// `name` as a Skill's, or a failure for the user.
fn skill_name(name: &str) -> Result<SkillName, Failure> {
    SkillName::new(name)
        .map_err(|error| Failure::new(FailureKind::InvalidRequest, error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled(skills: &[(&str, &str)]) -> BTreeMap<String, String> {
        skills
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
            .collect()
    }

    #[test]
    fn the_enabled_skills_are_written_as_a_claude_code_plugin() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("skills");

        write_directory(
            &directory,
            &enabled(&[("report", "---\nname: report\n---\n")]),
        )
        .unwrap();

        let manifest = fs::read_to_string(directory.join(".claude-plugin/plugin.json")).unwrap();
        assert!(manifest.contains("\"name\": \"concierge\""));
        assert_eq!(
            fs::read_to_string(directory.join("skills/report/SKILL.md")).unwrap(),
            "---\nname: report\n---\n"
        );
    }

    #[test]
    fn a_skill_no_longer_enabled_goes_and_what_a_task_left_there_too() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("skills");
        write_directory(&directory, &enabled(&[("a", "A"), ("b", "B")])).unwrap();
        let outside = root.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep.md"), "mine").unwrap();
        std::os::unix::fs::symlink(&outside, directory.join("skills/planted")).unwrap();
        fs::write(directory.join("skills/stray.md"), "x").unwrap();

        write_directory(&directory, &enabled(&[("b", "B2")])).unwrap();

        let mut left: Vec<String> = fs::read_dir(directory.join("skills"))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["b"]);
        assert_eq!(
            fs::read_to_string(directory.join("skills/b/SKILL.md")).unwrap(),
            "B2"
        );
        assert!(
            outside.join("keep.md").exists(),
            "a link is removed, not followed"
        );
    }

    #[test]
    fn a_harnesss_own_skills_are_listed_by_name_from_their_front_matter() {
        let root = tempfile::tempdir().unwrap();
        let skills = root.path().join("skills");
        for (directory, text) in [
            ("zeta", "---\nname: zeta\ndescription: Last\n---\n"),
            ("alpha-dir", "---\ndescription: First\n---\n"),
            (".hidden", "---\nname: hidden\n---\n"),
        ] {
            fs::create_dir_all(skills.join(directory)).unwrap();
            fs::write(skills.join(directory).join("SKILL.md"), text).unwrap();
        }
        fs::create_dir_all(skills.join("no-skill-file")).unwrap();

        let listed = harness_skills(Harness::Pi, vec![skills.clone(), root.path().join("none")]);

        let names: Vec<&str> = listed
            .skills
            .iter()
            .map(|skill| skill.name.as_str())
            .collect();
        assert_eq!(names, ["alpha-dir", "zeta"]);
        assert_eq!(listed.skills[0].description.as_deref(), Some("First"));
        assert_eq!(listed.directories[0], skills);
    }
}
