//! What "@" finds and in which order, on a real file system.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use concierge_protocol::Place;

use super::{Budget, Root, Search, find, mention, score};

const ROOMY: Budget = Budget {
    entries: 10_000,
    time: Duration::from_secs(10),
};

struct Places {
    _root: tempfile::TempDir,
    scratch: PathBuf,
    folder: PathBuf,
}

fn places() -> Places {
    let root = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(root.path()).unwrap();
    let scratch = base.join("scratch");
    let folder = base.join("Taxes");
    fs::create_dir_all(&scratch).unwrap();
    fs::create_dir_all(&folder).unwrap();
    Places {
        _root: root,
        scratch,
        folder,
    }
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

fn everything(_: &Path) -> bool {
    true
}

fn search<'a>(places: &Places, shows: &'a dyn Fn(&Path) -> bool) -> Search<'a> {
    Search {
        roots: vec![
            Root {
                place: Place::Scratch,
                path: places.scratch.clone(),
            },
            Root {
                place: Place::Folder,
                path: places.folder.clone(),
            },
        ],
        outputs: Vec::new(),
        working_directory: places.scratch.clone(),
        shows,
        budget: ROOMY,
    }
}

fn shown(search: &Search<'_>, query: &str) -> Vec<String> {
    find(search, query, 50)
        .into_iter()
        .map(|found| found.shown)
        .collect()
}

#[test]
fn a_match_in_the_file_name_comes_before_one_across_the_path() {
    let places = places();
    touch(&places.folder.join("receipts/march.pdf"));
    touch(&places.folder.join("2026/receipt.pdf"));

    let found = shown(&search(&places, &everything), "rec");

    assert_eq!(found, ["2026/receipt.pdf", "receipts/march.pdf"]);
}

#[test]
fn the_query_matches_its_characters_in_order_ignoring_case() {
    assert!(score(&['r', 'p', 't'], "Receipt.pdf").is_some());
    assert!(score(&['t', 'p', 'r'], "Receipt.pdf").is_none());
    assert!(score(&['r', 'e'], "invoice.pdf").is_none());
}

#[test]
fn a_name_that_starts_with_the_query_beats_one_that_only_holds_it() {
    let places = places();
    touch(&places.folder.join("prereport.md"));
    touch(&places.folder.join("report.md"));

    let found = shown(&search(&places, &everything), "report");

    assert_eq!(found, ["report.md", "prereport.md"]);
}

#[test]
fn hidden_ignored_and_bulky_entries_are_left_out() {
    let places = places();
    touch(&places.folder.join(".git/config"));
    touch(&places.folder.join(".env"));
    touch(&places.folder.join("node_modules/a/index.js"));
    touch(&places.folder.join("build/out.js"));
    fs::write(places.folder.join(".gitignore"), "build/\n").unwrap();
    touch(&places.folder.join("src/index.js"));

    let found = shown(&search(&places, &everything), "");

    assert_eq!(found, ["src/index.js"]);
}

#[test]
fn what_the_level_doesnt_show_is_left_out() {
    let places = places();
    let secret = places.folder.join("keys");
    touch(&secret.join("id_ed25519"));
    touch(&places.folder.join("notes.md"));
    let hides_keys = |path: &Path| !path.starts_with(&secret);

    let found = shown(&search(&places, &hides_keys), "");

    assert_eq!(found, ["notes.md"]);
}

#[test]
fn an_empty_query_lists_outputs_newest_first_then_shallow_files() {
    let places = places();
    let older = places.scratch.join("draft.md");
    let newer = places.scratch.join("final.md");
    touch(&older);
    touch(&newer);
    touch(&places.folder.join("deep/er/still/file.txt"));
    touch(&places.folder.join("top.txt"));
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&older)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let mut search = search(&places, &everything);
    search.outputs = vec![older.clone(), newer.clone()];

    let found = find(&search, "", 50);

    let places_found: Vec<Place> = found.iter().map(|found| found.place).collect();
    let shown: Vec<&str> = found.iter().map(|found| found.shown.as_str()).collect();
    assert_eq!(shown, ["final.md", "draft.md", "top.txt"]);
    assert_eq!(places_found, [Place::Output, Place::Output, Place::Folder]);
}

#[test]
fn the_walk_stops_at_its_budget() {
    let places = places();
    for n in 0..50 {
        touch(&places.folder.join(format!("file-{n:02}.txt")));
    }
    let mut search = search(&places, &everything);
    search.budget = Budget {
        entries: 10,
        time: Duration::from_secs(10),
    };

    let found = find(&search, "", 100);

    assert!(found.len() <= 10, "{}", found.len());
}

