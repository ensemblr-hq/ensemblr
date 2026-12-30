//! What Settings › Memory shows of the daemon's list (ADR 0318): the places a
//! memory can go, folder names and row lines.

use std::path::PathBuf;

use ensemblr_client::{MemoryGroup, MemoryInfo, MemoryList};
use ensemblr_core::ProjectId;
use ensemblr_core::memory::{MemoryPlace, SavedBy};

use crate::strings::memory as words;
use crate::strings::settings_rows::ago;
use crate::strings::setup::harness_name;

/// The characters of a summary a new memory's name keeps.
const NAME_CHARS: usize = 64;

/// A place a memory can be saved in or moved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    /// The place.
    pub(crate) place: MemoryPlace,
    /// Its name.
    pub(crate) label: String,
}

/// The place of the Project `id`, whose clone has `origin`.
pub(crate) fn place_of(id: ProjectId, origin: Option<&str>) -> MemoryPlace {
    origin.map_or(MemoryPlace::Project { project: id }, |origin| {
        MemoryPlace::Repository {
            origin: origin.to_owned(),
        }
    })
}

/// Where a memory can go: all repositories, then the repository of each of
/// `projects` (id, name, `origin`, folder), one entry per place. Two of one
/// name also say their `origin`, or for a clone without one their folder.
pub(crate) fn destinations(
    projects: &[(ProjectId, String, Option<String>, PathBuf)],
) -> Vec<Destination> {
    let held = projects.iter().fold(
        Vec::new(),
        |mut held: Vec<(MemoryPlace, &str, String)>, (id, name, origin, folder)| {
            let place = place_of(*id, origin.as_deref());
            if held.iter().all(|(other, ..)| *other != place) {
                let whence = origin
                    .clone()
                    .unwrap_or_else(|| folder.display().to_string());
                held.push((place, name, whence));
            }
            held
        },
    );
    let all = Destination {
        place: MemoryPlace::All,
        label: words::ALL.get().to_owned(),
    };
    let named = held.iter().map(|(place, name, whence)| {
        let twice = held.iter().filter(|(_, other, _)| other == name).count() > 1;
        Destination {
            place: place.clone(),
            label: if twice {
                format!("{name} · {whence}")
            } else {
                (*name).to_owned()
            },
        }
    });
    std::iter::once(all).chain(named).collect()
}

/// What a picker calls `place` when it isn't one of the destinations.
pub(crate) fn label(place: &MemoryPlace) -> String {
    match place {
        MemoryPlace::All => words::ALL.get().to_owned(),
        MemoryPlace::Repository { origin } => origin.clone(),
        MemoryPlace::Project { .. } => words::THIS_REPOSITORY.get().to_owned(),
        MemoryPlace::Unfiled { folder } => in_home(folder).to_owned(),
    }
}

/// The groups of `list` that are Unsorted: the folders no repository matched.
pub(crate) fn unsorted(list: &MemoryList) -> impl Iterator<Item = &MemoryGroup> {
    list.groups
        .iter()
        .filter(|group| matches!(group.place, MemoryPlace::Unfiled { .. }))
}

/// `folder` without the `-Users-<name>-` or `-home-<name>-` in front, as
/// Claude Code writes a path under the home folder; whole when it has none.
fn in_home(folder: &str) -> &str {
    ["-Users-", "-home-"]
        .iter()
        .find_map(|homes| folder.strip_prefix(homes))
        .and_then(|rest| rest.split_once('-'))
        .map(|(_, path)| path)
        .filter(|path| !path.is_empty())
        .unwrap_or(folder)
}

/// The name a new memory gets from its `summary`: its first
/// [`NAME_CHARS`] characters, without control characters.
pub(crate) fn name_from(summary: &str) -> String {
    let name: String = summary
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_CHARS)
        .collect();
    name.trim().to_owned()
}

/// When `row` was saved, seen at `now` (ms), or that it was imported.
pub(crate) fn saved(row: &MemoryInfo, now: u64) -> String {
    match &row.by {
        SavedBy::Agent { at, .. } | SavedBy::User { at, .. } => {
            ago(now, u64::try_from(*at).unwrap_or(0))
        }
        SavedBy::Imported => words::imported().to_owned(),
    }
}

