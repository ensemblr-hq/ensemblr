//! Open in for a Workspace on another Environment (phase 19 §9): which
//! editors can open a folder there through their own SSH mode, and what to
//! send. Shown when the app has the SSH details of that Environment, or a
//! name or address of its Fleet member to give `ssh`, and this computer has
//! an editor that can use them (ADR 0190).

use ensemblr_client::SshTarget;
use ensemblr_client::settings::{OpenTarget, RemoteFolder};
use ensemblr_core::fleet::FleetMember;

/// Where a Workspace is, as far as Open in cares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Remote {
    /// On this computer.
    Own,
    /// On another one the app reaches over SSH.
    Ssh(SshTarget),
    /// On another one, with no SSH details to give an editor.
    NoSsh,
}

/// What Open in does for a Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Opens the folder on this computer, as before.
    Local,
    /// Opens it over SSH, with these details.
    Remote(SshTarget),
    /// Nothing to offer: the button and its menu are hidden.
    Hidden,
}

/// VS Code and Cursor have no port form; Zed does (§9).
fn takes_port(target: &OpenTarget) -> bool {
    target.id.to_lowercase().contains("zed")
}

/// The targets that can open a folder on `ssh`'s computer: those with an SSH
/// mode, and with a non-default port only the ones that can say it.
pub(crate) fn remote_targets(targets: &[OpenTarget], ssh: &SshTarget) -> Vec<OpenTarget> {
    targets
        .iter()
        .filter(|target| target.ssh && (ssh.port.is_none() || takes_port(target)))
        .cloned()
        .collect()
}

/// What Open in does for a Workspace that is `remote`, given this computer's
/// `targets`.
pub(crate) fn mode(remote: Remote, targets: &[OpenTarget]) -> Mode {
    match remote {
        Remote::Own => Mode::Local,
        Remote::NoSsh => Mode::Hidden,
        Remote::Ssh(ssh) if remote_targets(targets, &ssh).is_empty() => Mode::Hidden,
        Remote::Ssh(ssh) => Mode::Remote(ssh),
    }
}

/// An `ssh` host for a Fleet member the app has no login for, as when the
/// app learned it from the Fleet's list: a hostname the user gave it, else
/// the first IPv4 address it reported, with `ssh`'s own user, port and key.
/// `None` when it reported neither.
pub(crate) fn fleet_ssh(member: &FleetMember) -> Option<SshTarget> {
    let host = member.hostnames.first().cloned().or_else(|| {
        member
            .addresses
            .iter()
            .find(|address| address.is_ipv4())
            .map(ToString::to_string)
    })?;
    Some(SshTarget {
        host,
        user: None,
        port: None,
        identity: None,
    })
}

/// The folder at `path` on `ssh`'s computer.
pub(crate) fn folder(ssh: &SshTarget, path: &str) -> RemoteFolder {
    RemoteFolder {
        host: ssh.host.clone(),
        user: ssh.user.clone(),
        port: ssh.port,
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::desktop_entry::TargetKind;

    use super::*;

    fn target(id: &str, ssh: bool) -> OpenTarget {
        OpenTarget {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: TargetKind::Editor,
            icon: None,
            ssh,
        }
    }

    fn ssh(port: Option<u16>) -> SshTarget {
        SshTarget {
            host: "build".to_owned(),
            user: Some("me".to_owned()),
            port,
            identity: None,
        }
    }

    fn here() -> Vec<OpenTarget> {
        vec![
            target("code.desktop", true),
            target("cursor.desktop", true),
            target("dev.zed.Zed.desktop", true),
            target("org.gnome.Nautilus.desktop", false),
        ]
    }

    fn member(addresses: &[&str], hostnames: &[&str]) -> FleetMember {
        FleetMember {
            key: ensemblr_core::fleet::MachineKey([1; 32]),
            environment: ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1)),
            name: "BigMac".to_owned(),
            added_by: ensemblr_core::fleet::MachineKey([1; 32]),
            revision: 1,
            addresses: addresses.iter().map(|a| a.parse().unwrap()).collect(),
            hostnames: hostnames.iter().map(|&h| h.to_owned()).collect(),
            port: 7790,
        }
    }

    #[test]
    fn a_fleet_member_with_no_login_opens_by_its_hostname_else_its_ipv4_address() {
        let named = fleet_ssh(&member(&["192.168.1.5"], &["bigmac.lan"])).unwrap();
        assert_eq!(
            (named.host.as_str(), named.user, named.port),
            ("bigmac.lan", None, None)
        );
        let bare = fleet_ssh(&member(&["fd00::5", "192.168.1.5"], &[])).unwrap();
        assert_eq!(bare.host, "192.168.1.5");
        assert_eq!(fleet_ssh(&member(&["fd00::5"], &[])), None);
    }

    #[test]
    fn a_workspace_here_opens_as_always() {
        assert_eq!(mode(Remote::Own, &here()), Mode::Local);
    }

    #[test]
    fn a_workspace_with_no_ssh_details_hides_open_in() {
        assert_eq!(mode(Remote::NoSsh, &here()), Mode::Hidden);
    }

    #[test]
    fn with_no_editor_that_can_use_ssh_it_is_hidden_too() {
        let none = vec![target("org.gnome.Nautilus.desktop", false)];
        assert_eq!(mode(Remote::Ssh(ssh(None)), &none), Mode::Hidden);
    }

    #[test]
    fn a_remote_workspace_lists_only_editors_with_an_ssh_mode() {
        let shown: Vec<String> = remote_targets(&here(), &ssh(None))
            .into_iter()
            .map(|target| target.id)
            .collect();
        assert_eq!(
            shown,
            ["code.desktop", "cursor.desktop", "dev.zed.Zed.desktop"]
        );
    }

    #[test]
    fn a_port_other_than_the_default_leaves_only_zed() {
        let shown: Vec<String> = remote_targets(&here(), &ssh(Some(2222)))
            .into_iter()
            .map(|target| target.id)
            .collect();
        assert_eq!(shown, ["dev.zed.Zed.desktop"]);
    }

    #[test]
    fn the_folder_carries_the_login_and_the_path_there() {
        let folder = folder(&ssh(Some(2222)), "/home/me/code/app");
        assert_eq!(folder.host, "build");
        assert_eq!(folder.user.as_deref(), Some("me"));
        assert_eq!(folder.port, Some(2222));
        assert_eq!(folder.path, "/home/me/code/app");
    }
}
