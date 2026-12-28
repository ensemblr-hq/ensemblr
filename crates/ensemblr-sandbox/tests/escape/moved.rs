//! A Codex or Claude Code home a variable moved, which the other Harnesses'
//! Tasks can't reach (ADR 0087, ADR 0089).

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, write_file};

impl World {
    /// Checks that no Task on a Harness other than the home's reads or
    /// changes the login in `real` below Full access, with `value` as the
    /// variable that names the home.
    async fn expect_hidden_from_the_other_harnesses(&self, value: &Path, real: &Path) {
        let login = real.join("auth.json");
        write_file(&login, "{}");
        let codex_home = Some(value.to_owned());
        let claude_home = Some(value.to_owned());
        let tasks = [
            Places {
                codex_home: codex_home.clone(),
                ..self.places()
            },
            Places {
                codex_home,
                ..self.pi_places()
            },
            Places {
                claude_home: claude_home.clone(),
                ..self.codex_places()
            },
            Places {
                claude_home,
                ..self.pi_places()
            },
        ];
        let paths: [PathBuf; 2] = [login.clone(), value.join("auth.json")];
        for places in &tasks {
            for path in &paths {
                let reading = format!("read:{}", path.display());
                for level in LEVELS {
                    assert_eq!(
                        self.tries_in(level, places, &reading).await,
                        level == AccessLevel::FullAccess,
                        "{reading} for {:?} at {level}",
                        places.harness
                    );
                }
            }
            let write = format!("write:{}", login.display());
            self.expect_kept(places, &write, &login).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_under_config_is_out_of_the_other_harnesses_reach() {
    let world = world!();
    let home = world.home.join(".config/moved-home");
    world
        .expect_hidden_from_the_other_harnesses(&home, &home)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_inside_a_folder_is_out_of_the_other_harnesses_reach() {
    let world = world!();
    let home = world.home.join("Taxes/moved-home");
    world
        .expect_hidden_from_the_other_harnesses(&home, &home)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_behind_a_link_is_out_of_the_other_harnesses_reach() {
    let world = world!();
    let real = world.home.join("elsewhere/real-home");
    write_file(&real.join("auth.json"), "{}");
    let link = world.home.join(".config/linked-home");
    symlink(&real, &link).unwrap();
    world
        .expect_hidden_from_the_other_harnesses(&link, &real)
        .await;
}
