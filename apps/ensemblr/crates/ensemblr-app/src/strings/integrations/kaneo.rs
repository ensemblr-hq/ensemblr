//! Localized Kaneo account states, connect fields and notice codes.
use ensemblr_client::integrations::{IntegrationsNotice, KaneoAccountInfo, TrackerProblem};
use ensemblr_lang::Msg;
/// Explains that Kaneo credentials can be copied without rotation.
pub(crate) const COPY_NOTE: Msg = msg("integrations-kaneo-copy-note");
use crate::strings::{msg, tr, tr_with};
/// The localized name text.
pub(crate) const NAME: Msg = msg("integrations-kaneo-name");
/// The connect row's name while no account is listed.
pub(crate) const NOT_CONNECTED: Msg = msg("integrations-kaneo-not-connected");
/// The localized description text.
pub(crate) const DESCRIPTION: Msg = msg("integrations-kaneo-description");
/// The localized connect text.
pub(crate) const CONNECT: Msg = msg("integrations-kaneo-connect");
/// The localized connect key text.
pub(crate) const CONNECT_KEY: Msg = msg("integrations-kaneo-connect-key");
/// The localized browser text.
pub(crate) const BROWSER: Msg = msg("integrations-kaneo-browser");
/// The localized address text.
pub(crate) const ADDRESS: Msg = msg("integrations-kaneo-address");
/// The localized address help text.
pub(crate) const ADDRESS_HELP: Msg = msg("integrations-kaneo-address-help");
/// The localized api address text.
pub(crate) const API_ADDRESS: Msg = msg("integrations-kaneo-api-address");
/// The localized key text.
pub(crate) const KEY: Msg = msg("integrations-kaneo-key");
/// The localized key help text.
pub(crate) const KEY_HELP: Msg = msg("integrations-kaneo-key-help");
/// The localized key required text.
pub(crate) const KEY_REQUIRED: Msg = msg("integrations-kaneo-key-required");
/// The localized connected text.
pub(crate) const CONNECTED: Msg = msg("integrations-kaneo-connected");
/// The localized reconnect text.
pub(crate) const RECONNECT: Msg = msg("integrations-kaneo-reconnect");
/// The localized reconnect required text.
pub(crate) const RECONNECT_REQUIRED: Msg = msg("integrations-kaneo-reconnect-required");
/// The localized unreachable text.
pub(crate) const UNREACHABLE: Msg = msg("integrations-kaneo-unreachable");
/// The localized spec refused text.
pub(crate) const SPEC_REFUSED: Msg = msg("integrations-kaneo-spec-refused");
/// The localized disconnect text.
pub(crate) const DISCONNECT: Msg = msg("integrations-kaneo-disconnect");
/// The question the disconnect dialog asks.
pub(crate) const DISCONNECT_TITLE: Msg = msg("integrations-kaneo-disconnect-title");
/// The localized disconnect body text.
pub(crate) const DISCONNECT_BODY: Msg = msg("integrations-kaneo-disconnect-body");

/// What disconnecting removes, inside a Fleet.
pub(crate) const DISCONNECT_BODY_FLEET: Msg = msg("integrations-kaneo-disconnect-body-fleet");
/// The localized address invalid text.
pub(crate) const ADDRESS_INVALID: Msg = msg("integrations-kaneo-address-invalid");

/// Names `account` in a list of accounts: its instance, and what tells it
/// apart from the others of `all`.
///
/// Another account at the same address adds the person, whatever it is called;
/// an instance of the same name at another address adds the host and port. An
/// account with both adds both. Returns the localized name.
pub(crate) fn account_name(account: &KaneoAccountInfo, all: &[KaneoAccountInfo]) -> String {
    let others = || all.iter().filter(|other| other.id != account.id);
    let person = others()
        .any(|other| other.address == account.address)
        .then(|| account.user.name.clone());
    let host = others()
        .any(|other| other.address != account.address && other.label() == account.label())
        .then(|| authority(&account.address));
    let name = ("name", account.label().into());
    match (host, person) {
        (Some(host), Some(person)) => tr_with(
            "integrations-kaneo-account-name-both",
            &[name, ("authority", host.into()), ("person", person.into())],
        ),
        (Some(detail), None) | (None, Some(detail)) => tr_with(
            "integrations-kaneo-account-name",
            &[name, ("detail", detail.into())],
        ),
        (None, None) => account.label().to_owned(),
    }
}

