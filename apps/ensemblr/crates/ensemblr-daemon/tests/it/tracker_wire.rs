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
    preserves_wire::<IntegrationsRequest>(include_str!("../fixtures/tracker-wire/requests.jsonl"));
    preserves_wire::<IntegrationsRequest>(include_str!(
        "../fixtures/kaneo-wire/legacy-requests.jsonl"
    ));
}

/// Verifies the captured Linear answers; takes no inputs and returns nothing.
#[test]
fn linear_responses_preserve_the_frozen_wire() {
    preserves_wire::<IntegrationsResponse>(include_str!(
        "../fixtures/tracker-wire/responses.jsonl"
    ));
    preserves_wire::<IntegrationsResponse>(include_str!(
        "../fixtures/kaneo-wire/legacy-responses.jsonl"
    ));
}

/// Verifies all Integrations update variants; takes no inputs and returns nothing.
#[test]
fn integrations_updates_preserve_the_frozen_wire() {
    preserves_wire::<IntegrationsUpdate>(include_str!("../fixtures/tracker-wire/updates.jsonl"));
    preserves_wire::<IntegrationsUpdate>(include_str!(
        "../fixtures/kaneo-wire/legacy-updates.jsonl"
    ));
}

/// Verifies a Linear Workspace creation event; takes no inputs and returns nothing.
#[test]
fn a_workspace_from_a_linear_issue_preserves_its_synced_event() {
    preserves_wire::<WorkspaceEvent>(include_str!(
        "../fixtures/tracker-wire/workspace-events.jsonl"
    ));
    preserves_wire::<WorkspaceEvent>(include_str!(
        "../fixtures/kaneo-wire/legacy-workspace-events.jsonl"
    ));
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

/// Verifies Kaneo Workspace bytes through the store decoder.
/// The pre-variant rejection is recorded by commit 0e0f3927; takes no inputs.
#[test]
fn a_kaneo_workspace_event_preserves_its_synced_bytes() {
    let encoded = include_str!("../fixtures/kaneo-wire/workspace-events.jsonl").trim();
    let event = ensemblr_event::from_json::<WorkspaceEvent>(encoded).unwrap();
    assert_eq!(ensemblr_event::to_json(&event).unwrap(), encoded);
}
