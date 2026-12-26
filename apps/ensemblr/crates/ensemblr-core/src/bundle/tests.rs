use std::collections::BTreeSet;

use super::{BundleRecord, GitOid};
use crate::branch::BranchName;

#[test]
fn an_oid_is_forty_or_sixty_four_lowercase_hex_characters() {
    assert!(GitOid::parse(&"0".repeat(40)).is_ok());
    assert!(GitOid::parse(&"f".repeat(64)).is_ok());
    for text in ["", "--upload-pack=x", &"A".repeat(40), &"0".repeat(41)] {
        assert!(GitOid::parse(text).is_err(), "{text:?}");
    }
    assert!(serde_json::from_str::<GitOid>("\"-x\"").is_err());
}

#[test]
fn a_record_is_written_with_every_key_an_older_daemon_requires() {
    let oid = GitOid::parse(&"0".repeat(40)).unwrap();
    let record = BundleRecord {
        part: 0,
        head: oid.clone(),
        branch: BranchName::new("feature").unwrap(),
        base: None,
        wip: oid,
        prerequisites: Vec::new(),
        refs: Vec::new(),
        chunks: [],
        size: 1,
    };

    let mut written = serde_json::to_value(&record).unwrap();

    let keys: BTreeSet<&str> = written
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let required = [
        "base",
        "branch",
        "chunks",
        "head",
        "part",
        "prerequisites",
        "refs",
        "size",
        "wip",
    ];
    assert_eq!(keys, BTreeSet::from(required));
    assert_eq!(written["chunks"], serde_json::json!([]));

    written["chunks"] = serde_json::json!([{ "hash": "0", "size": 1 }]);
    assert_eq!(
        serde_json::from_value::<BundleRecord>(written).unwrap(),
        record
    );
}