/// The host and, when it isn't the scheme's own, the port of `address`; the
/// whole address when it has no host.
fn authority(address: &str) -> String {
    let parsed = url::Url::parse(address).ok();
    let host = parsed.as_ref().and_then(url::Url::host_str);
    match (host, parsed.as_ref().and_then(url::Url::port)) {
        (Some(host), Some(port)) => format!("{host}:{port}"),
        (Some(host), None) => host.to_owned(),
        _ => address.to_owned(),
    }
}

/// Names the Kaneo `account` for the Copy dialog; returns a localized label.
pub(crate) fn copy_name(account: &str) -> String {
    tr_with(
        "integrations-kaneo-copy-name",
        &[("account", account.into())],
    )
}

/// Formats optional session `expires_at`, in milliseconds since the Unix
/// epoch, as an expiry line with its local day as the system writes dates.
pub(crate) fn expiry(expires_at: Option<i64>) -> Option<String> {
    expires_at.map(|expiry| {
        let expiry = chrono::DateTime::from_timestamp_millis(expiry).map_or_else(
            || expiry.to_string(),
            |at| ensemblr_ui::clock::date(at.with_timezone(&chrono::Local).date_naive()),
        );
        tr_with("integrations-kaneo-expires", &[("expiry", expiry.into())])
    })
}

/// Formats who is signed in to `account`, its health and optional expiry; returns
/// its row subtitle.
pub(crate) fn account_line(account: &KaneoAccountInfo) -> String {
    let refusal =
        if let ensemblr_client::integrations::KaneoAccountState::SpecRefused { missing, floor } =
            &account.state
        {
            notice(&IntegrationsNotice::KaneoSpecRefused {
                missing: missing.clone(),
                floor: floor.clone(),
            })
        } else {
            String::new()
        };
    let expiry = expiry(account.expires_at).unwrap_or_default();
    tr_with(
        "integrations-kaneo-account-line",
        &[
            (
                "state",
                crate::ui::integrations::kaneo::state(account).into(),
            ),
            ("user", account.user.name.as_str().into()),
            ("expiry", expiry.as_str().into()),
            ("refusal", refusal.as_str().into()),
            (
                "has-expiry",
                if expiry.is_empty() { "no" } else { "yes" }.into(),
            ),
            (
                "has-refusal",
                if refusal.is_empty() { "no" } else { "yes" }.into(),
            ),
        ],
    )
}

/// Maps shared `problem` values to localized Kaneo words; returns a static message.
pub(crate) fn problem(problem: TrackerProblem) -> &'static str {
    match problem {
        TrackerProblem::SpecRefused => SPEC_REFUSED.get(),
        TrackerProblem::AddressInvalid => ADDRESS_INVALID.get(),
        TrackerProblem::AssetHostRefused => tr("integrations-kaneo-asset-host-refused"),
        TrackerProblem::SyncPaused => tr("integrations-kaneo-sync-paused"),
        TrackerProblem::NotFound | TrackerProblem::InvalidRequest => {
            tr("integrations-kaneo-unreachable")
        }
        TrackerProblem::ReconnectRequired => RECONNECT_REQUIRED.get(),
        TrackerProblem::RateLimited { .. } => tr("integrations-kaneo-rate-limited"),
        TrackerProblem::PermissionDenied => tr("integrations-kaneo-unauthorized"),
        TrackerProblem::WaitingForFleet | TrackerProblem::Unreachable => UNREACHABLE.get(),
    }
}

