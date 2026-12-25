//! Kaneo wire contracts and legacy Linear account serialization.
use ensemblr_protocol::{
    IntegrationsRequest, IntegrationsResponse, SignInExport, SignInRef, SourceRequest,
    TrackerProblem, TrackerSource,
};
use serde::{Serialize, de::DeserializeOwned};

/// Decodes `json` at the public wire boundary and verifies its canonical bytes are stable.
#[expect(
    clippy::unwrap_used,
    reason = "invalid wire samples must fail the test"
)]
fn round_trip<T: Serialize + DeserializeOwned>(json: &str) {
    let value: T = serde_json::from_str(json).unwrap();
    let encoded = serde_json::to_string(&value).unwrap();
    let decoded: T = serde_json::from_str(&encoded).unwrap();
    assert_eq!(serde_json::to_string(&decoded).unwrap(), encoded);
}

/// Verifies kaneo connect sign in and relay requests round trip; takes no inputs and returns nothing.
#[test]
fn kaneo_connect_sign_in_and_relay_requests_round_trip() {
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    for json in [
        r#"{"integrations":"kaneo_connect","address":"https://cloud.kaneo.app","key":"test-only-key"}"#.to_owned(),
        r#"{"integrations":"kaneo_sign_in","address":"https://cloud.kaneo.app","relay":{"redirect_uri":"http://127.0.0.1:12345/callback","state":"test-state"}}"#.to_owned(),
        format!(r#"{{"integrations":"await_kaneo_sign_in","attempt":"{id}"}}"#),
        format!(r#"{{"integrations":"cancel_kaneo_sign_in","attempt":"{id}"}}"#),
        r#"{"integrations":"bind_kaneo_callback"}"#.to_owned(),
        format!(r#"{{"integrations":"await_kaneo_callback","callback":"{id}"}}"#),
        format!(r#"{{"integrations":"cancel_kaneo_callback","callback":"{id}"}}"#),
        format!(r#"{{"integrations":"finish_kaneo_sign_in","attempt":"{id}","code":"test-code","state":"test-state"}}"#),
        format!(r#"{{"integrations":"kaneo_sign_out","account":"{id}"}}"#),
    ] { round_trip::<IntegrationsRequest>(&json); }
}

/// Verifies kaneo source account and spec refusal round trip; takes no inputs and returns nothing.
#[test]
fn kaneo_source_account_and_spec_refusal_round_trip() {
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    round_trip::<TrackerSource>(&format!(r#"{{"source":"kaneo","account":"{id}"}}"#));
    round_trip::<SourceRequest>(&format!(
        r#"{{"kind":"kaneo_issue","account":"{id}","issue":"issue"}}"#
    ));
    round_trip::<SignInRef>(&format!(r#"{{"sign_in":"kaneo","account":"{id}"}}"#));
    round_trip::<TrackerProblem>(r#"{"problem":"spec_refused"}"#);
    round_trip::<IntegrationsResponse>(&format!(
        r#"{{"integrations":"kaneo_signed_in","account":{{"id":"{id}","address":"https://cloud.kaneo.app","api_address":"https://cloud.kaneo.app/api","user":{{"id":"user","name":"User"}},"state":{{"state":"spec_refused","missing":["GET /task/by-ticket-id/{{ticket}}"],"floor":"v2.29.3"}}}}}}"#
    ));
}

/// Verifies copied kaneo credentials keep their kind and expiry and redact debug; takes no inputs and returns nothing.
#[test]
fn copied_kaneo_credentials_keep_their_kind_and_expiry_and_redact_debug() {
    for kind in ["api_key", "session"] {
        let json = format!(
            r#"{{"provider":"kaneo","address":"https://cloud.kaneo.app","api_address":"https://cloud.kaneo.app/api","credential":"test-only-secret","kind":"{kind}","expires_at":1800000000000}}"#
        );
        let export: SignInExport = serde_json::from_str(&json).unwrap();
        assert!(!format!("{export:?}").contains("test-only-secret"));
        let encoded = serde_json::to_value(&export).unwrap();
        assert_eq!(encoded["kind"], kind);
        assert_eq!(encoded["expires_at"], 1_800_000_000_000_i64);
        round_trip::<SignInExport>(&json);
    }
}

/// Verifies issue reads accept kaneo accounts without changing linear scalar accounts; takes no inputs and returns nothing.
#[test]
fn issue_reads_accept_kaneo_accounts_without_changing_linear_scalar_accounts() {
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    for account in [
        format!("\"{id}\""),
        format!(r#"{{"tracker":"kaneo","account":"{id}"}}"#),
    ] {
        let json =
            format!(r#"{{"integrations":"linear_issue","account":{account},"issue":"KAN-1"}}"#);
        let request: IntegrationsRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(serde_json::to_string(&request).unwrap(), json);
    }
}

/// Verifies all fourteen Kaneo notice tags; takes no inputs and returns nothing.
#[test]
fn kaneo_notice_codes_round_trip() {
    for code in [
        "address_invalid",
        "spec_refused",
        "unauthorized",
        "unreachable",
        "rate_limited",
        "sign_in_timed_out",
        "sign_in_denied",
        "sign_in_canceled",
        "ports_busy",
        "asset_host_refused",
        "narrowed",
        "close_out_skipped",
        "project_key_ambiguous",
        "sync_paused",
    ] {
        round_trip::<ensemblr_protocol::IntegrationsNotice>(&format!(
            r#"{{"notice":"kaneo_{code}"}}"#
        ));
    }
}

/// Verifies omitted fields default without inventing a connected account; takes no inputs and returns nothing.
#[test]
fn omitted_kaneo_fields_default_to_an_unreachable_account() {
    let account: ensemblr_protocol::KaneoAccountInfo = serde_json::from_str("{}").unwrap();
    assert_eq!(
        account.state,
        ensemblr_protocol::KaneoAccountState::Unreachable
    );
    assert!(account.expires_at.is_none());
}

/// Due dates round-trip while legacy Linear detail bytes remain unchanged.
#[test]
fn kaneo_due_date_is_additive_to_legacy_details() {
    let legacy =
        include_str!("../../../ensemblr-daemon/tests/fixtures/kaneo-wire/legacy-responses.jsonl")
            .lines()
            .find(|line| line.contains("\"integrations\":\"linear_issue\""))
            .expect("the frozen detail exists");
    let response: IntegrationsResponse = serde_json::from_str(legacy).unwrap();
    assert_eq!(serde_json::to_string(&response).unwrap(), legacy);
    let IntegrationsResponse::Issue { detail } = response else {
        panic!("expected a detail")
    };
    assert_eq!(detail.due_date, None);
    let dated = ensemblr_protocol::IssueDetail {
        due_date: Some("2026-12-31".into()),
        ..*detail
    };
    let json = serde_json::to_string(&dated).unwrap();
    let decoded: ensemblr_protocol::IssueDetail = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.due_date.as_deref(), Some("2026-12-31"));
}
