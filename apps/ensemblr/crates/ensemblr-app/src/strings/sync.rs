//! Phase 16's words (ADR 0115; Builder C's, from step 0): the commands'
//! labels, why one can't run, what each `sync` failure code says, and the
//! lease, the sync status, the Account sheet and the Collaborators sheet.

use ensemblr_client::{Busy, MachineView, SyncFailure, SyncStatus};

use crate::command::sync::{SyncCommand, SyncReason};

/// What a phase 16 command is called in every menu.
pub(crate) const fn label(id: SyncCommand) -> &'static str {
    match id {
        SyncCommand::MoveHere => "Move Here",
        SyncCommand::StopAndMoveHere => "Stop It and Move Here",
        SyncCommand::KeepItThere => "Keep It There",
        SyncCommand::InviteCollaborator => "Invite Collaborator…",
        SyncCommand::ShowOrphaned => "Show Orphaned Changes",
        SyncCommand::SyncNow => "Sync Now",
        SyncCommand::SignIn => "Sign In to Sync…",
        SyncCommand::SignOut => "Sign Out of Sync…",
        SyncCommand::MapOrCloneProject => "Map or Clone Project…",
    }
}

/// Why a phase 16 command can't run, as a menu's tooltip says it.
pub(crate) const fn reason(why: SyncReason) -> &'static str {
    match why {
        SyncReason::NotSignedIn => "This Machine isn't signed in to a Sync server.",
        SyncReason::SignedIn => "This Machine is signed in already.",
        SyncReason::HeldHere => "This Machine has the Workspace already.",
        SyncReason::NotAsking => "This Machine isn't waiting for the Workspace.",
    }
}

/// What a phase 16 request's failure says, in a toast or beside the
/// button that asked.
pub(crate) fn failure(failure: &SyncFailure) -> String {
    signing_in(failure).map_or_else(|| moving(failure), str::to_owned)
}

/// What a sign-in failure says; `None` for the others.
const fn signing_in(failure: &SyncFailure) -> Option<&'static str> {
    Some(match failure {
        SyncFailure::NotSignedIn => "This Machine isn't signed in to a Sync server.",
        SyncFailure::AlreadySignedIn => "This Machine is signed in already.",
        SyncFailure::InvalidServer { .. } => {
            "That isn't a Sync server's address. It starts with https://."
        }
        SyncFailure::ServerUnreachable => {
            "The Sync server doesn't answer. Check the address and the network."
        }
        SyncFailure::ServerTooOld => {
            "The Sync server is too old for Ensemblr. Update it to server-v0.2.0 or later."
        }
        SyncFailure::InvalidCode => "A code is six digits.",
        SyncFailure::CodeRefused => {
            "That code wasn't accepted. A code works once and expires; get a new one to try again."
        }
        SyncFailure::RecoveryKeyNeeded => "This Account exists, so it takes its Recovery key.",
        SyncFailure::RecoveryKeyWrong => "That Recovery key doesn't open this Account.",
        SyncFailure::OtherAccountsStream => {
            "This Machine's Workspaces went to another Account before. One Ensemblr syncs with one Account."
        }
        _ => return None,
    })
}

/// What a failure of the lease, a Project or a Collaborator says.
fn moving(failure: &SyncFailure) -> String {
    match failure {
        SyncFailure::UnsentChanges { count } => match count {
            1 => "One change hasn't reached the server yet.".to_owned(),
            count => format!("{count} changes haven't reached the server yet."),
        },
        SyncFailure::WorkspaceElsewhere { machine } => format!(
            "{} has this Workspace. Move it here first.",
            machine_name(machine)
        ),
        SyncFailure::ProjectNotHere { remote: Some(remote), .. } => {
            format!("This Machine has no clone of {remote}. Map or clone the Project first.")
        }
        SyncFailure::ProjectNotHere { remote: None, .. } => {
            "The Project has no remote, so it can't move to another Machine.".to_owned()
        }
        SyncFailure::ProjectNotReachable { remote } => {
            format!("{remote} can't be reached with this Machine's GitHub sign-in.")
        }
        SyncFailure::BundleTooLarge { size, limit } => format!(
            "The Workspace is {} and at most {} can move. Commit or remove large files first.",
            crate::strings::setup::bytes(*size),
            crate::strings::setup::bytes(*limit)
        ),
        SyncFailure::AccountFull => "The Account has no room left on the Sync server.".to_owned(),
        SyncFailure::BundleBaseMissing { .. } => {
            "A commit the Workspace needs isn't here or on origin. Push its base branch, then try again."
                .to_owned()
        }
        SyncFailure::BranchCheckedOutElsewhere { path } => format!(
            "The Workspace's branch is checked out at {}. Switch that folder to another branch.",
            path.display()
        ),
        SyncFailure::NotTheOwner => "Only the Workspace's owner can do that.".to_owned(),
        SyncFailure::AccountNotFound { email } => format!(
            "No Account on this Sync server is {}. They sign in once, then you can invite them.",
            email.as_str()
        ),
        SyncFailure::Unknown { .. } => "This Machine doesn't know that Workspace.".to_owned(),
        // `signing_in` words the rest.
        other => other.to_string(),
    }
}

