use super::GitOid;

#[test]
fn an_oid_is_forty_or_sixty_four_lowercase_hex_characters() {
    assert!(GitOid::parse(&"0".repeat(40)).is_ok());
    assert!(GitOid::parse(&"f".repeat(64)).is_ok());
    for text in ["", "--upload-pack=x", &"A".repeat(40), &"0".repeat(41)] {
        assert!(GitOid::parse(text).is_err(), "{text:?}");
    }
    assert!(serde_json::from_str::<GitOid>("\"-x\"").is_err());
}
