//! Linear wire captured with the unchanged phase-28 serializers.

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_protocol::{IntegrationsRequest, IntegrationsResponse, IntegrationsUpdate};
use serde::{Serialize, de::DeserializeOwned};

/// Decodes each line of `fixture` and verifies its original serialized bytes.
/// Returns nothing; invalid or changed wire data fails the test.
#[expect(
    clippy::unwrap_used,
    reason = "invalid captured wire must fail the test"
)]
fn preserves_wire<T: Serialize + DeserializeOwned>(fixture: &str) {
    for line in fixture.lines() {
        let typed: T = serde_json::from_str(line).unwrap();
        assert_eq!(serde_json::to_string(&typed).unwrap(), line);
    }
}

/// Verifies the captured Linear requests; takes no inputs and returns nothing.
#[test]
fn linear_requests_preserve_the_frozen_wire() {
    preserves_wire::<IntegrationsRequest>(include_str!("fixtures/tracker-wire/requests.jsonl"));
}

/// Verifies the captured Linear answers; takes no inputs and returns nothing.
#[test]
fn linear_responses_preserve_the_frozen_wire() {
    preserves_wire::<IntegrationsResponse>(include_str!("fixtures/tracker-wire/responses.jsonl"));
}

/// Verifies all Integrations update variants; takes no inputs and returns nothing.
#[test]
fn integrations_updates_preserve_the_frozen_wire() {
    preserves_wire::<IntegrationsUpdate>(include_str!("fixtures/tracker-wire/updates.jsonl"));
}

/// Verifies a Linear Workspace creation event; takes no inputs and returns nothing.
#[test]
fn a_workspace_from_a_linear_issue_preserves_its_synced_event() {
    preserves_wire::<WorkspaceEvent>(include_str!("fixtures/tracker-wire/workspace-events.jsonl"));
}

/// Verifies omitted account selectors decode for reads and edits, returning nothing.
#[test]
fn requests_without_an_account_keep_the_legacy_defaults() {
    for line in [
        r#"{"integrations":"linear_metadata"}"#,
        r#"{"integrations":"linear_asset","url":"https://uploads.linear.app/sample"}"#,
    ] {
        let _: IntegrationsRequest = serde_json::from_str(line).unwrap();
    }
}

/// Tests the pre-Kaneo store decoder against a future Workspace event.
/// Takes no inputs and returns nothing; a changed rejection fails the test.
#[test]
fn the_pre_kaneo_decoder_refuses_a_kaneo_workspace_event() {
    let encoded = r#"{"type":"created","project":"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e","name":"kaneo-codec","naming":{"placeholder":false,"provisional":false,"named":false},"branch":"kan-1","ownership":"cut","base":null,"source":{"kind":"issue","title":"Kaneo codec","url":"https://cloud.kaneo.app/acme/task/KAN-1","tracker":{"kind":"kaneo","organization":"org","issue":"issue","key":"KAN-1","project":"project"}},"column":"in_progress"}"#;
    let result = ensemblr_event::from_json::<WorkspaceEvent>(encoded);
    assert!(
        result.is_err(),
        "old decoder must reject the unknown Tracker tag"
    );
    assert!(result.unwrap_err().0.contains("kaneo"));
}
