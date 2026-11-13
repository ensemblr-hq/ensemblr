//! Projects and what their Tasks share: Folders, Instructions and Memory
//! (ADR 0006).

use crate::ProjectId;
use crate::ensemblr::{self, EnsemblrProject};
use crate::folder::{self, Folder, FolderMode};
use crate::name::Name;

/// A named group of Tasks that share Folders, Instructions and Memory.
///
/// Every Task in the Project gets all three and can still attach more
/// Folders of its own. Instructions and Memory live as plain files in a
/// directory the daemon keeps for the Project; see
/// [`Project::directory_name`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    id: ProjectId,
    name: Name,
    folders: Vec<Folder>,
    /// Its Folders that are read only, each once (ADR 0093).
    read_only: Vec<Folder>,
    /// The Ensemblr Projects its Tasks reach, each once.
    ensemblr_projects: Vec<EnsemblrProject>,
}

impl Project {
    /// A new Project with no Folders.
    #[must_use]
    pub const fn new(id: ProjectId, name: Name) -> Self {
        Self {
            id,
            name,
            folders: Vec::new(),
            read_only: Vec::new(),
            ensemblr_projects: Vec::new(),
        }
    }

    /// The Project's id.
    #[must_use]
    pub const fn id(&self) -> ProjectId {
        self.id
    }

    /// The Project's name.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }

    /// The Folders every Task in the Project gets.
    #[must_use]
    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// This Project under a new name. Its directory, and so its Memory, stay
    /// where they are.
    #[must_use]
    pub fn renamed(self, name: Name) -> Self {
        Self { name, ..self }
    }

    /// This Project with `folder` attached. Attaching a Folder twice changes
    /// nothing.
    #[must_use]
    pub fn with_folder(mut self, folder: Folder) -> Self {
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
        self
    }

    /// This Project with `folder` detached. Its mode goes with it, so a
    /// Folder attached again is read and write unless it says otherwise.
    #[must_use]
    pub fn without_folder(mut self, folder: &Folder) -> Self {
        self.folders.retain(|attached| attached != folder);
        self.read_only.retain(|marked| marked != folder);
        self
    }

    /// This Project with `folder` set to `mode`. Only a Folder it has can be
    /// read only; for any other this changes nothing.
    #[must_use]
    pub fn with_folder_mode(self, folder: Folder, mode: FolderMode) -> Self {
        if !self.folders.contains(&folder) {
            return self;
        }
        Self {
            read_only: folder::marked(self.read_only, folder, mode),
            ..self
        }
    }

    /// What the Project says about `folder`: read and write unless it made
    /// it read only, and for a Folder it doesn't have.
    #[must_use]
    pub fn folder_mode(&self, folder: &Folder) -> FolderMode {
        folder::mode_in(&self.read_only, folder)
    }

    /// Its Folders that are read only, in the order they became so.
    #[must_use]
    pub fn read_only_folders(&self) -> &[Folder] {
        &self.read_only
    }

    /// This Project linked to `projects` instead of what it linked before,
    /// each id once, where it first appears.
    #[must_use]
    pub fn with_ensemblr_projects(self, projects: Vec<EnsemblrProject>) -> Self {
        Self {
            ensemblr_projects: ensemblr::each_once(projects),
            ..self
        }
    }

    /// The Ensemblr Projects every Task in the Project reaches.
    #[must_use]
    pub fn ensemblr_projects(&self) -> &[EnsemblrProject] {
        &self.ensemblr_projects
    }

    /// The name of the directory the daemon keeps for this Project.
    ///
    /// Every Task in the Project runs `claude` there. Its Instructions are
    /// the [`Instructions::FILE_NAME`] file inside it, and Claude Code keeps
    /// the Project's Memory under a path derived from it. The name comes from
    /// the id alone, so renaming the Project never moves the directory and
    /// the Memory stays attached.
    #[must_use]
    pub fn directory_name(&self) -> String {
        self.id.to_string()
    }
}

/// Standing guidance Claude follows in every Task of a Project.
///
/// The text of the [`Instructions::FILE_NAME`] file in the Project's
/// directory. Claude Code loads it by itself, because that directory is the
/// Task's working directory. Concierge reads it only to show it or sync it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Instructions(String);

impl Instructions {
    /// The file in the Project's directory that holds the Instructions.
    pub const FILE_NAME: &'static str = ensemblr_base::INSTRUCTIONS_FILE_NAME;

    /// Instructions with the given text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text, as the user wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether there's no guidance at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{Instructions, Project};
    use crate::ProjectId;
    use crate::folder::{Folder, FolderMode};
    use crate::name::Name;

    fn project() -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(1)),
            Name::new("Taxes").unwrap(),
        )
    }

    fn folder(path: &str) -> Folder {
        Folder::new(path).unwrap()
    }

    #[test]
    fn a_project_folder_can_be_made_read_only_and_back() {
        let project = project()
            .with_folder(folder("/home/ada/Receipts"))
            .with_folder_mode(folder("/home/ada/Receipts"), FolderMode::ReadOnly);

        assert_eq!(
            project.folder_mode(&folder("/home/ada/Receipts")),
            FolderMode::ReadOnly
        );
        assert_eq!(
            project
                .with_folder_mode(folder("/home/ada/Receipts"), FolderMode::ReadAndWrite)
                .read_only_folders(),
            []
        );
    }

    #[test]
    fn only_a_folder_the_project_has_can_be_read_only() {
        let project = project().with_folder_mode(folder("/home/ada/Bank"), FolderMode::ReadOnly);

        assert_eq!(project.read_only_folders(), []);
    }

    #[test]
    fn a_detached_folder_takes_its_mode_with_it() {
        let receipts = folder("/home/ada/Receipts");
        let project = project()
            .with_folder(receipts.clone())
            .with_folder_mode(receipts.clone(), FolderMode::ReadOnly)
            .without_folder(&receipts)
            .with_folder(receipts.clone());

        assert_eq!(project.folder_mode(&receipts), FolderMode::ReadAndWrite);
    }

    #[test]
    fn renaming_a_project_keeps_its_directory_and_so_its_memory() {
        let project = project();
        let directory = project.directory_name();

        let renamed = project.renamed(Name::new("Taxes 2026").unwrap());

        assert_eq!(renamed.name().as_str(), "Taxes 2026");
        assert_eq!(renamed.directory_name(), directory);
    }

    #[test]
    fn the_project_directory_is_named_after_the_id() {
        let project = project();

        assert_eq!(project.directory_name(), project.id().to_string());
    }

    #[test]
    fn attaching_a_folder_twice_keeps_one() {
        let project = project()
            .with_folder(folder("/home/ada/Taxes"))
            .with_folder(folder("/home/ada/Taxes"));

        assert_eq!(project.folders(), [folder("/home/ada/Taxes")]);
    }

    #[test]
    fn detaching_a_folder_removes_it() {
        let project = project()
            .with_folder(folder("/home/ada/Taxes"))
            .with_folder(folder("/home/ada/Receipts"))
            .without_folder(&folder("/home/ada/Taxes"));

        assert_eq!(project.folders(), [folder("/home/ada/Receipts")]);
    }

    #[test]
    fn whitespace_only_instructions_count_as_empty() {
        assert!(Instructions::new(" \n").is_empty());
        assert!(!Instructions::new("Answer in German.").is_empty());
    }
}