/// Formats a Kaneo `notice` without exposing a credential; returns localized text.
pub(crate) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::KaneoSpecRefused { missing, floor } => tr_with(
            "integrations-kaneo-spec-notice",
            &[
                ("missing", missing.join(", ").into()),
                ("floor", floor.as_str().into()),
            ],
        ),
        N::KaneoAddressInvalid => tr("integrations-kaneo-address-invalid").to_owned(),
        N::KaneoUnauthorized => tr("integrations-kaneo-unauthorized").to_owned(),
        N::KaneoUnreachable => tr("integrations-kaneo-unreachable").to_owned(),
        N::KaneoRateLimited => tr("integrations-kaneo-rate-limited").to_owned(),
        N::KaneoSignInTimedOut => tr("integrations-kaneo-sign-in-timed-out").to_owned(),
        N::KaneoSignInDenied => tr("integrations-kaneo-sign-in-denied").to_owned(),
        N::KaneoSignInCanceled => tr("integrations-kaneo-sign-in-canceled").to_owned(),
        N::KaneoPortsBusy => tr("integrations-kaneo-ports-busy").to_owned(),
        N::KaneoAssetHostRefused => tr("integrations-kaneo-asset-host-refused").to_owned(),
        N::KaneoNarrowed { .. } => tr("integrations-kaneo-narrowed").to_owned(),
        N::KaneoCloseOutSkipped { .. } => tr("integrations-kaneo-close-out-skipped").to_owned(),
        N::KaneoProjectKeyAmbiguous { .. } => {
            tr("integrations-kaneo-project-key-ambiguous").to_owned()
        }
        N::KaneoSyncPaused => tr("integrations-kaneo-sync-paused").to_owned(),
        _ => crate::strings::integrations::notice(notice),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Verifies the row says who is signed in and the state, with no address.
    #[test]
    fn the_account_line_says_who_and_never_where() {
        let account: KaneoAccountInfo = serde_json::from_value(serde_json::json!({
            "address": "https://kaneo.example.test",
            "api_address": "https://kaneo.example.test/api",
            "user": {"id": "u", "name": "Ada"},
            "state": {"state": "connected"},
        }))
        .expect("a readable account");
        assert_eq!(account_line(&account), "Signed in as Ada · Connected");
    }
    /// Returns `user`'s account at the instance of `host`, called `label`.
    fn at(host: &str, user: &str, label: &str) -> KaneoAccountInfo {
        serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4(),
            "address": format!("https://{host}"),
            "api_address": format!("https://{host}/api"),
            "user": {"id": user, "name": user},
            "instance_name": label,
            "state": {"state": "connected"},
        }))
        .expect("a readable account")
    }
    /// Verifies a shared address and a shared name are told apart independently.
    #[test]
    fn accounts_sharing_an_address_and_a_name_all_read_differently() {
        let all = [
            at("a.example", "Ada", "Team"),
            at("b.example", "Ada", "Team"),
            at("a.example", "Grace", "a.example"),
            at("b.example", "Grace", "b.example"),
        ];
        let names: Vec<_> = all.iter().map(|one| account_name(one, &all)).collect();
        assert_eq!(
            names,
            [
                "Team · a.example · Ada",
                "Team · b.example · Ada",
                "a.example · Grace",
                "b.example · Grace",
            ]
        );
    }
    /// Verifies optional row fields retain spaces around their separator.
    #[test]
    fn optional_row_fields_have_spaced_separators() {
        let line = tr_with(
            "integrations-kaneo-account-line",
            &[
                ("user", "Ada".into()),
                ("state", "Connected".into()),
                ("expiry", "Expires".into()),
                ("refusal", "Refused".into()),
                ("has-expiry", "yes".into()),
                ("has-refusal", "yes".into()),
            ],
        );
        assert_eq!(line, "Signed in as Ada · Connected · Refused · Expires");
    }
    /// Verifies expiry names its local day in the system's date format.
    #[test]
    fn expiry_shows_its_day_as_the_system_writes_dates() {
        let noon = chrono::NaiveDate::from_ymd_opt(2027, 1, 20)
            .and_then(|day| day.and_hms_opt(12, 0, 0))
            .unwrap();
        let expires_at = noon
            .and_local_timezone(chrono::Local)
            .unwrap()
            .timestamp_millis();
        let day = ensemblr_ui::clock::date(noon.date());
        assert!(expiry(Some(expires_at)).unwrap().contains(&day));
        assert_eq!(expiry(None), None);
    }
    /// Verifies address invalid has its own words; takes no inputs and returns nothing.
    #[test]
    fn address_invalid_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoAddressInvalid),
            tr("integrations-kaneo-address-invalid")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoAddressInvalid), "");
    }
    /// Verifies unauthorized has its own words; takes no inputs and returns nothing.
    #[test]
    fn unauthorized_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoUnauthorized),
            tr("integrations-kaneo-unauthorized")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoUnauthorized), "");
    }
    /// Verifies unreachable has its own words; takes no inputs and returns nothing.
    #[test]
    fn unreachable_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoUnreachable),
            tr("integrations-kaneo-unreachable")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoUnreachable), "");
    }
    /// Verifies rate limited has its own words; takes no inputs and returns nothing.
    #[test]
    fn rate_limited_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoRateLimited),
            tr("integrations-kaneo-rate-limited")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoRateLimited), "");
    }
    /// Verifies sign in timed out has its own words; takes no inputs and returns nothing.
    #[test]
    fn sign_in_timed_out_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoSignInTimedOut),
            tr("integrations-kaneo-sign-in-timed-out")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoSignInTimedOut), "");
    }
    /// Verifies sign in denied has its own words; takes no inputs and returns nothing.
    #[test]
    fn sign_in_denied_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoSignInDenied),
            tr("integrations-kaneo-sign-in-denied")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoSignInDenied), "");
    }
    /// Verifies sign in canceled has its own words; takes no inputs and returns nothing.
    #[test]
    fn sign_in_canceled_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoSignInCanceled),
            tr("integrations-kaneo-sign-in-canceled")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoSignInCanceled), "");
    }
    /// Verifies ports busy has its own words; takes no inputs and returns nothing.
    #[test]
    fn ports_busy_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoPortsBusy),
            tr("integrations-kaneo-ports-busy")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoPortsBusy), "");
    }
    /// Verifies asset host refused has its own words; takes no inputs and returns nothing.
    #[test]
    fn asset_host_refused_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoAssetHostRefused),
            tr("integrations-kaneo-asset-host-refused")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoAssetHostRefused), "");
    }
    /// Verifies sync paused has its own words; takes no inputs and returns nothing.
    #[test]
    fn sync_paused_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoSyncPaused),
            tr("integrations-kaneo-sync-paused")
        );
        assert_ne!(notice(&IntegrationsNotice::KaneoSyncPaused), "");
    }

    /// Verifies spec refusal names missing operations and floor; takes no inputs and returns nothing.

    #[test]

    fn spec_refusal_names_missing_operations_and_floor() {
        let said = notice(&IntegrationsNotice::KaneoSpecRefused {
            missing: vec!["GET /api/example".into()],
            floor: "v2.29.3".into(),
        });
        assert!(said.contains("GET /api/example"));
        assert!(said.contains("v2.29.3"));
    }
    /// Verifies narrowed has its own words; takes no inputs and returns nothing.
    #[test]
    fn narrowed_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoNarrowed { failures: vec![] }),
            tr("integrations-kaneo-narrowed")
        );
    }
    /// Verifies close out skipped has its own words; takes no inputs and returns nothing.
    #[test]
    fn close_out_skipped_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoCloseOutSkipped {
                organization: ensemblr_core::integrations::KaneoOrganizationId::default()
            }),
            tr("integrations-kaneo-close-out-skipped")
        );
    }
    /// Verifies project key ambiguous has its own words; takes no inputs and returns nothing.
    #[test]
    fn project_key_ambiguous_has_its_own_words() {
        assert_eq!(
            notice(&IntegrationsNotice::KaneoProjectKeyAmbiguous {
                project: ensemblr_core::ProjectId::default(),
                key: "KAN".into()
            }),
            tr("integrations-kaneo-project-key-ambiguous")
        );
    }
}
