use std::path::Path;

use ensemblr_core::cutover::{ConfigDigest, CutoverFacts, CutoverPath, CutoverPlaces, CutoverPlan};
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, PackageManager, Product, UpdatePolicy};
use ensemblr_protocol::{
    CutoverClaim, CutoverFailure, CutoverOffer, CutoverRequest, CutoverResponse, DaemonStatus,
    Failure, Request, Response,
};

/// A verified plan of a source with no Projects, at fixed paths. Returns it.
#[expect(
    clippy::unwrap_used,
    reason = "fixed test fixtures must be valid cutover facts"
)]
pub(super) fn plan() -> CutoverPlan {
    let path = |value: &str| CutoverPath::from_path(Path::new(value)).unwrap();
    CutoverPlan::from_facts(CutoverFacts {
        places: CutoverPlaces {
            source_root: path("/home/u/Ensemblr"),
            source_config: path("/home/u/.config/ensemblr"),
            destination_root: path("/srv/ensemblr"),
            destination_config: path("/etc/ensemblr"),
            destination_data: path("/var/lib/ensemblr"),
        },
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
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

/// Reviewed cutover operations, a token claim and status survive wire encoding.
#[test]
fn round_trips_reviewed_cutover_and_product_status() {
    let plan = plan();
    let root = Path::new(plan.facts.places.source_root.as_str());
    let token = "cutover-test-token".to_owned();
    round_trip(&Request::Cutover(CutoverRequest::Review {
        confirmed_root: Some(root.to_owned()),
    }));
    round_trip(&Request::Cutover(CutoverRequest::ApplyReview {
        confirmed_root: root.to_owned(),
        fingerprint: plan.fingerprint,
    }));
    round_trip(&Request::Cutover(CutoverRequest::Acknowledge {
        token: token.clone(),
    }));
    round_trip(&Response::Cutover(CutoverResponse::Offer {
        claim: Some(CutoverClaim {
            offer: CutoverOffer {
                suggested_root: root.to_owned(),
                evidence_problem: None,
            },
            token,
        }),
    }));
    round_trip(&Failure::Cutover(CutoverFailure::ClaimRefused));
    round_trip(&Failure::Cutover(CutoverFailure::RootChanged));
    for action in ["dry_run", "apply"] {
        assert!(
            serde_json::from_value::<CutoverRequest>(
                serde_json::json!({ "action": action, "fingerprint": plan.fingerprint }),
            )
            .is_err()
        );
    }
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