#[test]
fn a_place_inside_another_is_walked_once() {
    let places = places();
    touch(&places.folder.join("a.txt"));
    let mut search = search(&places, &everything);
    let parent = places.folder.parent().unwrap().to_owned();
    search.roots.push(Root {
        place: Place::Home,
        path: parent,
    });

    let found = find(&search, "a.txt", 50);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].place, Place::Folder);
}

#[test]
fn a_mention_is_relative_inside_the_working_directory_and_quoted_with_spaces() {
    let working = Path::new("/home/me/project");

    assert_eq!(
        mention(Path::new("/home/me/project/src/main.rs"), working),
        "src/main.rs"
    );
    assert_eq!(
        mention(Path::new("/home/me/Taxes/receipt.pdf"), working),
        "/home/me/Taxes/receipt.pdf"
    );
    assert_eq!(
        mention(Path::new("/home/me/project/My Notes.md"), working),
        "\"My Notes.md\""
    );
}

#[test]
fn a_gitignore_that_is_a_fifo_does_not_hold_up_the_search() {
    let places = places();
    touch(&places.folder.join("notes.md"));
    let made = std::process::Command::new("mkfifo")
        .arg(places.folder.join(".gitignore"))
        .status()
        .unwrap();
    assert!(made.success());
    let (sender, receiver) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        let found = shown(&search(&places, &everything), "notes");
        sender.send(found).unwrap();
    });

    let found = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the search waited for a writer on the FIFO");
    assert_eq!(found, ["notes.md"]);
}

#[test]
fn only_the_first_64_kib_of_a_gitignore_are_read() {
    let places = places();
    touch(&places.folder.join("build/out.js"));
    touch(&places.folder.join("late.txt"));
    let mut rules = String::from("build/\n");
    while rules.len() < 64 * 1024 {
        rules.push_str("# padding that pushes the next rule past the cap\n");
    }
    rules.push_str("late.txt\n");
    fs::write(places.folder.join(".gitignore"), rules).unwrap();

    let found = shown(&search(&places, &everything), "");

    assert_eq!(found, ["late.txt"]);
}

#[test]
fn a_gitignore_that_is_a_link_is_not_followed() {
    let places = places();
    touch(&places.folder.join("notes.md"));
    let rules = places.scratch.join("rules");
    fs::write(&rules, "notes.md\n").unwrap();
    std::os::unix::fs::symlink(&rules, places.folder.join(".gitignore")).unwrap();

    let found = shown(&search(&places, &everything), "notes");

    assert_eq!(found, ["notes.md"]);
}

#[test]
fn a_link_to_a_directory_is_never_walked() {
    let places = places();
    let outside = places.scratch.parent().unwrap().join("outside");
    touch(&outside.join("secret.txt"));
    std::os::unix::fs::symlink(&outside, places.folder.join("linked")).unwrap();

    let found = shown(&search(&places, &everything), "secret");

    assert_eq!(found, Vec::<String>::new());
}

/// Opens `path`, in the Folder of `places`, as the walk would once its
/// parent listed `listed` there.
fn open_listed(places: &Places, path: PathBuf, listed: &fs::File) -> Option<fs::File> {
    let root = Root {
        place: Place::Folder,
        path: places.folder.clone(),
    };
    let handle = fs::File::open(&places.folder).unwrap();
    let pending = super::Pending {
        path,
        depth: 1,
        chain: None,
        identity: super::Identity::of(listed),
    };
    let origin = super::Origin {
        index: 0,
        root: &root,
        handle: &handle,
    };
    super::open_pending(origin, &pending)
}

#[test]
fn a_directory_swapped_after_its_parent_listed_it_is_not_read() {
    let places = places();
    touch(&places.folder.join("inside/notes.md"));
    let listed = fs::File::open(&places.scratch).unwrap();

    assert!(open_listed(&places, places.folder.join("inside"), &listed).is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn a_directory_reached_through_a_link_put_on_its_way_is_not_read() {
    let places = places();
    touch(&places.folder.join("a/b/notes.md"));
    let listed = fs::File::open(places.folder.join("a/b")).unwrap();
    // The sandbox moves `a` away and leaves a link to it in its place: `b`
    // is still the directory listed, but now reached through a link.
    let moved = places.scratch.join("a");
    fs::rename(places.folder.join("a"), &moved).unwrap();
    std::os::unix::fs::symlink(&moved, places.folder.join("a")).unwrap();

    assert!(open_listed(&places, places.folder.join("a/b"), &listed).is_none());
}
