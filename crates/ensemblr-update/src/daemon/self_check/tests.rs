use super::*;

const FORMATS: StoreFormats = StoreFormats::new(&[("history_schema", 6), ("events", 1)]);

#[test]
fn only_exactly_matching_store_formats_allow_rollback() {
    let report = self_check_json("0.3.0", FORMATS).unwrap();
    assert!(permits_rollback(&report, "0.3.0", FORMATS).unwrap());
    let different = StoreFormats::new(&[("history_schema", 7), ("events", 1)]);
    assert!(!permits_rollback(&report, "0.3.0", different).unwrap());
    assert!(permits_rollback(&report, "0.3.1", FORMATS).is_err());
}

#[test]
fn a_missing_or_malformed_format_keeps_a_strict_version_but_disables_rollback() {
    for report in [
        br#"{"schema":1,"version":"0.3.0"}"#.as_slice(),
        br#"{"schema":1,"version":"0.3.0","store_formats":{"history_schema":"6"}}"#,
        br#"{"schema":2,"version":"0.3.0","store_formats":{"history_schema":6,"events":1}}"#,
    ] {
        assert!(!permits_rollback(report, "0.3.0", FORMATS).unwrap());
        assert!(permits_rollback(report, "0.3.1", FORMATS).is_err());
    }
}