/// A Machine as the lease names it: its name without the app, which a
/// lease's Machine always runs Ensemblr, and a Collaborator's address after
/// it.
pub(crate) fn machine_name(machine: &MachineView) -> String {
    let name = machine
        .name
        .strip_suffix(" (Ensemblr)")
        .unwrap_or(&machine.name);
    let name = if name.is_empty() {
        ANOTHER_MACHINE.to_owned()
    } else {
        name.to_owned()
    };
    match &machine.email {
        Some(email) => format!("{name} · {}", email.as_str()),
        None => name,
    }
}

/// What a holder that hasn't said its name is called.
pub(crate) const ANOTHER_MACHINE: &str = "another Machine";

/// A sidebar row's and a Board card's line while another Machine has the
/// Workspace.
pub(crate) fn working_on(machine: &str) -> String {
    format!("Working on {machine}")
}

/// The same line while this Machine waits for it.
pub(crate) fn waiting_for(machine: &str) -> String {
    format!("Waiting for {machine}")
}

/// The same line while the Workspace comes here.
pub(crate) const MOVING_HERE: &str = "Moving here…";

/// The same line while it goes to another Machine.
pub(crate) fn moving_to(machine: Option<&str>) -> String {
    machine.map_or_else(
        || "Moving…".to_owned(),
        |machine| format!("Moving to {machine}…"),
    )
}

/// The same line while no Machine has it.
pub(crate) const ON_NO_MACHINE: &str = "No Machine has it";

/// The header pill's words for each lease.
pub(crate) fn pill_on(machine: &str) -> String {
    format!("On {machine}")
}

/// The header pill while no Machine has the Workspace.
pub(crate) const PILL_FREE: &str = "Free";

/// The header pill while the Workspace comes here.
pub(crate) const PILL_MOVING: &str = "Moving…";

/// The header pill while this Machine waits.
pub(crate) const PILL_WAITING: &str = "Waiting";

/// The button that asks for the lease.
pub(crate) const MOVE_HERE: &str = "Move here";

/// The banner's button that asks the holder to stop first.
pub(crate) const STOP_AND_MOVE_HERE: &str = "Stop it and move here";

/// The banner's button that stops asking.
pub(crate) const KEEP_IT_THERE: &str = "Keep it there";

/// The composer's banner while another Machine has the Workspace.
pub(crate) fn banner_elsewhere(machine: &str) -> String {
    format!("{machine} has this Workspace")
}

/// What the banner adds under it.
pub(crate) const BANNER_ELSEWHERE_HINT: &str =
    "A message you send here waits until the Workspace moves here.";

/// The composer's banner while this Machine waits, with what keeps the
/// holder busy when it is known.
/// "brahms is busy: a turn and dev are running."
pub(crate) fn banner_waiting(machine: &str, busy: &[Busy]) -> String {
    let running: Vec<String> = busy
        .iter()
        .filter_map(|busy| match busy {
            Busy::Turn { .. } => Some("a turn".to_owned()),
            Busy::RunScript { name } => Some(name.clone()),
            Busy::Setup => Some("setup".to_owned()),
            Busy::Queued { .. } => None,
        })
        .collect();
    let queued: u32 = busy
        .iter()
        .map(|busy| match busy {
            Busy::Queued { count } => *count,
            _ => 0,
        })
        .sum();
    let running = match running.as_slice() {
        [] => None,
        [one] => Some(format!("{one} is running")),
        [rest @ .., last] => Some(format!("{} and {last} are running", rest.join(", "))),
    };
    let queued = match queued {
        0 => None,
        1 => Some("a message is queued".to_owned()),
        count => Some(format!("{count} messages are queued")),
    };
    match (running, queued) {
        (None, None) => format!("Waiting for {machine} to finish"),
        (Some(why), None) | (None, Some(why)) => format!("{machine} is busy: {why}."),
        (Some(running), Some(queued)) => format!("{machine} is busy: {running} and {queued}."),
    }
}

