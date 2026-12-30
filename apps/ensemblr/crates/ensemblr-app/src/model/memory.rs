//! What Settings › Memory shows of the daemon's list (ADR 0318): group
//! titles, row lines and the places a memory can go.

use ensemblr_client::{MemoryGroup, MemoryInfo, MemoryList};
use ensemblr_core::ProjectId;
use ensemblr_core::memory::{MemoryPlace, SavedBy};

use crate::strings::memory as words;
use crate::strings::settings_rows::ago;
use crate::strings::setup::harness_name;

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
/// `projects` (id, name, `origin`), one entry per place.
pub(crate) fn destinations(projects: &[(ProjectId, String, Option<String>)]) -> Vec<Destination> {
    let all = Destination {
        place: MemoryPlace::All,
        label: words::ALL.get().to_owned(),
    };
    let held = projects.iter().map(|(id, name, origin)| Destination {
        place: place_of(*id, origin.as_deref()),
        label: name.clone(),
    });
    std::iter::once(all)
        .chain(held)
        .fold(Vec::new(), |mut places: Vec<Destination>, next| {
            if places.iter().all(|place| place.place != next.place) {
                places.push(next);
            }
            places
        })
}

/// The groups of `list` no repository page shows: Unfiled folders, and
/// repositories with no Project here.
pub(crate) fn unsorted(list: &MemoryList) -> Vec<&MemoryGroup> {
    list.groups
        .iter()
        .filter(|group| group.place != MemoryPlace::All && group.projects.is_empty())
        .collect()
}

/// The name of an Unsorted `group`: its folder, without the home folder it
/// starts with, or its repository.
pub(crate) fn title(group: &MemoryGroup) -> String {
    match &group.place {
        MemoryPlace::All => words::ALL.get().to_owned(),
        MemoryPlace::Repository { origin } => origin.clone(),
        MemoryPlace::Project { .. } => words::REMOVED_PROJECT.get().to_owned(),
        MemoryPlace::Unfiled { folder } => in_home(folder).to_owned(),
    }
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

/// When `row` was saved, seen at `now` (ms), or that it was imported.
pub(crate) fn saved(row: &MemoryInfo, now: u64) -> String {
    match &row.by {
        SavedBy::Agent { at, .. } | SavedBy::User { at, .. } => {
            ago(now, u64::try_from(*at).unwrap_or(0))
        }
        SavedBy::Imported => words::imported().to_owned(),
    }
}

/// All a tooltip says of `row` at `now` (ms): its type, who saved it and when.
pub(crate) fn line(row: &MemoryInfo, now: u64) -> String {
    let when = saved(row, now);
    let by = match &row.by {
        SavedBy::Agent { harness, .. } => words::by(harness_name(*harness), &when),
        SavedBy::User { .. } => words::by(words::you(), &when),
        SavedBy::Imported => when,
    };
    words::row_line(words::kind(row.kind), &by)
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{MemoryGroup, MemoryInfo, MemoryList};
    use ensemblr_core::memory::{MemoryKind, MemoryPlace, SavedBy};
    use ensemblr_core::{HarnessId, ProjectId};

    use super::{destinations, line, saved, title, unsorted};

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

    /// A group of `place` with no rows, held by `projects`.
    fn group(place: MemoryPlace, projects: Vec<ProjectId>) -> MemoryGroup {
        MemoryGroup {
            place,
            projects,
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
    fn a_row_names_its_type_who_saved_it_where_and_when() {
        let agent = row(SavedBy::Agent {
            harness: HarnessId::ClaudeCode,
            at: 0,
        });

        assert_eq!(
            line(&agent, 2 * 86_400_000),
            "Feedback · Claude Code, 2 days ago"
        );
        assert_eq!(saved(&agent, 2 * 86_400_000), "2 days ago");
        assert_eq!(line(&row(SavedBy::Imported), 0), "Feedback · Imported");
    }

    #[test]
    fn an_unfiled_folder_is_named_without_the_home_folder() {
        let named = |folder: &str| {
            let folder = folder.to_owned();
            title(&group(MemoryPlace::Unfiled { folder }, Vec::new()))
        };

        assert_eq!(named("-Users-robin-code-old-shop"), "code-old-shop");
        assert_eq!(named("-home-robin-shop"), "shop");
        assert_eq!(named("-Users-robin"), "-Users-robin");
        assert_eq!(named("-srv-shop"), "-srv-shop");
    }

    #[test]
    fn unsorted_is_what_no_repository_page_shows() {
        let shop = repository("example.com/acme/shop");
        let gone = repository("example.com/acme/gone");
        let folder = MemoryPlace::Unfiled {
            folder: "-Users-robin-code-old-shop".to_owned(),
        };
        let list = MemoryList {
            groups: vec![
                group(MemoryPlace::All, Vec::new()),
                group(shop, vec![id("3")]),
                group(gone.clone(), Vec::new()),
                group(folder.clone(), Vec::new()),
            ],
        };

        let places: Vec<_> = unsorted(&list).iter().map(|g| g.place.clone()).collect();

        assert_eq!(places, [gone, folder]);
    }

    #[test]
    fn destinations_are_all_repositories_and_one_per_repository() {
        let local: ProjectId = id("2");
        let shop = repository("example.com/acme/shop");
        let origin = Some("example.com/acme/shop".to_owned());
        let projects = [
            (id("3"), "shop".to_owned(), origin.clone()),
            (id("4"), "shop again".to_owned(), origin),
            (local, "scratch".to_owned(), None),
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
}
