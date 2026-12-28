//! Where a Project's and a Task's Folders are on this Machine (ADR 0076):
//! what each Folder says about it, which ones the Composer warns about
//! before sending, and the words for both.

use ensemblr_ui::parts::file_name;
use std::path::{Path, PathBuf};

use concierge_client::{FolderPlace, FolderTarget};

use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// What a Folder with no path here says, under its name.
pub(crate) const NOT_HERE: Msg = msg("projects-folder-not-here");

/// What a Folder says about where it is on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mapping<'a> {
    /// It is at this path here.
    Here(&'a Path),
    /// It isn't mapped here. `attached_on` names the Machine it was attached
    /// on, when that isn't this one.
    Missing {
        /// The Machine it was attached on.
        attached_on: Option<&'a str>,
    },
}

/// What `place` says about its Folder.
pub(crate) fn mapping(place: &FolderPlace) -> Mapping<'_> {
    match &place.here {
        Some(here) => Mapping::Here(here),
        None => Mapping::Missing {
            attached_on: place.attached_on.as_deref(),
        },
    }
}

/// The line under an unmapped Folder's name: "Not on this Machine", and the
/// Machine it was attached on when that is another.
pub(crate) fn missing_note(attached_on: Option<&str>) -> String {
    attached_on.map_or_else(
        || NOT_HERE.get().to_owned(),
        |machine| {
            tr_with(
                "projects-folder-not-here-attached-on",
                &[("machine", machine.into())],
            )
        },
    )
}

/// The place of `folder`, as attached, among `places` as the daemon lists them,
/// Project before Task: the first that has a path on this Machine, else the
/// first listed, or `None`. A Folder attached to both a Task and its Project is
/// listed twice, and either copy may be the mapped one.
pub(crate) fn place_of<'a>(places: &'a [FolderPlace], folder: &Path) -> Option<&'a FolderPlace> {
    let mut listed = places.iter().filter(|place| place.folder == folder);
    let first = listed.next()?;
    Some(
        std::iter::once(first)
            .chain(listed)
            .find(|place| place.here.is_some())
            .unwrap_or(first),
    )
}

/// Whether the mapping of `place` can be forgotten: it is mapped here, and
/// the Folder was attached on another Machine, so the user's path for it is
/// their own choice rather than the Folder itself.
pub(crate) fn can_forget(place: &FolderPlace) -> bool {
    place.here.is_some() && place.attached_on.is_some()
}

/// The place a Task reaches `place`'s Folder by, `everywhere` being the places
/// of both its Project and it: `place` when it has a path here, else a copy of
/// the same Folder that has one, else `place`.
pub(crate) fn working_place<'a>(
    place: &'a FolderPlace,
    everywhere: &[&'a FolderPlace],
) -> &'a FolderPlace {
    if place.here.is_some() {
        return place;
    }
    everywhere
        .iter()
        .find(|other| other.folder == place.folder && other.here.is_some())
        .map_or(place, |other| other)
}

/// The paths of `folders` on this Machine, in order: where `places` map
/// each, and the Folder as attached when the daemon hasn't said, which is
/// where a daemon with no mappings has it. Those it says aren't here are left
/// out.
pub(crate) fn reachable(folders: &[PathBuf], places: &[FolderPlace]) -> Vec<PathBuf> {
    folders
        .iter()
        .filter_map(|folder| match place_of(places, folder) {
            Some(place) => place.here.clone(),
            None => Some(folder.clone()),
        })
        .collect()
}

/// A Folder of a Task, or of its Project, with no path on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unmapped {
    /// What the Folder belongs to, which the mapping is sent against.
    pub(crate) target: FolderTarget,
    /// The Folder as it was attached.
    pub(crate) folder: PathBuf,
    /// The Machine it was attached on, when that isn't this one.
    pub(crate) attached_on: Option<String>,
}

impl Unmapped {
    /// The Folder's name.
    pub(crate) fn name(&self) -> String {
        file_name(&self.folder)
    }
}

