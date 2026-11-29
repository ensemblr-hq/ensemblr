use ensemblr_bridge::updates::{UpdateIntent, UpdateReceipt};

use super::*;

const ID: &str = "0123456789abcdef0123456789abcdef";

/// Creates an agreed receipt in an isolated directory and binds it to a plan.
fn receipt() -> (tempfile::TempDir, PairGate) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("receipt.json");
    let plan = UpdatePlan {
        id: ID.into(),
        intent: UpdateIntent {
            version: "0.3.1".into(),
            force: false,
            defer: false,
        },
    };
    crate::marker::write_atomic(
        &path,
        &serde_json::to_vec(&UpdateReceipt::pending(ID.into())).unwrap(),
    )
    .unwrap();
    let gate = PairGate::new(path, &plan);
    assert!(gate.commit().unwrap());
    (folder, gate)
}

#[test]
fn a_candidate_that_started_rolls_back_when_its_peer_failed() {
    let (_folder, gate) = receipt();
    assert!(!gate.started(App::Concierge).unwrap());
    assert!(!gate.close_confirmation().unwrap());
    assert!(!gate.started(App::Ensemblr).unwrap());
    assert!(!gate.confirmed());
}

#[test]
fn both_candidates_keep_their_swap_after_both_have_started() {
    let (_folder, gate) = receipt();
    assert!(!gate.started(App::Ensemblr).unwrap());
    assert!(gate.started(App::Concierge).unwrap());
    assert!(gate.close_confirmation().unwrap());
    assert!(gate.confirmed());
}