/// How many messages wait here for the lease.
pub(crate) fn parked(count: u32) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 message waits to be sent here".to_owned()),
        count => Some(format!("{count} messages wait to be sent here")),
    }
}

/// The composer's banner while the Workspace comes here.
pub(crate) fn banner_moving(machine: Option<&str>) -> String {
    machine.map_or_else(
        || "Bringing the Workspace here…".to_owned(),
        |machine| format!("Bringing the Workspace here from {machine}…"),
    )
}

/// The composer's banner while no Machine has the Workspace.
pub(crate) const BANNER_FREE: &str = "No Machine has this Workspace";

/// What the banner adds under it.
pub(crate) const BANNER_FREE_HINT: &str = "Move it here to carry on from its latest changes.";

/// The Orphaned-ref notice's words.
pub(crate) fn orphaned(count: usize, machine: &str) -> String {
    match count {
        1 => format!(
            "{machine} changed this Workspace after it moved. Those changes are kept on a private ref."
        ),
        count => format!("{count} sets of changes were kept after the Workspace moved."),
    }
}

/// The notice's button that lists the refs.
pub(crate) const SHOW_CHANGES: &str = "Show changes";

/// The notice's dismiss button.
pub(crate) const DISMISS: &str = "Dismiss";

/// The Orphaned refs dialog's title.
pub(crate) const ORPHANED_TITLE: &str = "Orphaned changes";

/// What the dialog says about them.
pub(crate) const ORPHANED_LINE: &str = "Each ref keeps what a Machine changed after the Workspace left it. Nothing overwrites them; compare one with the branch to take what you need.";

/// The dialog's row for one ref.
pub(crate) fn orphaned_from(machine: &str, ago: &str) -> String {
    format!("From {machine} · {ago}")
}

/// The command that shows a ref's changes.
pub(crate) fn orphaned_command(name: &str) -> String {
    format!("git diff HEAD {name}")
}

/// A button that copies a command.
pub(crate) const COPY: &str = "Copy";

/// Said once a command is copied.
pub(crate) const COPIED: &str = "Copied";

/// When the dialog has nothing to list.
pub(crate) const NO_ORPHANED: &str = "No changes were orphaned in this Workspace.";

/// A dialog's close button.
pub(crate) const DONE: &str = "Done";

/// A dialog's cancel button.
pub(crate) const CANCEL: &str = "Cancel";