/// All a tooltip says of `row` at `now` (ms): who saved it and when.
pub(crate) fn saved_by(row: &MemoryInfo, now: u64) -> String {
    let when = saved(row, now);
    match &row.by {
        SavedBy::Agent { harness, .. } => words::by(harness_name(*harness), &when),
        SavedBy::User { .. } => words::by(words::you(), &when),
        SavedBy::Imported => when,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{MemoryGroup, MemoryInfo, MemoryList};
    use ensemblr_core::memory::{MemoryKind, MemoryPlace, SavedBy};
    use ensemblr_core::{HarnessId, ProjectId};

    use super::{destinations, label, name_from, saved, saved_by, unsorted};

    /// The id that ends in `n`.
    fn id<T: std::str::FromStr<Err: std::fmt::Debug>>(n: &str) -> T {
        format!("0190a000-0000-7000-8000-00000000000{n}")
            .parse()
            .expect("an id")
    }

    /// A repository's place.
    fn repository(origin: &str) -> MemoryPlace {
        MemoryPlace::Repository {
            origin: origin.to_owned(),
        }
    }

    /// A group of `place` with no rows.
    fn group(place: MemoryPlace) -> MemoryGroup {
        MemoryGroup {
            place,
            rows: Vec::new(),
        }
    }

    /// A row saved `by`.
    fn row(by: SavedBy) -> MemoryInfo {
        MemoryInfo {
            id: id("1"),
            name: "test-scope".to_owned(),
            kind: MemoryKind::Feedback,
            description: "Run only the changed crate's tests".to_owned(),
            by,
        }
    }

    #[test]
    fn a_row_says_when_it_was_saved_and_by_whom() {
        let agent = row(SavedBy::Agent {
            harness: HarnessId::ClaudeCode,
            at: 0,
        });

        assert_eq!(saved_by(&agent, 2 * 86_400_000), "Claude Code, 2 days ago");
        assert_eq!(saved(&agent, 2 * 86_400_000), "2 days ago");
        assert_eq!(saved_by(&row(SavedBy::Imported), 0), "Imported");
    }

    #[test]
    fn an_unfiled_folder_is_named_without_the_home_folder() {
        let named = |folder: &str| {
            label(&MemoryPlace::Unfiled {
                folder: folder.to_owned(),
            })
        };

        assert_eq!(named("-Users-robin-code-old-shop"), "code-old-shop");
        assert_eq!(named("-home-robin-shop"), "shop");
        assert_eq!(named("-Users-robin"), "-Users-robin");
        assert_eq!(named("-srv-shop"), "-srv-shop");
    }

    #[test]
    fn unsorted_is_the_unfiled_folders_alone() {
        let folder = MemoryPlace::Unfiled {
            folder: "-Users-robin-code-old-shop".to_owned(),
        };
        let list = MemoryList {
            on: true,
            groups: vec![
                group(MemoryPlace::All),
                group(repository("example.com/acme/only-on-another-machine")),
                group(folder.clone()),
            ],
        };

        let places: Vec<_> = unsorted(&list).map(|g| g.place.clone()).collect();

        assert_eq!(places, [folder]);
    }

    #[test]
    fn destinations_are_all_repositories_and_one_per_repository() {
        let local: ProjectId = id("2");
        let shop = repository("example.com/acme/shop");
        let origin = Some("example.com/acme/shop".to_owned());
        let projects = [
            (id("3"), "shop".to_owned(), origin.clone(), "/a".into()),
            (id("4"), "shop again".to_owned(), origin, "/b".into()),
            (local, "scratch".to_owned(), None, "/c".into()),
        ];

        let places: Vec<_> = destinations(&projects)
            .into_iter()
            .map(|destination| destination.place)
            .collect();

        assert_eq!(
            places,
            [
                MemoryPlace::All,
                shop,
                MemoryPlace::Project { project: local },
            ]
        );
    }

    #[test]
    fn two_destinations_of_one_name_say_where_they_are() {
        let fork = Some("example.com/me/shop".to_owned());
        let projects = [
            (id("2"), "shop".to_owned(), fork, "/a".into()),
            (id("3"), "shop".to_owned(), None, "/code/shop".into()),
            (id("4"), "till".to_owned(), None, "/code/till".into()),
        ];

        let labels: Vec<_> = destinations(&projects)
            .into_iter()
            .skip(1)
            .map(|destination| destination.label)
            .collect();

        assert_eq!(
            labels,
            ["shop · example.com/me/shop", "shop · /code/shop", "till"]
        );
    }

    #[test]
    fn a_new_memory_is_named_by_the_start_of_its_summary() {
        assert_eq!(
            name_from("  Where releases\tare cut "),
            "Where releasesare cut"
        );
        assert_eq!(name_from(&"é".repeat(80)), "é".repeat(64));
    }
}
