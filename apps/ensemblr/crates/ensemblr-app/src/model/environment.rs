//! Environments in the app's model (phase 19, ADR 0189, 0193): the id of
//! one qualified by the Environment that holds it, how the app reaches an
//! Environment, and the app's own list of them.

use ensemblr_client::{FleetMember, SshTarget};
use ensemblr_core::{EnvironmentId, ProjectId, SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

/// An id qualified by the Environment that holds it.
///
/// Ids are UUID v7, so two Environments never make the same one by chance;
/// the qualifier is for routing: which connection gets the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct At<T> {
    /// The Environment that holds it.
    pub env: EnvironmentId,
    /// The id there.
    pub id: T,
}

impl<T> At<T> {
    /// `id` in `env`.
    pub(crate) const fn new(env: EnvironmentId, id: T) -> Self {
        Self { env, id }
    }
}

/// A Workspace in an Environment.
pub(crate) type WsKey = At<WorkspaceId>;
/// A Session in an Environment.
#[expect(dead_code, reason = "keys the Chat tabs once they are qualified")]
pub(crate) type SessionKey = At<SessionId>;
/// A Project in an Environment.
pub(crate) type ProjectAt = At<ProjectId>;

/// Stands in for the own Environment's id until its daemon has said it: no
/// real daemon starts with a nil id (they mint UUID v7), and nothing is
/// keyed before the first answer except fixtures.
pub(crate) const UNKNOWN: EnvironmentId = EnvironmentId::from_uuid(uuid::Uuid::nil());

/// How the app reaches one Environment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Reach {
    /// The daemon on this Machine, started when none answers.
    #[default]
    Own,
    /// Another Machine's, through `ssh`, with the remote command when the
    /// default script isn't wanted.
    Ssh(SshTarget, Option<String>),
    /// A member of the Fleet, through the own Environment's tunnel
    /// (ADR 0195), with `ssh` as the second choice when the entry has one.
    Fleet {
        /// Who, and where it listens.
        member: Box<FleetMember>,
        /// The `ssh` login and remote command to fall back on.
        ssh: Option<(SshTarget, Option<String>)>,
    },
    /// Left the Fleet and had no `ssh` login: nothing reaches it.
    Removed,
}

impl Reach {
    /// The `ssh` login of this route, when it has one.
    pub(crate) fn ssh_target(&self) -> Option<&SshTarget> {
        match self {
            Self::Ssh(target, _) => Some(target),
            Self::Fleet { ssh, .. } => ssh.as_ref().map(|(target, _)| target),
            Self::Own | Self::Removed => None,
        }
    }

    /// The Fleet member this route names, when it has one.
    pub(crate) fn member(&self) -> Option<&FleetMember> {
        match self {
            Self::Fleet { member, .. } => Some(member),
            _ => None,
        }
    }
}

/// One Environment in the app's list, as `environments.json` keeps it
/// (ADR 0190, 0195).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedEnvironment {
    /// Its id, as its daemon last said it.
    pub id: EnvironmentId,
    /// Its Machine's name when it last answered: what the greyed row says
    /// while it can't be reached.
    pub name: String,
    /// Where to log in, when it is reached over `ssh`.
    #[serde(default)]
    pub ssh: Option<SshTarget>,
    /// The remote command, when the default script isn't wanted.
    #[serde(default)]
    pub command: Option<String>,
    /// Its entry in the Fleet, when it is a member.
    #[serde(default)]
    pub fleet: Option<FleetMember>,
}

impl SavedEnvironment {
    /// An entry reached over `ssh` only.
    pub(crate) fn over_ssh(
        id: EnvironmentId,
        name: String,
        ssh: SshTarget,
        command: Option<String>,
    ) -> Self {
        Self {
            id,
            name,
            ssh: Some(ssh),
            command,
            fleet: None,
        }
    }

    /// How the app reaches it.
    pub(crate) fn reach(&self) -> Reach {
        let ssh = self
            .ssh
            .clone()
            .map(|target| (target, self.command.clone()));
        match (&self.fleet, ssh) {
            (Some(member), ssh) => Reach::Fleet {
                member: Box::new(member.clone()),
                ssh,
            },
            (None, Some((target, command))) => Reach::Ssh(target, command),
            (None, None) => Reach::Removed,
        }
    }
}
