//! Muse's skills: the folder a process reads them from, and `skill/list`'s
//! rows as slash commands.
//!
//! `TBH_USER_SKILLS_HOME` replaces the user's own skills folder, so the
//! folder built here holds both ours and theirs. Muse names a skill by its
//! `SKILL.md`'s `name` and follows links.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_harness::SlashCommand;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::wire::with;

/// The file that makes a folder a skill.
const SKILL: &str = "SKILL.md";

/// The folder below the data folder that holds the built skills folders.
const HOMES: &str = "skill-homes";

/// What one entry of a skills folder is made from.
#[derive(Debug, PartialEq, Eq)]
enum Source {
    /// A link to a skill's own folder.
    Link(PathBuf),
    /// A copy of a skill's folder, its files by relative path.
    Copy(BTreeMap<PathBuf, Vec<u8>>),
}

/// The user's own Muse skills folder, from the `data_home` their
/// `XDG_DATA_HOME` names and their `home`.
pub(crate) fn user_skills_directory(
    data_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    data_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home.map(|home| PathBuf::from(home).join(".local/share")))
        .map(|data| data.join("muse/skills"))
}

/// The `name` in the frontmatter of the `SKILL.md` text `skill`.
fn frontmatter_name(skill: &str) -> Option<&str> {
    let mut lines = skill.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    lines
        .take_while(|line| line.trim_end() != "---")
        .find_map(|line| line.strip_prefix("name:"))
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty())
}

/// `skill`'s text with its frontmatter `name` set to `name`.
fn renamed(skill: &str, name: &str) -> String {
    let mut inside = false;
    let mut done = false;
    let mut text = String::new();
    for (index, line) in skill.split_inclusive('\n').enumerate() {
        if line.trim_end() == "---" {
            inside = index == 0;
        }
        if inside && !done && line.starts_with("name:") {
            for part in ["name: \"", name, "\"\n"] {
                text.push_str(part);
            }
            done = true;
        } else {
            text.push_str(line);
        }
    }
    text
}

/// Each folder in `root` that holds a `SKILL.md`, as (name Muse gives it,
/// entry name, folder), sorted by entry name. None when `root` is missing.
///
/// # Errors
///
/// The I/O error of reading `root`.
fn skill_folders(root: &Path) -> io::Result<Vec<(String, String, PathBuf)>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut skills = Vec::new();
    for entry in entries {
        let entry = entry?;
        let folder = entry.path();
        let Ok(text) = fs::read_to_string(folder.join(SKILL)) else {
            continue;
        };
        let Ok(directory) = entry.file_name().into_string() else {
            continue;
        };
        let name = frontmatter_name(&text).unwrap_or(&directory).to_owned();
        skills.push((name, directory, folder));
    }
    skills.sort_by(|one, other| one.1.cmp(&other.1));
    Ok(skills)
}

/// Every file below `folder`, by its path relative to `folder`, links left
/// out.
///
/// # Errors
///
/// The I/O error of reading them.
fn contents(folder: &Path) -> io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(folder.join(&relative))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let below = relative.join(entry.file_name());
            if kind.is_dir() {
                pending.push(below);
            } else if kind.is_file() {
                files.insert(below, fs::read(entry.path())?);
            }
        }
    }
    Ok(files)
}

/// The entries of the merged folder, by entry name. A Factory command is a
/// copy named after the command, so `/factory:build` is what Muse calls it;
/// then our `roots`; then the user's skills whose name none of ours took.
///
/// # Errors
///
/// The I/O error of reading a skill.
fn entries(
    roots: &[PathBuf],
    factory: &[(String, PathBuf)],
    user: Option<&Path>,
) -> io::Result<BTreeMap<String, Source>> {
    let mut entries = BTreeMap::new();
    let mut taken = Vec::new();
    let mut copied = Vec::new();
    for (command, file) in factory {
        let Some(folder) = file.parent().filter(|_| file.is_file()) else {
            continue;
        };
        let mut files = contents(folder)?;
        let skill = renamed(&fs::read_to_string(file)?, command);
        files.insert(PathBuf::from(SKILL), skill.into_bytes());
        entries.insert(command.replace(':', "-"), Source::Copy(files));
        taken.push(command.clone());
        copied.push(folder.to_owned());
    }
    let ours = roots.iter().map(|root| (root.as_path(), false));
    for (root, theirs) in ours.chain(user.map(|root| (root, true))) {
        for (name, directory, folder) in skill_folders(root)? {
            let clash = taken.contains(&name) || entries.contains_key(&directory);
            if copied.contains(&folder) || (theirs && clash) || entries.contains_key(&directory) {
                continue;
            }
            taken.push(name);
            entries.insert(directory, Source::Link(folder));
        }
    }
    Ok(entries)
}

