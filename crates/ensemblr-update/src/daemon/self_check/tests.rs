use super::*;

#[test]
fn a_missing_or_malformed_format_keeps_a_strict_version_but_disables_rollback() {
    for report in [
        br#"{"schema":1,"version":"0.3.0"}"#.as_slice(),
        br#"{"schema":1,"version":"0.3.0","store_formats":{"history_schema":"6"}}"#,
        br#"{"schema":2,"version":"0.3.0","store_formats":{"history_schema":6,"events":1}}"#,
    ] {
        let report = inspect_report(report).unwrap();
        assert_eq!(report.version.to_string(), "0.3.0");
        assert!(report.formats.is_none());
    }
}
