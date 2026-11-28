//! Whether Claude reads and writes a Folder or only reads it (ADR 0093):
//! the mode a Task has for each of its Folders, the stricter of its
//! Project's and its own, and the choices the Folder's menu offers.

use std::path::{Path, PathBuf};

use concierge_client::ProjectInfo;
use concierge_core::FolderMode;

use crate::model::grants::HELD_BACK;
use crate::words::{msg, tr};
use ensemblr_lang::Msg;

/// What the Read and write choice says.
pub(crate) const READ_AND_WRITE_DETAIL: Msg = msg("projects-mode-read-write-detail");

/// What the Read only choice says.
pub(crate) const READ_ONLY_DETAIL: Msg = msg("projects-mode-read-only-detail");

/// Why a Task can't make one of its Project's Folders read and write.
pub(crate) const PROJECT_KEEPS_READ_ONLY: Msg = msg("projects-mode-project-keeps-read-only");

/// What the error says when the daemon refused to switch a Folder to `mode`.
pub(crate) fn switch_failure(mode: FolderMode) -> &'static str {
    match mode {
        FolderMode::ReadAndWrite => tr("projects-mode-switch-failed-read-write"),
        FolderMode::ReadOnly => tr("projects-mode-switch-failed-read-only"),
    }
}

/// The mode `marks`, a list of read-only Folders, give `folder`.
pub(crate) fn mode_in(marks: &[PathBuf], folder: &Path) -> FolderMode {
    FolderMode::read_only_if(marks.iter().any(|marked| marked == folder))
}

/// `marks` with `folder` marked read only, or no longer marked, as `mode`
/// says. The order of the others stays.
pub(crate) fn marked(marks: &[PathBuf], folder: &Path, mode: FolderMode) -> Vec<PathBuf> {
    let others = marks.iter().filter(|marked| *marked != folder).cloned();
    if mode.is_read_only() {
        others.chain([folder.to_path_buf()]).collect()
    } else {
        others.collect()
    }
}

/// A Folder's setting as a Task, or an Automation's Runs, have it: their
/// own, and what their Project gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FolderModes {
    /// The Task's own setting.
    pub(crate) own: FolderMode,
    /// The Project's: Read and write for a Folder that isn't the Project's.
    pub(crate) project: FolderMode,
}

impl FolderModes {
    /// The settings of `folder` given the Task's own read-only `marks` and
    /// its Project's `project_marks` (empty for a Task in no Project).
    pub(crate) fn of(folder: &Path, marks: &[PathBuf], project_marks: &[PathBuf]) -> Self {
        Self {
            own: mode_in(marks, folder),
            project: mode_in(project_marks, folder),
        }
    }

    /// The settings of `folder` in a Task with the read-only `marks`, in
    /// `project` if it has one. The Project's setting counts whenever the
    /// Project has the Folder, even one the Task attached itself too: the
    /// daemon keeps it read only either way (ADR 0093).
    pub(crate) fn in_task(folder: &Path, marks: &[PathBuf], project: Option<&ProjectInfo>) -> Self {
        let project_marks = project.map_or(&[][..], |project| project.read_only.as_slice());
        Self::of(folder, marks, project_marks)
    }

    /// What Claude can do in the Folder: the stricter of the two.
    pub(crate) fn mode(self) -> FolderMode {
        self.own.stricter(self.project)
    }

    /// The Folder's menu, its mode checked. Read and write can't be chosen
    /// while the Project keeps the Folder read only, nor while `held_back`
    /// unless it already is: it widens what Claude can do.
    pub(crate) fn choices(self, held_back: bool) -> [ModeChoice; 2] {
        let current = self.mode();
        let checked = |mode| current == mode;
        let (detail, enabled) = if self.project.is_read_only() {
            (PROJECT_KEEPS_READ_ONLY.get(), false)
        } else if held_back && current.is_read_only() {
            (HELD_BACK.get(), false)
        } else {
            (READ_AND_WRITE_DETAIL.get(), true)
        };
        [
            ModeChoice {
                mode: FolderMode::ReadAndWrite,
                detail,
                checked: checked(FolderMode::ReadAndWrite),
                enabled,
            },
            ModeChoice {
                mode: FolderMode::ReadOnly,
                detail: READ_ONLY_DETAIL.get(),
                checked: checked(FolderMode::ReadOnly),
                enabled: true,
            },
        ]
    }
}

/// One item of a Folder's mode menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModeChoice {
    pub(crate) mode: FolderMode,
    /// The line under its name: what it lets Claude do, or why it can't be
    /// chosen.
    pub(crate) detail: &'static str,
    /// Whether it is the Folder's mode now.
    pub(crate) checked: bool,
    pub(crate) enabled: bool,
}

impl ModeChoice {
    /// Its name: "Read and write" or "Read only".
    pub(crate) const fn label(self) -> &'static str {
        self.mode.label()
    }
}