/// The name of the folder holding `entries`: a digest of all they are made
/// from.
fn digest(entries: &BTreeMap<String, Source>) -> String {
    let mut hasher = Sha256::new();
    let mut add = |part: &[u8]| {
        hasher.update(part.len().to_le_bytes());
        hasher.update(part);
    };
    for (name, source) in entries {
        add(name.as_bytes());
        match source {
            Source::Link(target) => add(target.as_os_str().as_encoded_bytes()),
            Source::Copy(files) => {
                for (path, bytes) in files {
                    add(path.as_os_str().as_encoded_bytes());
                    add(bytes);
                }
            }
        }
    }
    let mut digest = ensemblr_base::hex::encode(&hasher.finalize());
    digest.truncate(32);
    digest
}

/// Writes `entries` into the empty folder `directory`.
///
/// # Errors
///
/// The I/O error of writing them.
fn fill(directory: &Path, entries: &BTreeMap<String, Source>) -> io::Result<()> {
    for (name, source) in entries {
        let entry = directory.join(name);
        match source {
            Source::Link(target) => symlink(target, entry)?,
            Source::Copy(files) => {
                for (relative, bytes) in files {
                    let path = entry.join(relative);
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::write(path, bytes)?;
                }
            }
        }
    }
    Ok(())
}

/// The folder for `TBH_USER_SKILLS_HOME`, below the data folder `data`: the
/// skills of our skill `roots`, the `factory` commands' as
/// [`ensemblr_harness::factory_files`] names them, and the `user`'s own, ours
/// winning a name clash. It is made under a temporary name and renamed, so no
/// process sees half of one. Blocks on the file system.
///
/// # Errors
///
/// The I/O error of reading a skill or writing the folder.
pub(crate) fn merged_folder(
    data: &Path,
    roots: &[PathBuf],
    factory: &[(String, PathBuf)],
    user: Option<&Path>,
) -> io::Result<PathBuf> {
    let entries = entries(roots, factory, user)?;
    let homes = data.join(HOMES);
    let home = homes.join(digest(&entries));
    if home.is_dir() {
        return Ok(home);
    }
    fs::create_dir_all(&homes)?;
    let staging = tempfile::tempdir_in(&homes)?;
    fill(staging.path(), &entries)?;
    match fs::rename(staging.path(), &home) {
        Ok(()) => Ok(home),
        Err(_) if home.is_dir() => Ok(home),
        Err(error) => Err(error),
    }
}

/// Muse's own command, which the session sends as `session/compact`.
const COMPACT: &str = "compact";

/// The slash commands of a session: the skills in `skill/list`'s answer,
/// named by the selector a `skill` part submits, and `/compact`.
pub(crate) fn commands(answer: &Value) -> Vec<SlashCommand> {
    let command = |name: &str, description: &str, argument_hint: &str| SlashCommand {
        name: name.to_owned(),
        description: description.to_owned(),
        argument_hint: argument_hint.to_owned(),
        terminal_only: false,
    };
    let rows = answer.get("skills").and_then(Value::as_array);
    let mut commands: Vec<SlashCommand> = rows
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let text = |name: &str| row.get(name).and_then(Value::as_str);
            Some(command(
                text("selector").filter(|selector| *selector != COMPACT)?,
                text("description").unwrap_or_default(),
                text("argumentHint").unwrap_or_default(),
            ))
        })
        .collect();
    commands.push(command(COMPACT, "Summarize the conversation so far", ""));
    commands
}

