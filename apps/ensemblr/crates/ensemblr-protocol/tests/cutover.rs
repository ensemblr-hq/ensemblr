use std::path::Path;

use ensemblr_core::cutover::{ConfigDigest, CutoverFacts, CutoverPath, CutoverPlaces, CutoverPlan};
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, PackageManager, Product, UpdatePolicy};
use ensemblr_protocol::{
    CutoverFailure, CutoverRequest, CutoverResponse, DaemonStatus, Failure, PROTOCOL_VERSION,
    Request, Response,
};

#[expect(
    clippy::unwrap_used,
    reason = "fixed test fixtures must be valid cutover facts"
)]
fn plan() -> CutoverPlan {
    let path = |value: &str| CutoverPath::from_path(Path::new(value)).unwrap();
    CutoverPlan::from_facts(CutoverFacts {
        places: CutoverPlaces {
            source_root: path("/home/u/Ensemblr"),
            source_config: path("/home/u/.config/ensemblr"),
            destination_root: path("/srv/ensemblr"),
            destination_config: path("/etc/ensemblr"),
            destination_data: path("/var/lib/ensemblr"),
        },
        config_digest: ConfigDigest::of(b"config"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "test serialization failures should stop at the failing fixture"
)]
fn round_trip<T>(value: &T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + std::fmt::Debug + PartialEq,
{
    let encoded = serde_json::to_vec(value).unwrap();
    assert_eq!(&serde_json::from_slice::<T>(&encoded).unwrap(), value);
}

#[test]
fn protocol_v8_round_trips_cutover_and_product_status() {
    // The cutover came in version 8; later versions keep it.
    const { assert!(PROTOCOL_VERSION >= 8) };
    let plan = plan();
    round_trip(&Request::Cutover(CutoverRequest::Apply {
        fingerprint: plan.fingerprint,
    }));
    round_trip(&Response::Cutover(CutoverResponse::Applied {
        plan: plan.clone(),
        adopted_projects: 1,
        adopted_workspaces: 2,
        adopted_sessions: 3,
    }));
    round_trip(&Failure::Cutover(CutoverFailure::StalePlan {
        expected: plan.fingerprint,
        actual: CutoverPlan::from_facts(plan.facts.clone())
            .unwrap()
            .fingerprint,
    }));
    round_trip(&DaemonStatus {
        product: Product {
            channel: Channel::Release,
            update_policy: UpdatePolicy::ManagedExternally(PackageManager::Nix),
        },
        version: "0.1.0".to_owned(),
        pid: 42,
        places: Places::under(Path::new("/tmp/ensemblr")),
        environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d90".parse().unwrap(),
        machine: "bach".to_owned(),
        home: "/home/bach".into(),
        addresses: Vec::new(),
    });
}
