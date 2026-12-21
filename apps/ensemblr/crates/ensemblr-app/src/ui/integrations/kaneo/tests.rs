//! Kaneo connect validation at the view boundary.
use super::valid_addresses;

/// Verifies remote addresses require https.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn remote_addresses_require_https() {
    assert!(valid_addresses("https://cloud.kaneo.app", ""));
    assert!(!valid_addresses("http://kaneo.example", ""));
    assert!(!valid_addresses("not an address", ""));
    assert!(!valid_addresses("https://person:secret@example.com", ""));
}

/// Verifies loopback addresses allow http.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn loopback_addresses_allow_http() {
    for address in ["http://localhost:3000", "http://127.0.0.1", "http://[::1]"] {
        assert!(valid_addresses(address, ""));
    }
    assert!(!valid_addresses("http://localhost.example", ""));
}

/// Verifies optional api address is validated independently.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn optional_api_address_is_validated_independently() {
    assert!(valid_addresses(
        "https://kaneo.example",
        "https://api.example/api"
    ));
    assert!(!valid_addresses(
        "https://kaneo.example",
        "http://api.example"
    ));
    assert!(!valid_addresses(
        "https://kaneo.example",
        "https://api.example?key=x"
    ));
}

/// Verifies trackers pass when either is connected and can be skipped.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn trackers_pass_when_either_is_connected_and_can_be_skipped() {
    use crate::model::onboarding::{Step, Wizard, gate};
    use ensemblr_core::setup::{CheckId, CheckState};
    for id in [CheckId::Linear, CheckId::Kaneo] {
        let mut report = crate::model::onboarding::testing::none_ready();
        if let Some(check) = report.checks.iter_mut().find(|c| c.id == id) {
            check.state = CheckState::Passed;
        } else {
            report.checks.push(ensemblr_core::setup::Check {
                id,
                state: CheckState::Passed,
                role: ensemblr_core::setup::Role::Optional,
                relevant: true,
                fixes: vec![],
                facts: vec![],
                checked_at_ms: None,
            });
        }
        assert!(gate(Step::Trackers, &report));
    }
    let mut wizard = Wizard::new(false);
    wizard.step = Step::Trackers;
    assert!(wizard.can_continue(&ensemblr_core::setup::SetupReport::default()));
    wizard.defer();
    assert_eq!(wizard.step, Step::Ready);
}

/// Verifies Reconnect is offered only to an account that needs or soon needs it.
#[test]
fn reconnect_is_offered_only_when_it_is_due() {
    use super::{RENEW_WINDOW_MS, offers_reconnect};
    use ensemblr_client::integrations::KaneoAccountState::{
        Connected, ReconnectRequired, Unreachable,
    };
    const NOW: u64 = 1_800_000_000_000;
    let at = |ms: u64| i64::try_from(ms).ok();
    assert!(!offers_reconnect(&Connected, None, NOW));
    assert!(!offers_reconnect(
        &Connected,
        at(NOW + RENEW_WINDOW_MS + 1),
        NOW
    ));
    assert!(offers_reconnect(&Connected, at(NOW + RENEW_WINDOW_MS), NOW));
    assert!(offers_reconnect(&Connected, at(NOW - 1), NOW));
    assert!(offers_reconnect(&ReconnectRequired, None, NOW));
    assert!(!offers_reconnect(&Unreachable, None, NOW));
}