/// The Folders with no path here, among `sources`, each owner with its places,
/// Project first, in the order the daemon lists them. A Folder listed by both
/// is left out when either copy has a path, and named once, against the first
/// target, when neither has.
pub(crate) fn unmapped(sources: &[(FolderTarget, &[FolderPlace])]) -> Vec<Unmapped> {
    let mapped: Vec<&Path> = sources
        .iter()
        .flat_map(|(_, places)| places.iter())
        .filter(|place| place.here.is_some())
        .map(|place| place.folder.as_path())
        .collect();
    let mut named = Vec::new();
    let mut found = Vec::new();
    for (target, places) in sources {
        for place in places.iter().filter(|place| place.here.is_none()) {
            let folder = place.folder.as_path();
            if mapped.contains(&folder) || named.contains(&folder) {
                continue;
            }
            named.push(folder);
            found.push(Unmapped {
                target: *target,
                folder: place.folder.clone(),
                attached_on: place.attached_on.clone(),
            });
        }
    }
    found
}

/// What the Composer's warning says about `unmapped`: "Receipts isn't on
/// this Machine.", or the names in a list for several. Empty when there are
/// none.
pub(crate) fn warning(unmapped: &[Unmapped]) -> String {
    let names: Vec<String> = unmapped.iter().map(Unmapped::name).collect();
    match names.as_slice() {
        [] => String::new(),
        [only] => tr_with(
            "projects-folder-warning-one",
            &[("name", only.as_str().into())],
        ),
        [first @ .., last] => tr_with(
            "projects-folder-warning-many",
            &[
                ("names", first.join(", ").into()),
                ("last", last.as_str().into()),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{FolderPlace, FolderTarget};
    use concierge_core::{ProjectId, TaskId};

    use super::{
        Mapping, NOT_HERE, can_forget, mapping, missing_note, place_of, reachable, unmapped,
        warning, working_place,
    };

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

    fn place(folder: &str, here: Option<&str>, attached_on: Option<&str>) -> FolderPlace {
        FolderPlace {
            folder: folder.into(),
            here: here.map(Into::into),
            attached_on: attached_on.map(str::to_owned),
        }
    }

    fn task() -> FolderTarget {
        FolderTarget::Task {
            id: TASK.parse::<TaskId>().unwrap(),
        }
    }

    fn project() -> FolderTarget {
        FolderTarget::Project {
            id: PROJECT.parse::<ProjectId>().unwrap(),
        }
    }

    #[test]
    fn a_mapped_folder_says_where_it_is_here_and_an_unmapped_one_where_it_was_attached() {
        let mapped = place("/home/ada/Receipts", Some("/Users/ada/Receipts"), None);
        let missing = place("/home/ada/Scans", None, Some("desktop"));

        assert_eq!(
            mapping(&mapped),
            Mapping::Here("/Users/ada/Receipts".as_ref())
        );
        assert_eq!(
            mapping(&missing),
            Mapping::Missing {
                attached_on: Some("desktop")
            }
        );
        assert_eq!(
            missing_note(Some("desktop")),
            "Not on this Machine · Attached on desktop"
        );
        assert_eq!(missing_note(None), NOT_HERE);
    }

    #[test]
    fn only_a_folder_attached_elsewhere_and_mapped_here_can_be_forgotten() {
        assert!(can_forget(&place("/a", Some("/b"), Some("desktop"))));
        assert!(!can_forget(&place("/a", Some("/a"), None)));
        assert!(!can_forget(&place("/a", None, Some("desktop"))));
    }

    #[test]
    fn a_folder_is_found_among_the_places_by_the_path_it_was_attached_with() {
        let places = [place("/a", Some("/a"), None), place("/b", None, None)];

        assert_eq!(place_of(&places, "/b".as_ref()), places.get(1));
        assert_eq!(place_of(&places, "/c".as_ref()), None);
    }

    #[test]
    fn the_projects_unmapped_folders_come_before_the_tasks_own() {
        let project_places = [
            place("/home/ada/Taxes", None, Some("desktop")),
            place("/home/ada/Done", Some("/Users/ada/Done"), None),
        ];
        let task_places = [place("/home/ada/Scans", None, None)];

        let found = unmapped(&[
            (project(), project_places.as_slice()),
            (task(), task_places.as_slice()),
        ]);

        let names: Vec<_> = found.iter().map(super::Unmapped::name).collect();
        assert_eq!(names, ["Taxes", "Scans"]);
        assert_eq!(found[0].target, project());
        assert_eq!(found[0].attached_on.as_deref(), Some("desktop"));
        assert_eq!(found[1].target, task());
    }

    #[test]
    fn a_mapped_duplicate_suppresses_the_composer_warning() {
        let missing = [place("/home/ada/Receipts", None, Some("desktop"))];
        let here = [place(
            "/home/ada/Receipts",
            Some("/Users/ada/Receipts"),
            Some("desktop"),
        )];

        for (project_places, task_places) in [(&missing, &here), (&here, &missing)] {
            let sources = [
                (project(), project_places.as_slice()),
                (task(), task_places.as_slice()),
            ];
            let both = [project_places.as_slice(), task_places.as_slice()].concat();

            assert_eq!(unmapped(&sources), []);
            assert_eq!(
                reachable(&["/home/ada/Receipts".into()], &both),
                [std::path::PathBuf::from("/Users/ada/Receipts")]
            );
        }

        let found = unmapped(&[
            (project(), missing.as_slice()),
            (task(), missing.as_slice()),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].target, project());
    }

    #[test]
    fn nothing_is_unmapped_when_every_folder_has_a_path_here() {
        let places = [place("/a", Some("/a"), None)];

        assert_eq!(unmapped(&[(task(), places.as_slice())]), []);
        assert_eq!(unmapped(&[]), []);
    }

    #[test]
    fn folders_open_where_they_are_here_and_unmapped_ones_have_nowhere_to_open() {
        let places = [
            place("/home/ada/Receipts", Some("/Users/ada/Receipts"), None),
            place("/home/ada/Scans", None, None),
        ];
        let folders = [
            "/home/ada/Receipts".into(),
            "/home/ada/Scans".into(),
            "/home/ada/Unlisted".into(),
        ];

        assert_eq!(
            reachable(&folders, &places),
            [
                std::path::PathBuf::from("/Users/ada/Receipts"),
                "/home/ada/Unlisted".into(),
            ]
        );
    }

    #[test]
    fn the_warning_names_one_folder_or_lists_several() {
        let one = unmapped(&[(task(), [place("/home/ada/Receipts", None, None)].as_slice())]);
        let three = unmapped(&[(
            task(),
            [
                place("/x/A", None, None),
                place("/x/B", None, None),
                place("/x/C", None, None),
            ]
            .as_slice(),
        )]);

        assert_eq!(warning(&one), "Receipts isn't on this Machine.");
        assert_eq!(warning(&three[..2]), "A and B aren't on this Machine.");
        assert_eq!(warning(&three), "A, B and C aren't on this Machine.");
        assert_eq!(warning(&[]), "");
    }

    #[test]
    fn a_copy_with_no_path_is_reached_by_the_other_owners_copy() {
        let place = |folder: &str, here: Option<&str>| FolderPlace {
            folder: folder.into(),
            here: here.map(Into::into),
            attached_on: None,
        };
        let (bare, mapped, other) = (
            place("/a", None),
            place("/a", Some("/b")),
            place("/c", Some("/c")),
        );

        assert_eq!(working_place(&bare, &[&bare, &other, &mapped]), &mapped);
        assert_eq!(working_place(&bare, &[&bare, &other]), &bare);
        assert_eq!(working_place(&mapped, &[&other]), &mapped);
    }
}