/// The `input` of a `turn/start` or `turn/steer` for the message `text`: a
/// `skill` part when it opens with one of `known`, else the text.
pub(crate) fn input_parts(text: &str, known: &[SlashCommand]) -> Value {
    let invoked = text.trim_start().strip_prefix('/').and_then(|command| {
        let (name, arguments) = command
            .split_once(char::is_whitespace)
            .unwrap_or((command, ""));
        let skill = known
            .iter()
            .find(|skill| skill.name == name && name != COMPACT)?;
        Some((skill, arguments.trim()))
    });
    let Some((skill, arguments)) = invoked else {
        return json!([{"type": "text", "text": text}]);
    };
    let mut part = json!({"type": "skill", "selector": skill.name});
    if !arguments.is_empty() {
        part = with(part, "arguments", arguments);
    }
    json!([part])
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use super::{commands, input_parts, merged_folder, user_skills_directory};

    /// Writes a fixture skill named `name` below `folder`.
    fn skill(folder: &Path, name: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: d\n---\n\nname: body\n"),
        )
        .unwrap();
    }

    /// Returns the sorted entry names in `folder`.
    fn listed(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn ours_and_the_users_share_a_folder_and_ours_win() {
        let root = tempfile::tempdir().unwrap();
        let ours = root.path().join("ours");
        let theirs = root.path().join("theirs");
        skill(&ours.join("review"), "review");
        skill(&theirs.join("my-review"), "review");
        skill(&theirs.join("notes"), "notes");
        let data = root.path().join("data");

        let home = merged_folder(&data, std::slice::from_ref(&ours), &[], Some(&theirs)).unwrap();

        assert_eq!(listed(&home), ["notes", "review"]);
        assert_eq!(
            fs::read_link(home.join("review")).unwrap(),
            ours.join("review")
        );
        assert_eq!(home.parent().unwrap(), data.join("skill-homes"));
        assert_eq!(
            merged_folder(&data, &[ours], &[], Some(&theirs)).unwrap(),
            home
        );
    }

    #[test]
    fn a_factory_command_is_copied_under_its_commands_name() {
        let root = tempfile::tempdir().unwrap();
        let skills_root = root.path().join("plugin/skills");
        let folder = skills_root.join("build");
        skill(&folder, "build");
        fs::write(folder.join("notes.md"), "kept").unwrap();
        let factory = [("factory:build".to_owned(), folder.join("SKILL.md"))];
        let data = root.path().join("data");

        let home = merged_folder(&data, &[skills_root], &factory, None).unwrap();

        assert_eq!(listed(&home), ["factory-build"]);
        let copy = home.join("factory-build");
        assert_eq!(
            fs::read_to_string(copy.join("SKILL.md")).unwrap(),
            "---\nname: \"factory:build\"\ndescription: d\n---\n\nname: body\n"
        );
        assert_eq!(fs::read_to_string(copy.join("notes.md")).unwrap(), "kept");
    }

    #[test]
    fn a_missing_root_is_no_skills() {
        let data = tempfile::tempdir().unwrap();

        let home = merged_folder(data.path(), &[PathBuf::from("/no/such")], &[], None).unwrap();

        assert_eq!(listed(&home), Vec::<String>::new());
    }

    #[test]
    fn the_users_folder_follows_their_data_home() {
        assert_eq!(
            user_skills_directory(Some("/x/data".into()), Some("/home/ada".into())),
            Some("/x/data/muse/skills".into())
        );
        assert_eq!(
            user_skills_directory(None, Some("/home/ada".into())),
            Some("/home/ada/.local/share/muse/skills".into())
        );
        assert_eq!(user_skills_directory(None, None), None);
    }

    #[test]
    fn a_message_that_opens_with_a_skill_becomes_a_skill_part() {
        let known = commands(&json!({"skills": [
            {"selector": "factory:build", "displayName": "b", "description": "Builds",
             "source": "user", "argumentHint": "<spec>"},
            {"displayName": "no selector"},
        ]}));

        let names: Vec<&str> = known.iter().map(|command| command.name.as_str()).collect();
        assert_eq!(names, ["factory:build", "compact"]);
        assert_eq!(known[0].argument_hint, "<spec>");
        assert_eq!(
            input_parts("/factory:build the spec\nnow", &known),
            json!([{"type": "skill", "selector": "factory:build",
                    "arguments": "the spec\nnow"}])
        );
        for text in ["/unknown", "/compact", "run /factory:build", "hi"] {
            assert_eq!(
                input_parts(text, &known),
                json!([{"type": "text", "text": text}])
            );
        }
    }
}
