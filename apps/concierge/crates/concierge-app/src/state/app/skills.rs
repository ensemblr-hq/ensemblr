//! What [`AppState`] does for the Skills: taking a `SKILL.md` from an
//! Output to Settings' Skills section, where the user reviews it and saves
//! it as a Concierge Skill. Below Full access an agent can't change the
//! Skills, so it drafts the file in its Scratch and the user adds it.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context};

use super::AppState;
use crate::desktop::open_plain_file;
use crate::model::selection::SettingsSection;
use crate::words::{tr, tr_with};

/// The most of a `SKILL.md` the app reads. A Skill is a page or two of
/// instructions; a bigger file is something else.
const MAX_BYTES: u64 = 256 * 1024;

impl AppState {
    /// Reads the `SKILL.md` at `path` and opens Settings' Skills section
    /// with its text in the editor as a new Skill. Nothing is saved: the
    /// user reads it first. A file that can't be read, or isn't text, shows
    /// in the error notice instead.
    pub(crate) fn add_to_skills(path: PathBuf, cx: &mut Context<'_, Self>) {
        let reading = {
            let path = path.clone();
            cx.background_spawn(async move { read_skill_file(&path) })
        };
        cx.spawn(async move |this, cx| {
            let text = reading.await;
            let _gone = this.update(cx, |this, cx| match text {
                Ok(text) => {
                    this.skill_draft = Some(text);
                    this.show_settings_section(SettingsSection::Skills, cx);
                }
                Err(reason) => {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    this.report(
                        tr_with(
                            "app-couldnt-add-skill",
                            &[("name", name.into()), ("reason", reason.into())],
                        ),
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    /// Leaves `text` waiting as the Output's menu does once it has read the
    /// file.
    #[cfg(test)]
    pub(crate) fn leave_skill_draft(&mut self, text: &str) {
        self.skill_draft = Some(text.to_owned());
    }

    /// The `SKILL.md` text waiting to become a new Skill, taken once by the
    /// Skills section.
    pub(crate) const fn take_skill_draft(&mut self) -> Option<String> {
        self.skill_draft.take()
    }
}

/// The text of the file at `path`, or why it can't be one: too big, not
/// readable, or not UTF-8.
fn read_skill_file(path: &Path) -> Result<String, String> {
    let file = open_plain_file(path).map_err(|error| error.to_string())?;
    let mut text = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(tr("app-skill-too-big").to_owned());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::{MAX_BYTES, read_skill_file};
    use crate::model::selection::SettingsSection;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;

    /// A directory for the test's files, made new.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("concierge-{name}-{}", std::process::id()));
        let _gone = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[gpui::test]
    fn adding_a_skill_md_opens_the_skills_section_with_its_text_waiting(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let dir = scratch("add-skill");
        let file = dir.join("SKILL.md");
        std::fs::write(
            &file,
            "---\nname: invoices\ndescription: Files them.\n---\n",
        )
        .unwrap();

        app.update(cx, |_, cx| AppState::add_to_skills(file, cx));
        cx.run_until_parked();

        app.update(cx, |app, _| {
            assert_eq!(app.settings_section(), SettingsSection::Skills);
            assert_eq!(
                app.take_skill_draft().as_deref(),
                Some("---\nname: invoices\ndescription: Files them.\n---\n")
            );
            // The text is taken once.
            assert_eq!(app.take_skill_draft(), None);
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui::test]
    fn a_skill_md_that_cant_be_read_says_so_and_opens_nothing(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));

        app.update(cx, |_, cx| {
            AppState::add_to_skills("/nowhere/SKILL.md".into(), cx);
        });
        cx.run_until_parked();

        app.update(cx, |app, _| {
            assert!(
                app.error()
                    .is_some_and(|error| error.starts_with("Couldn't add SKILL.md to the Skills")),
                "{:?}",
                app.error()
            );
            assert_eq!(app.take_skill_draft(), None);
            assert_ne!(app.settings_section(), SettingsSection::Skills);
        });
    }

    #[test]
    fn a_skill_file_reads_as_text_unless_it_is_too_big_or_not_text() {
        let dir = std::env::temp_dir().join(format!("concierge-skill-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let small = dir.join("SKILL.md");
        std::fs::write(&small, "---\nname: a\n---\n").unwrap();
        assert_eq!(read_skill_file(&small).unwrap(), "---\nname: a\n---\n");

        let big = dir.join("big.md");
        std::fs::write(&big, vec![b'a'; usize::try_from(MAX_BYTES).unwrap() + 1]).unwrap();
        assert!(read_skill_file(&big).unwrap_err().contains("too big"));

        let binary = dir.join("binary.md");
        std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
        assert!(read_skill_file(&binary).is_err());

        assert!(read_skill_file(&dir.join("missing.md")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
