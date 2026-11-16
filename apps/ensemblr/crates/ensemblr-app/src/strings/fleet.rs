//! The Fleet's words (phase 19, part D6): the Settings section, "Add to My
//! Fleet", Remove and what a Fleet route says when it fails.

use ensemblr_client::{ClientError, Failure, FleetFailure, TunnelFailure};

pub(crate) const SECTION_TITLE: &str = "Fleet";
pub(crate) const SECTION_NOTE: &str = "Machines in your Fleet reach each other's Environments without logging in. Each Machine keeps its own key; nothing leaves it.";

pub(crate) const THIS_TITLE: &str = "This Machine";
pub(crate) const NOT_JOINED: &str = "Not in a Fleet";
pub(crate) const NOT_JOINED_BODY: &str = "Join from an Environment you reach over SSH with Add to My Fleet. Both Machines get a key and learn each other's addresses.";
pub(crate) const IN_FLEET: &str = "In the Fleet";
pub(crate) const FINGERPRINT: &str = "Fingerprint";

pub(crate) const LISTEN_TITLE: &str = "Listening";
pub(crate) const LISTEN_ALL: &str = "Every interface";
pub(crate) const LISTEN_CHOSEN: &str = "Chosen addresses";
pub(crate) const LISTEN_OFF: &str = "Off";
pub(crate) const LISTEN_ALL_NOTE: &str =
    "Any Machine in the Fleet can connect, on any network this Machine is on.";
pub(crate) const LISTEN_CHOSEN_NOTE: &str = "Only these addresses accept Fleet connections.";
pub(crate) const LISTEN_OFF_NOTE: &str =
    "Nothing connects here. This Machine can still reach the others.";
pub(crate) const LISTEN_NONE_CHOSEN: &str =
    "No addresses yet. Pick at least one, or nothing listens.";
pub(crate) const LISTENING_ON: &str = "Listening on";
/// The disclosure that holds the port and the hostnames.
pub(crate) const REACH_TITLE: &str = "Port and hostnames";
pub(crate) const PORT: &str = "Port";

/// The port field while it is empty: the Channel picks one.
pub(crate) const PORT_PLACEHOLDER: &str = "Default";

pub(crate) const HOSTNAMES_TITLE: &str = "Hostnames";
pub(crate) const HOSTNAMES_NOTE: &str =
    "Names other Machines can try when an address changes, such as a name from DNS or a tailnet.";
pub(crate) const HOSTNAME_PLACEHOLDER: &str = "mac-studio.tailnet.ts.net";
pub(crate) const HOSTNAME_ADD: &str = "Add";
pub(crate) const HOSTNAME_REMOVE_TIP: &str = "Remove this hostname";
pub(crate) const HOSTNAMES_NONE: &str = "No hostnames added.";

pub(crate) const MEMBERS_TITLE: &str = "Members";
pub(crate) const MEMBERS_NONE: &str = "No other Machines yet.";
pub(crate) const MEMBER_YOU: &str = "This Machine";
pub(crate) const MEMBER_REACHABLE: &str = "Reachable";
pub(crate) const MEMBER_UNREACHABLE: &str = "Not reachable";
pub(crate) const MEMBER_CHECKING: &str = "Checking";
pub(crate) const ADDED_BY: &str = "Added by";
/// A member's ⋯ button: its tooltip.
pub(crate) const MORE: &str = "More actions";

pub(crate) const ADD_TO_FLEET: &str = "Add to My Fleet";
pub(crate) const ADD_MAC_NOTE: &str = "The first time, macOS asks whether to allow incoming connections. Allow it, or the other Machines can't reach this one.";
pub(crate) const ADDING: &str = "Adding";
pub(crate) const ADD_TIP: &str =
    "Both Machines join the Fleet, and each learns how to reach the other.";
pub(crate) const ADD_FAILED: &str = "Couldn't add it to the Fleet.";

/// Why "Add to My Fleet" failed. A keyring that can't keep `machine`'s key,
/// as on a computer reached over SSH with nobody signed in, has a way out
/// (ADR 0191): the encrypted file store. This computer's is chosen in
/// Integrations (`here`); Settings can't edit another's, whose CLI can.
pub(crate) fn add_failed(machine: &str, here: bool, error: &ClientError) -> String {
    if !matches!(
        error,
        ClientError::Daemon(Failure::Fleet(FleetFailure::Keyring { .. }))
    ) {
        return format!("{ADD_FAILED} {}", super::failures::of(error));
    }
    if here {
        format!(
            "{machine} has no keyring that can keep its Fleet key. Open Settings, \
             Integrations and choose {}, then add it again.",
            super::integrations::secrets::ACCEPT_WEAK
        )
    } else {
        format!(
            "{machine} has no keyring that can keep its Fleet key. On {machine}, run \
             `ensemblr secrets use-file-store`, then add it again."
        )
    }
}
pub(crate) const REMOVED_FROM_FLEET: &str = "Removed from the Fleet";
pub(crate) const NOT_ADMITTED: &str = "Not in this Fleet any more";
pub(crate) const REMOVE_FAILED: &str = "Couldn't remove it from the Fleet. Try again.";
pub(crate) const SAVE_FAILED: &str = "Couldn't save that. Try again.";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const REMOVE_OK: &str = "Remove from Fleet";

pub(crate) const MENU_ADD: &str = "Add to My Fleet";
pub(crate) const MENU_REMOVE: &str = "Remove from Fleet…";
pub(crate) const MENU_SETTINGS: &str = "Fleet…";

pub(crate) const ROUTE_FLEET: &str = "Through your Fleet";

/// The route line of an entry with both routes.
pub(crate) fn route_fleet_or_ssh(ssh: &str) -> String {
    format!("Through your Fleet, or {ssh}")
}

/// The dialog's title.
pub(crate) fn remove_title(name: &str) -> String {
    format!("Remove {name} from the Fleet?")
}

/// The dialog's body: what removing means, and whom it takes along.
pub(crate) fn remove_body(name: &str, added: &[String]) -> String {
    let base = format!("{name} can't reach any Environment here again until it joins anew.");
    if added.is_empty() {
        return base;
    }
    format!(
        "{base} It added {}. They stay, and the Fleet still counts them.",
        added.join(", ")
    )
}

/// Why a Fleet route failed, in a sentence.
pub(crate) fn tunnel_failure(failure: &TunnelFailure, name: &str) -> String {
    match failure {
        TunnelFailure::NotJoined => "This Machine isn't in a Fleet yet.".to_owned(),
        TunnelFailure::Unreachable { tried } => {
            format!("Nothing answered for {name} at {}.", tried.join(", "))
        }
        TunnelFailure::NotAdmitted => NOT_ADMITTED.to_owned(),
        TunnelFailure::FleetVersion { ours, theirs } => {
            let older = if theirs < ours { name } else { "this Machine" };
            format!("{older} needs an update: it speaks Fleet version {theirs}, this side {ours}.")
        }
        TunnelFailure::Timeout => format!("{name} took too long to answer."),
    }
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
        assert!(said.starts_with(super::ADD_FAILED), "{said}");
    }
}
