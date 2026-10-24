//! The fake Harness's scripts in `apps/ensemblr/bench/scripts` read
//! (phase 5, part A extends this: each plays to its end).

use std::path::Path;

#[test]
fn every_script_reads() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts");
    let scripts = ensemblr_fake_harness::load_dir(&dir).unwrap();

    for name in ["e2e", "crash", "permission", "rate-limit"] {
        assert!(scripts.contains_key(name), "{name}");
    }
}
