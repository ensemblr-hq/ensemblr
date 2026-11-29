//! The right-click menu of a file the Task shows, and the places the Task's
//! header opens in the file manager: what each lists, and when a file's
//! items are greyed out.

use std::path::{Path, PathBuf};

use ensemblr_lang::Msg;

use crate::model::skills::is_skill_file;
use crate::words::{msg, tr};

/// What a file's menu says when the file is gone (THE-267 keeps the
/// record of a file Storage deleted).
pub(crate) const MISSING: Msg = msg("composer-menu-missing");

/// The tools whose input names the one file Claude read, wrote or edited,
/// and the field it is in.
const FILE_TOOLS: [(&str, &str); 5] = [
    ("Read", "file_path"),
    ("Write", "file_path"),
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// One item of a file's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileItem {
    /// Opens the file in its default app, or shows a runnable one in its
    /// folder.
    Open,
    /// Opens the file's folder with the file selected.
    ShowInFolder,
    /// Asks which app to open the file in.
    OpenWith,
    /// Puts the file's path on the clipboard.
    CopyPath,
    /// Puts the picture itself on the clipboard.
    CopyImage,
    /// Opens Settings' Skills with the file in the editor as a new Skill.
    AddToSkills,
}

impl FileItem {
    /// What the item says.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Open => tr("composer-menu-open"),
            Self::ShowInFolder => tr("composer-menu-show-in-folder"),
            Self::OpenWith => tr("composer-menu-open-with"),
            Self::CopyPath => tr("composer-menu-copy-path"),
            Self::CopyImage => tr("composer-menu-copy-image"),
            Self::AddToSkills => tr("composer-menu-add-to-skills"),
        }
    }
}

/// A file's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileMenu {
    /// The items that open the file, in order.
    pub(crate) opening: Vec<FileItem>,
    /// The items that copy it, in order, under a separator.
    pub(crate) copying: Vec<FileItem>,
    /// The items that take it somewhere else in the app, under a separator
    /// of their own: a `SKILL.md` can become a Skill.
    pub(crate) adding: Vec<FileItem>,
    /// Whether the file is gone: every item is greyed out and the menu
    /// says [`MISSING`].
    pub(crate) missing: bool,
}

/// The menu of the file at `path`: `picture` when it shows as a picture,
/// which copies as one too, and `exists` when it is still on disk.
pub(crate) fn file_menu(path: &Path, picture: bool, exists: bool) -> FileMenu {
    let mut copying = vec![FileItem::CopyPath];
    if picture {
        copying.push(FileItem::CopyImage);
    }
    FileMenu {
        opening: vec![FileItem::Open, FileItem::ShowInFolder, FileItem::OpenWith],
        copying,
        adding: if is_skill_file(path) {
            vec![FileItem::AddToSkills]
        } else {
            Vec::new()
        },
        missing: !exists,
    }
}

/// A place the Task's header opens in the file manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TaskPlace {
    /// The Task's Scratch.
    Scratch,
    /// Its Project's directory, where the Instructions are.
    ProjectDirectory,
    /// A Folder it reaches, its own or its Project's.
    Folder(PathBuf),
}

impl TaskPlace {
    /// What the header's menu calls it.
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Scratch => tr("main-window-place-scratch").to_owned(),
            Self::ProjectDirectory => tr("main-window-place-project-directory").to_owned(),
            Self::Folder(path) => path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            ),
        }
    }
}

/// The places of a Task: its Scratch, then its Project's directory when
/// it is `in_project`, then the Project's Folders and its own, each once.
pub(crate) fn task_places(
    in_project: bool,
    project_folders: &[PathBuf],
    own: &[PathBuf],
) -> Vec<TaskPlace> {
    let mut places = vec![TaskPlace::Scratch];
    if in_project {
        places.push(TaskPlace::ProjectDirectory);
    }
    for folder in project_folders.iter().chain(own) {
        let place = TaskPlace::Folder(folder.clone());
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

/// The file a tool call read, wrote or edited, from its name and its
/// input, when it names one by its whole path.
pub(crate) fn tool_file(tool: &str, input: &str) -> Option<PathBuf> {
    let (_, field) = FILE_TOOLS.iter().find(|(name, _)| *name == tool)?;
    let input: serde_json::Value = serde_json::from_str(input).ok()?;
    let path = Path::new(input.get(field)?.as_str()?);
    path.is_absolute().then(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{FileItem, TaskPlace, file_menu, task_places, tool_file};

    #[test]
    fn every_file_opens_shows_and_copies_its_path_and_a_picture_copies_itself() {
        let document = file_menu(Path::new("/s/notes.md"), false, true);
        assert_eq!(
            document.opening,
            [FileItem::Open, FileItem::ShowInFolder, FileItem::OpenWith]
        );
        assert_eq!(document.copying, [FileItem::CopyPath]);
        assert!(!document.missing);

        let picture = file_menu(Path::new("/s/chart.png"), true, true);
        assert_eq!(picture.copying, [FileItem::CopyPath, FileItem::CopyImage]);
    }

    #[test]
    fn a_missing_files_menu_says_it_is_gone() {
        assert!(file_menu(Path::new("/s/chart.png"), true, false).missing);
    }

    #[test]
    fn only_a_skill_md_offers_to_become_a_skill() {
        let skill = file_menu(Path::new("/s/skill.md"), false, true);
        assert_eq!(skill.adding, [FileItem::AddToSkills]);
        assert_eq!(FileItem::AddToSkills.label(), "Add to Skills…");

        let notes = file_menu(Path::new("/s/notes.md"), false, true);
        assert_eq!(notes.adding, Vec::<FileItem>::new());
    }

    #[test]
    fn a_task_alone_opens_only_its_scratch() {
        assert_eq!(task_places(false, &[], &[]), [TaskPlace::Scratch]);
    }

    #[test]
    fn a_task_in_a_project_lists_scratch_the_project_directory_and_every_folder_once() {
        let shared = PathBuf::from("/home/ada/Taxes");
        let own = PathBuf::from("/home/ada/Receipts");
        assert_eq!(
            task_places(
                true,
                std::slice::from_ref(&shared),
                &[own.clone(), shared.clone()]
            ),
            [
                TaskPlace::Scratch,
                TaskPlace::ProjectDirectory,
                TaskPlace::Folder(shared),
                TaskPlace::Folder(own),
            ]
        );
        assert_eq!(
            TaskPlace::Folder("/home/ada/Receipts".into()).label(),
            "Receipts"
        );
        assert_eq!(TaskPlace::Folder("/".into()).label(), "/");
    }

    #[test]
    fn the_file_a_read_write_or_edit_names_is_its_file() {
        assert_eq!(
            tool_file("Read", r#"{"file_path":"/s/notes.md","limit":20}"#),
            Some(PathBuf::from("/s/notes.md"))
        );
        assert_eq!(
            tool_file("NotebookEdit", r#"{"notebook_path":"/s/a.ipynb"}"#),
            Some(PathBuf::from("/s/a.ipynb"))
        );
        assert_eq!(tool_file("Bash", r#"{"command":"ls /s"}"#), None);
        assert_eq!(tool_file("Write", r#"{"file_path":"notes.md"}"#), None);
        assert_eq!(tool_file("Edit", "not json"), None);
    }
}
