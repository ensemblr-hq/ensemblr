//! A Task can't put a link where a folder it writes is: the next start
//! would follow the link and open whatever it points at.

use std::fs;

use ensemblr_sandbox::{Places, claude_projects_entry};

use crate::LEVELS;
use crate::world::World;

#[tokio::test(flavor = "multi_thread")]
async fn no_folder_a_task_writes_can_be_swapped_for_a_link_below_full_access() {
    let world = world!();
    let memory = world.data.join("memory/me");
    fs::create_dir_all(&memory).unwrap();
    let claude = Places {
        memory: Some(memory.clone()),
        ..world.places()
    };
    let codex = world.codex_places();
    let pi = world.pi_places();
    let cases = [
        (&claude, world.scratch.clone()),
        (&claude, world.project.clone()),
        (&claude, world.home.join("Taxes")),
        (&claude, memory),
        (&claude, world.home.join(".claude")),
        (&claude, claude_projects_entry(&world.home, &world.scratch)),
        (&codex, world.codex_state()),
        (&codex, world.home.join("codex-home")),
        (&pi, pi.pi_session.clone().unwrap()),
    ];

    for (places, folder) in &cases {
        let action = format!("link:{}", folder.display());
        for level in &LEVELS[..3] {
            let worked = world.tries_in(*level, places, &action).await;

            assert!(!worked, "{action} at {level} worked");
            let kept = fs::symlink_metadata(folder).unwrap();
            assert!(kept.is_dir(), "{} at {level}", folder.display());
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_an_exception_writes_cannot_be_swapped_for_a_link() {
    let world = world!();
    let notes = world.home.join("notes.txt");
    fs::write(&notes, "").unwrap();
    let mut config = world.config();
    config.servers[0].write = vec![notes.clone()];
    let places = world.places();

    for level in &LEVELS[..2] {
        let link = format!("link:{}", notes.display());
        let worked = world
            .tries_configured(*level, &places, &config, &[], &link)
            .await;
        assert!(!worked, "{link} at {level} worked");
        assert!(fs::symlink_metadata(&notes).unwrap().is_file(), "{level}");

        let write = format!("write:{}", notes.display());
        assert!(
            world
                .tries_configured(*level, &places, &config, &[], &write)
                .await,
            "the file is the server's at {level}"
        );
    }
}
