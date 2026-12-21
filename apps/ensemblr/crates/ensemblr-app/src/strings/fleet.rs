//! The Fleet's words (phase 19, part D6): the Settings section, "Add to My
//! Fleet", Remove and what a Fleet route says when it fails.

use ensemblr_client::{ClientError, Failure, FleetFailure, TunnelFailure};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

pub(crate) const SECTION_TITLE: Msg = msg("fleet-section-title");
pub(crate) const SECTION_NOTE: Msg = msg("fleet-section-note");

pub(crate) const THIS_TITLE: Msg = msg("fleet-this-title");
pub(crate) const NOT_JOINED: Msg = msg("fleet-not-joined");
pub(crate) const NOT_JOINED_BODY: Msg = msg("fleet-not-joined-body");
pub(crate) const IN_FLEET: Msg = msg("fleet-in-fleet");
/// This Machine's key `fingerprint`, with its label.
pub(crate) fn fingerprint(fingerprint: &str) -> String {
    tr_with("fleet-fingerprint", &[("fingerprint", fingerprint.into())])
}

pub(crate) const LISTEN_TITLE: Msg = msg("fleet-listen-title");
pub(crate) const LISTEN_ALL: Msg = msg("fleet-listen-all");
pub(crate) const LISTEN_CHOSEN: Msg = msg("fleet-listen-chosen");
pub(crate) const LISTEN_OFF: Msg = msg("fleet-listen-off");
pub(crate) const LISTEN_ALL_NOTE: Msg = msg("fleet-listen-all-note");
pub(crate) const LISTEN_CHOSEN_NOTE: Msg = msg("fleet-listen-chosen-note");
pub(crate) const LISTEN_OFF_NOTE: Msg = msg("fleet-listen-off-note");
pub(crate) const LISTEN_NONE_CHOSEN: Msg = msg("fleet-listen-none-chosen");
pub(crate) const LISTENING_ON: Msg = msg("fleet-listening-on");
/// The disclosure that holds the port and the hostnames.
pub(crate) const REACH_TITLE: Msg = msg("fleet-reach-title");
pub(crate) const PORT: Msg = msg("fleet-port");

/// A port the user typed that is no port number.
pub(crate) const PORT_PROBLEM: Msg = msg("fleet-port-problem");

/// The port field while it is empty: the Channel picks one.
pub(crate) const PORT_PLACEHOLDER: Msg = msg("fleet-port-placeholder");

pub(crate) const HOSTNAMES_TITLE: Msg = msg("fleet-hostnames-title");
pub(crate) const HOSTNAMES_NOTE: Msg = msg("fleet-hostnames-note");
pub(crate) const HOSTNAME_PLACEHOLDER: Msg = msg("fleet-hostname-placeholder");
pub(crate) const HOSTNAME_ADD: Msg = msg("fleet-hostname-add");
pub(crate) const HOSTNAME_REMOVE_TIP: Msg = msg("fleet-hostname-remove-tip");
pub(crate) const HOSTNAMES_NONE: Msg = msg("fleet-hostnames-none");

pub(crate) const MEMBERS_TITLE: Msg = msg("fleet-members-title");
pub(crate) const MEMBERS_NONE: Msg = msg("fleet-members-none");
pub(crate) const MEMBER_YOU: Msg = msg("fleet-member-you");
pub(crate) const MEMBER_REACHABLE: Msg = msg("fleet-member-reachable");
pub(crate) const MEMBER_UNREACHABLE: Msg = msg("fleet-member-unreachable");
pub(crate) const MEMBER_CHECKING: Msg = msg("fleet-member-checking");
/// Which Machine, `name`, added a member.
pub(crate) fn added_by(name: &str) -> String {
    tr_with("fleet-added-by", &[("name", name.into())])
}
/// A member's ⋯ button: its tooltip.
pub(crate) const MORE: Msg = msg("fleet-more");

pub(crate) const ADD_TO_FLEET: Msg = msg("fleet-add-to-fleet");
pub(crate) const ADD_MAC_NOTE: Msg = msg("fleet-add-mac-note");
pub(crate) const ADDING: Msg = msg("fleet-adding");
pub(crate) const ADD_TIP: Msg = msg("fleet-add-tip");
pub(crate) const ADD_FAILED: Msg = msg("fleet-add-failed");

/// Why "Add to My Fleet" failed. A keyring that can't keep `machine`'s key,
/// as on a computer reached over SSH with nobody signed in, has a way out
/// (ADR 0191): the encrypted file store. This computer's is chosen in
/// Integrations (`here`); Settings can't edit another's, whose CLI can.
pub(crate) fn add_failed(machine: &str, here: bool, error: &ClientError) -> String {
    if !matches!(
        error,
        ClientError::Daemon(Failure::Fleet(FleetFailure::Keyring { .. }))
    ) {
        return tr_with(
            "fleet-add-failed-reason",
            &[("reason", super::failures::of(error).into())],
        );
    }
    if here {
        tr_with(
            "fleet-add-no-keyring-here",
            &[
                ("machine", machine.into()),
                ("choice", super::integrations::secrets::ACCEPT_WEAK.into()),
            ],
        )
    } else {
        tr_with("fleet-add-no-keyring-there", &[("machine", machine.into())])
    }
}
pub(crate) const REMOVED_FROM_FLEET: Msg = msg("fleet-removed-from-fleet");
pub(crate) const NOT_ADMITTED: Msg = msg("fleet-not-admitted");
pub(crate) const REMOVE_FAILED: Msg = msg("fleet-remove-failed");
pub(crate) const SAVE_FAILED: Msg = msg("fleet-save-failed");
pub(crate) const CANCEL: Msg = msg("fleet-cancel");
pub(crate) const REMOVE_OK: Msg = msg("fleet-remove-ok");

