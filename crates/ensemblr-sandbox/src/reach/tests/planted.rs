//! What a link planted where a tool directory or a `PATH` entry is missing may
//! open: a Home access Task can make either.

use std::fs;
use std::os::unix::fs::symlink;

use ensemblr_base::AccessLevel;

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::Places;

#[test]
fn a_tool_or_path_entry_linked_into_what_is_hidden_opens_nothing_there() {
    let home = Fixture::new(&[
        ".ssh/id_test",
        ".ssh/keys/id_other",
        "daemon/other-task/notes",
        "work/tool",
        "letter",
    ]);
    fs::create_dir_all(home.home.join(".local")).unwrap();
    symlink(&home.home, home.home.join(".local/lib")).unwrap();
    symlink(home.home.join(".ssh/id_test"), home.home.join(".nvm")).unwrap();
    symlink(home.home.join(".ssh/keys"), home.home.join("keys-bin")).unwrap();
    symlink(home.home.join("daemon/other-task"), home.home.join("tools")).unwrap();
    symlink(home.home.join("work"), home.home.join("work-bin")).unwrap();

    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        let places = Places {
            programs: vec![
                home.home.join("keys-bin"),
                home.home.join("tools"),
                home.home.join("work-bin"),
            ],
            private: vec![home.home.join("daemon")],
            ..home.places(None, Vec::new())
        };
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        for hidden in [".ssh/id_test", ".ssh/keys/id_other", "daemon/other-task"] {
            assert_eq!(home.shown(&reach, hidden), Show::Omit, "{level}: {hidden}");
        }
        assert_eq!(home.shown(&reach, "work/tool"), Show::Read, "{level}");
        let letter = if level == AccessLevel::HomeAccess {
            Show::Write
        } else {
            Show::Omit
        };
        assert_eq!(home.shown(&reach, "letter"), letter, "{level}");
    }
}
