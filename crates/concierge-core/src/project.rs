//! Projects and what their Tasks share: Folders, Instructions and Memory
//! (ADR 0006).

use crate::folder::Folder;
use crate::id::ProjectId;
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
}

impl Project {
    /// A new Project with no Folders.
    #[must_use]
    pub const fn new(id: ProjectId, name: Name) -> Self {
        Self {
            id,
            name,
            folders: Vec::new(),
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

    /// This Project with `folder` detached.
    #[must_use]
    pub fn without_folder(mut self, folder: &Folder) -> Self {
        self.folders.retain(|attached| attached != folder);
        self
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
    pub const FILE_NAME: &'static str = "CLAUDE.md";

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
    use crate::folder::Folder;
    use crate::id::ProjectId;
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
    fn instructions_live_in_the_projects_claude_md() {
        assert_eq!(Instructions::FILE_NAME, "CLAUDE.md");
    }

    #[test]
    fn whitespace_only_instructions_count_as_empty() {
        assert!(Instructions::new(" \n").is_empty());
        assert!(!Instructions::new("Answer in German.").is_empty());
    }
}