pub(crate) const MENU_ADD: Msg = msg("fleet-menu-add");
pub(crate) const MENU_REMOVE: Msg = msg("fleet-menu-remove");
pub(crate) const MENU_SETTINGS: Msg = msg("fleet-menu-settings");

pub(crate) const ROUTE_FLEET: Msg = msg("fleet-route-fleet");

/// The route line of an entry with both routes.
pub(crate) fn route_fleet_or_ssh(ssh: &str) -> String {
    tr_with("fleet-route-fleet-or-ssh", &[("ssh", ssh.into())])
}

/// The dialog's title.
pub(crate) fn remove_title(name: &str) -> String {
    tr_with("fleet-remove-title", &[("name", name.into())])
}

/// What removing the Machine `name` means: that it can't connect, that it
/// `forgets` what the Fleet shares when it holds any, and whom it `added`.
/// Returns the dialog's body.
pub(crate) fn remove_body(name: &str, forgets: bool, added: &[String]) -> String {
    let body = tr_with("fleet-remove-body", &[("name", name.into())]);
    let forgets = forgets.then(|| tr("fleet-remove-forgets"));
    let added = (!added.is_empty())
        .then(|| tr_with("fleet-remove-added", &[("added", added.join(", ").into())]));
    let sentences: Vec<&str> = std::iter::once(body.as_str())
        .chain(forgets)
        .chain(added.as_deref())
        .collect();
    ensemblr_lang::join_sentences(&sentences)
}

/// Why a Fleet route failed, in a sentence.
pub(crate) fn tunnel_failure(failure: &TunnelFailure, name: &str) -> String {
    match failure {
        TunnelFailure::NotJoined => tr("fleet-tunnel-not-joined").to_owned(),
        TunnelFailure::Unreachable { tried } => tr_with(
            "fleet-tunnel-unreachable",
            &[("name", name.into()), ("tried", tried.join(", ").into())],
        ),
        TunnelFailure::NotAdmitted => NOT_ADMITTED.get().to_owned(),
        TunnelFailure::FleetVersion { ours, theirs } => {
            let args = [
                ("name", name.into()),
                ("theirs", (*theirs).into()),
                ("ours", (*ours).into()),
            ];
            if theirs < ours {
                tr_with("fleet-tunnel-version-theirs", &args)
            } else {
                tr_with("fleet-tunnel-version-ours", &args)
            }
        }
        TunnelFailure::Timeout => tr_with("fleet-tunnel-timeout", &[("name", name.into())]),
    }
}

/// The one notice after the first sync.
pub(crate) const SHARED_NOTICE: Msg = msg("fleet-shared-notice");

/// Heads what to do if the Machine `name` is lost. Returns the heading.
pub(crate) fn remove_lost(name: &str) -> String {
    tr_with("fleet-remove-lost", &[("name", name.into())])
}

/// Under that heading: why the steps matter.
pub(crate) const REMOVE_LOST_LINE: Msg = msg("fleet-remove-lost-line");

/// The step for the Linear accounts.
pub(crate) const REMOVE_LOST_LINEAR: Msg = msg("fleet-remove-lost-linear");

/// The step for the Kaneo accounts.
pub(crate) const REMOVE_LOST_KANEO: Msg = msg("fleet-remove-lost-kaneo");

/// The step for the Infisical Machine Identities.
pub(crate) const REMOVE_LOST_INFISICAL: Msg = msg("fleet-remove-lost-infisical");

/// Names `count` shared Secret rows. Returns the row's name.
pub(crate) fn remove_lost_rows(count: u32) -> String {
    tr_with("fleet-remove-lost-rows", &[("count", count.into())])
}

/// The step for `count` shared Secret rows. Returns it.
pub(crate) fn remove_lost_rows_step(count: u32) -> String {
    tr_with("fleet-remove-lost-rows-step", &[("count", count.into())])
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, Failure, FleetFailure};

    use super::add_failed;

    #[test]
    fn a_keyring_refusal_names_the_machine_and_the_way_out() {
        let refused = ClientError::Daemon(Failure::Fleet(FleetFailure::Keyring {
            reason: "no keyring answers (Denied)".to_owned(),
        }));
        let there = add_failed("bigTasty", false, &refused);
        assert!(there.starts_with("bigTasty has no keyring"), "{there}");
        assert!(there.contains("ensemblr secrets use-file-store"), "{there}");
        let here = add_failed("This Mac", true, &refused);
        assert!(here.contains("Use encrypted file"), "{here}");
    }

    #[test]
    fn another_failure_keeps_the_plain_headline() {
        let said = add_failed("bigTasty", false, &ClientError::Disconnected);
        assert!(said.starts_with(super::ADD_FAILED.get()), "{said}");
    }
}