/// How long ago `at` was, from `now`, in milliseconds since the epoch.
pub(crate) fn ago(at: i64, now: i64) -> String {
    let seconds = now.saturating_sub(at).max(0) / 1000;
    match seconds {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

/// The sidebar footer's label for `status`.
pub(crate) const fn status_label(status: SyncStatus) -> &'static str {
    match status {
        SyncStatus::SignedOut => "Not syncing",
        SyncStatus::Syncing => "Syncing",
        SyncStatus::Synced { .. } => "Synced",
        SyncStatus::Offline { .. } => "Offline",
        SyncStatus::ClockAhead => "Clock ahead",
        SyncStatus::ServerTooOld => "Server too old",
        SyncStatus::RestoredFromBackup => "Restored from backup",
        SyncStatus::SignedOutElsewhere => "Signed out",
    }
}

/// The footer popover's sentence for `status`.
pub(crate) fn status_detail(status: SyncStatus, now: i64) -> String {
    match status {
        SyncStatus::SignedOut => {
            "This Machine isn't signed in. Workspaces stay here until you sign in to a Sync server."
                .to_owned()
        }
        SyncStatus::Syncing => "Sending and receiving changes…".to_owned(),
        SyncStatus::Synced { at } => format!("Last synced {}.", ago(at, now)),
        SyncStatus::Offline { since } => format!(
            "The Sync server hasn't answered since {}. Work goes on here and syncs once it's back.",
            ago(since, now)
        ),
        SyncStatus::ClockAhead => {
            "This Machine's clock is ahead of the server's, so it sends nothing until the clock is set right. It still receives."
                .to_owned()
        }
        SyncStatus::ServerTooOld => {
            "The Sync server doesn't keep Concierge's and Ensemblr's changes apart. Update it to server-v0.2.0 or later."
                .to_owned()
        }
        SyncStatus::RestoredFromBackup => {
            "This Machine was restored from a backup and is behind what the server holds of it, so it sends nothing."
                .to_owned()
        }
        SyncStatus::SignedOutElsewhere => {
            "Another Machine signed this one out. Sign in again to sync.".to_owned()
        }
    }
}

/// The footer popover's list of Workspaces with no worktree here.
pub(crate) const ELSEWHERE_TITLE: &str = "On other Machines";

/// A remote Workspace's line in that list.
pub(crate) fn remote_line(project: &str, lease: &str) -> String {
    format!("{project} · {lease}")
}

/// The popover's Sync now.
pub(crate) const SYNC_NOW: &str = "Sync now";

/// The popover's way to the Account sheet.
pub(crate) const ACCOUNT: &str = "Account…";

/// The Settings nav's row for the Account sheet.
pub(crate) const NAV_ACCOUNT: &str = "Account";

/// The Account sheet's title.
pub(crate) const ACCOUNT_TITLE: &str = "Sync Account";

/// What the sign-in step says.
pub(crate) const SIGN_IN_LINE: &str = "Ensemblr and Concierge share one Sync server and one Account. Sign in to carry Workspaces between your Machines; a code goes to your email.";

/// The server field's label.
pub(crate) const SERVER: &str = "Sync server";

/// The server field's placeholder.
pub(crate) const SERVER_PLACEHOLDER: &str = "https://sync.example.com";

/// The email field's label.
pub(crate) const EMAIL: &str = "Email";

/// The email field's placeholder.
pub(crate) const EMAIL_PLACEHOLDER: &str = "you@example.com";

/// The invite field's placeholder: someone else's address.
pub(crate) const INVITE_PLACEHOLDER: &str = "Their email, such as grace@example.com";

/// The sign-in step's button.
pub(crate) const SEND_CODE: &str = "Send code";

/// What the code step says.
pub(crate) fn code_line(email: &str) -> String {
    format!("Enter the six-digit code sent to {email}.")
}

/// The code field's label.
pub(crate) const CODE: &str = "Code";

/// The code field's placeholder.
pub(crate) const CODE_PLACEHOLDER: &str = "123456";

/// The Recovery key field's label.
pub(crate) const RECOVERY_KEY: &str = "Recovery key";

/// What the Recovery key field says, for an Account that exists.
pub(crate) const RECOVERY_KEY_LINE: &str =
    "This Account exists. Its Recovery key lets this Machine read it.";

/// The Recovery key field's placeholder.
pub(crate) const RECOVERY_KEY_PLACEHOLDER: &str = "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX";

/// The code step's way back, to ask for another code.
pub(crate) const NEW_CODE: &str = "Get a new code";

/// The code step's button.
pub(crate) const SIGN_IN_BUTTON: &str = "Sign in";

/// The Recovery key step's title.
pub(crate) const KEY_TITLE: &str = "Your Recovery key";

/// What the Recovery key step says.
pub(crate) const KEY_LINE: &str = "Write it down and keep it somewhere safe. Another Machine needs it, with the mailed code, to read this Account. If every Machine and this key are lost, nobody can read what the Account holds. Ensemblr doesn't show it again.";

/// The Recovery key step's button.
pub(crate) const KEPT_IT: &str = "I've kept it";

/// The signed-in sheet's group of facts.
pub(crate) const SIGNED_IN_AS: &str = "Signed in as";

/// The signed-in sheet's server fact.
pub(crate) const ON_SERVER: &str = "Server";

/// The signed-in sheet's key fact.
pub(crate) const KEY_FINGERPRINT: &str = "Key";

/// The Machines group's title.
pub(crate) const MACHINES: &str = "Machines";

/// What the Machines group says.
pub(crate) const MACHINES_LINE: &str = "Every Machine signed in to this Account, of both apps.";

/// The mark beside this Machine in the list.
pub(crate) const THIS_MACHINE: &str = "This Machine";

/// Which app a Machine runs.
pub(crate) const fn app(app: ensemblr_client::MachineApp) -> &'static str {
    match app {
        ensemblr_client::MachineApp::Concierge => "Concierge",
        ensemblr_client::MachineApp::Ensemblr => "Ensemblr",
    }
}

/// The signed-in sheet's sign-out button.
pub(crate) const SIGN_OUT: &str = "Sign out…";

/// The sign-out confirmation's title.
pub(crate) const SIGN_OUT_TITLE: &str = "Sign out of sync?";