/// The menu of a button that attaches a Folder: either mode, the default
/// first, neither checked.
pub(crate) fn attach_choices() -> [ModeChoice; 2] {
    [
        (FolderMode::ReadAndWrite, READ_AND_WRITE_DETAIL.get()),
        (FolderMode::ReadOnly, READ_ONLY_DETAIL.get()),
    ]
    .map(|(mode, detail)| ModeChoice {
        mode,
        detail,
        checked: false,
        enabled: true,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_client::ProjectInfo;
    use concierge_core::FolderMode::{ReadAndWrite, ReadOnly};
    use concierge_core::ProjectId;

    use super::{
        FolderModes, PROJECT_KEEPS_READ_ONLY, READ_ONLY_DETAIL, attach_choices, marked, mode_in,
    };
    use crate::model::grants::HELD_BACK;

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn modes(own: concierge_core::FolderMode, project: concierge_core::FolderMode) -> FolderModes {
        FolderModes { own, project }
    }

    #[test]
    fn a_folder_no_one_marked_is_read_and_write() {
        let folder = "/home/ada/Taxes".as_ref();

        assert_eq!(mode_in(&[], folder), ReadAndWrite);
        assert_eq!(
            FolderModes::of(folder, &[], &paths(&["/home/ada/Photos"])).mode(),
            ReadAndWrite
        );
    }

    #[test]
    fn the_stricter_of_the_tasks_and_the_projects_setting_wins() {
        let folder = "/home/ada/Taxes".as_ref();
        let marks = paths(&["/home/ada/Taxes"]);

        assert_eq!(FolderModes::of(folder, &marks, &[]).mode(), ReadOnly);
        assert_eq!(FolderModes::of(folder, &[], &marks).mode(), ReadOnly);
        assert_eq!(FolderModes::of(folder, &marks, &marks).mode(), ReadOnly);
        assert_eq!(
            FolderModes::of(folder, &[], &marks),
            modes(ReadAndWrite, ReadOnly)
        );
    }

    #[test]
    fn a_tasks_own_folder_its_project_keeps_read_only_is_read_only_and_stays_so() {
        let folder = "/home/ada/Taxes".as_ref();
        let project = ProjectInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000101"
                .parse::<ProjectId>()
                .unwrap(),
            name: "Taxes".to_owned(),
            folders: paths(&["/home/ada/Taxes"]),
            read_only: paths(&["/home/ada/Taxes"]),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
        };

        let modes = FolderModes::in_task(folder, &[], Some(&project));
        let [writable, read_only] = modes.choices(false);

        assert_eq!(modes.mode(), ReadOnly);
        assert!(!writable.enabled && !writable.checked);
        assert!(read_only.checked);
        assert_eq!(FolderModes::in_task(folder, &[], None).mode(), ReadAndWrite);
    }

    #[test]
    fn marking_a_folder_adds_it_once_and_unmarking_takes_it_out() {
        let marks = paths(&["/a", "/b"]);

        assert_eq!(
            marked(&marks, "/c".as_ref(), ReadOnly),
            paths(&["/a", "/b", "/c"])
        );
        assert_eq!(
            marked(&marks, "/a".as_ref(), ReadOnly),
            paths(&["/b", "/a"])
        );
        assert_eq!(marked(&marks, "/a".as_ref(), ReadAndWrite), paths(&["/b"]));
        assert_eq!(marked(&marks, "/c".as_ref(), ReadAndWrite), marks);
    }

    #[test]
    fn the_menu_checks_the_folders_mode_and_offers_both() {
        let [writable, read_only] = modes(ReadAndWrite, ReadAndWrite).choices(false);

        assert!(writable.checked && writable.enabled);
        assert!(!read_only.checked && read_only.enabled);
        assert_eq!(read_only.label(), "Read only");
        assert_eq!(read_only.detail, READ_ONLY_DETAIL);

        let [writable, read_only] = modes(ReadOnly, ReadAndWrite).choices(false);

        assert!(!writable.checked && writable.enabled);
        assert!(read_only.checked);
    }

    #[test]
    fn a_task_cant_make_a_folder_its_project_keeps_read_only_writable() {
        let [writable, read_only] = modes(ReadAndWrite, ReadOnly).choices(false);

        assert!(!writable.enabled && !writable.checked);
        assert_eq!(writable.detail, PROJECT_KEEPS_READ_ONLY);
        assert!(read_only.checked && read_only.enabled);
    }

    #[test]
    fn while_held_back_a_read_only_folder_stays_read_only() {
        let [writable, _] = modes(ReadOnly, ReadAndWrite).choices(true);

        assert!(!writable.enabled);
        assert_eq!(writable.detail, HELD_BACK);

        let [writable, read_only] = modes(ReadAndWrite, ReadAndWrite).choices(true);

        assert!(writable.enabled && writable.checked);
        assert!(read_only.enabled);
    }

    #[test]
    fn attaching_offers_read_and_write_first_and_checks_neither() {
        let choices = attach_choices();

        assert_eq!(choices.map(|choice| choice.mode), [ReadAndWrite, ReadOnly]);
        assert!(
            choices
                .iter()
                .all(|choice| choice.enabled && !choice.checked)
        );
    }
}