/// What signing out does.
pub(crate) const SIGN_OUT_LINE: &str =
    "Workspaces stay on this Machine. Other Machines keep what already reached the server.";

/// What signing out the Account's last Machine does.
pub(crate) const LAST_MACHINE_LINE: &str = "This is the Account's last Machine, of either app. Signing out deletes the Account and everything the server holds for it.";

/// The confirmation's button.
pub(crate) const SIGN_OUT_CONFIRM: &str = "Sign out";

/// The confirmation's button once changes are known not to have gone up.
pub(crate) const SIGN_OUT_ANYWAY: &str = "Sign out anyway";

/// The Collaborators sheet's title.
pub(crate) const COLLABORATORS_TITLE: &str = "Collaborators";

/// What the Collaborators sheet says.
pub(crate) const COLLABORATORS_LINE: &str = "Invite another Account on this Sync server. Their turns run on their own Machines with their own sign-ins, start in Approval required, and share this Workspace's lease.";

/// The invite button.
pub(crate) const INVITE: &str = "Invite";

/// The remove button.
pub(crate) const REMOVE: &str = "Remove";

/// The pill on a removed Collaborator.
pub(crate) const REMOVED: &str = "Removed";

/// The pill on a Collaborator whose key changed.
pub(crate) const KEY_CHANGED: &str = "Key changed";

/// What a changed key means.
pub(crate) const KEY_CHANGED_LINE: &str = "Their key differs from the one this Machine first saw. Check it with them before sharing more.";

/// When nobody is invited yet.
pub(crate) const NO_COLLABORATORS: &str = "Nobody else is invited to this Workspace yet.";

/// The map-or-clone dialog's title.
pub(crate) const MAP_TITLE: &str = "Projects from other Machines";

/// What it says.
pub(crate) const MAP_LINE: &str = "A Workspace moves here into a clone of its Project. Use a clone you have, or clone it from its remote into the root.";

/// Its button that clones.
pub(crate) const CLONE_HERE: &str = "Clone here";

/// Its button that maps.
pub(crate) const MAP_TO_FOLDER: &str = "Use a folder…";

/// When there is nothing to map.
pub(crate) const NOTHING_TO_MAP: &str = "Every Project another Machine opened is on this Machine.";

/// Said once a Project is here.
pub(crate) const PROJECT_HERE: &str = "The Project is on this Machine now.";

/// Said once a Workspace was asked for.
pub(crate) const ASKED: &str =
    "Asked for the Workspace. It moves here once the other Machine is free.";

/// Said once a round ran.
pub(crate) const SYNCED: &str = "Synced.";

/// Said once signed out.
pub(crate) const SIGNED_OUT: &str = "Signed out of sync.";

/// Said once the Account was deleted with its last Machine.
pub(crate) const ACCOUNT_DELETED: &str =
    "Signed out. The Account was deleted with its last Machine.";

/// The question before removing a Collaborator.
pub(crate) fn remove_collaborator(email: &str) -> String {
    format!("Remove {email}?")
}

pub(crate) const REMOVE_COLLABORATOR_LINE: &str =
    "They lose access to the Workspaces you share. Invite them again to give it back.";

#[cfg(test)]
mod tests {
    use ensemblr_client::{Busy, MachineApp, MachineView, SyncFailure};

    use super::{banner_waiting, failure, machine_name};

    #[test]
    fn every_sync_failure_says_something_and_a_size_reads_as_a_size() {
        let machine = MachineView {
            id: "00000000-0000-0000-0000-000000000002".parse().unwrap(),
            name: "brahms (Ensemblr)".to_owned(),
            app: MachineApp::Ensemblr,
            email: Some(ensemblr_core::EmailAddress::parse("grace@example.com").unwrap()),
        };
        assert_eq!(machine_name(&machine), "brahms · grace@example.com");
        let said = failure(&SyncFailure::WorkspaceElsewhere { machine });
        assert!(said.starts_with("brahms · grace@example.com has"), "{said}");
        assert_eq!(
            banner_waiting(
                "brahms",
                &[
                    Busy::RunScript {
                        name: "dev".to_owned()
                    },
                    Busy::Setup
                ]
            ),
            "brahms is busy: dev and setup are running."
        );
        assert_eq!(
            banner_waiting(
                "brahms",
                &[
                    Busy::RunScript {
                        name: "dev".to_owned()
                    },
                    Busy::Queued { count: 2 },
                ]
            ),
            "brahms is busy: dev is running and 2 messages are queued."
        );
    }
}
