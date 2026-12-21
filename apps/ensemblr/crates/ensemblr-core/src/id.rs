//! Ids of Projects, Workspaces and Sessions. The daemon generates them (UUID v7);
//! this crate only holds, compares and spells them, so it needs no
//! randomness.

ensemblr_base::id! {
    /// Identifies a Project.
    #[derive(Default)]
    ProjectId
}

ensemblr_base::id! {
    /// Identifies a Workspace. Its archive ref, `refs/ensemblr/archived/<id>`,
    /// and its port are derived from it.
    WorkspaceId
}

ensemblr_base::id! {
    /// Identifies a Child worktree of a Workspace (ADR 0205). Unique across
    /// Workspaces, so a Session record and a request name it alone.
    WorktreeId
}

ensemblr_base::id! {
    /// Identifies a Session: Ensemblr's own id, which outlives any one
    /// Harness process. The Harness's id for the conversation is
    /// `ensemblr_base::SessionId`; for the fake, Claude Code and Pi it is
    /// the same UUID (phase 6 records Codex's own).
    SessionId
}

ensemblr_base::id! {
    /// The Harness's own id for a Session's conversation: what Claude Code
    /// takes as `--session-id` and `--resume`, Pi as `--session-id`, and
    /// Codex picks as its thread id (Concierge ADR 0087, 0089). The same
    /// UUID as `ensemblr_base::SessionId`, which the drivers take.
    HarnessSessionId
}

impl HarnessSessionId {
    /// The drivers' type for it.
    #[must_use]
    pub const fn to_base(self) -> ensemblr_base::SessionId {
        ensemblr_base::SessionId::from_uuid(self.uuid())
    }

    /// It, from the drivers' type.
    #[must_use]
    pub const fn of(id: ensemblr_base::SessionId) -> Self {
        Self::from_uuid(id.uuid())
    }
}

ensemblr_base::id! {
    /// Identifies an Environment: one daemon of one Channel on one Machine.
    /// Its daemon mints it (UUID v7) the first time it starts and keeps it
    /// in `<data>/environment-id` (ADR 0193).
    EnvironmentId
}

ensemblr_base::id! {
    /// Identifies a file the app is uploading to an Environment; the daemon
    /// mints it when the upload starts.
    UploadId
}

ensemblr_base::id! {
    /// Identifies one Move of one Workspace between two Environments. The
    /// source mints it (UUID v7) when it prepares the Move (ADR 0194).
    MoveId
}

ensemblr_base::id! {
    /// Identifies a loopback callback the app's own daemon holds for a
    /// sign-in another Environment runs.
    #[derive(Default)]
    CallbackId
}

ensemblr_base::id! {
    /// Identifies one run of a Project automation (ADR 0250). The daemon
    /// mints it (UUID v7) when the run is recorded.
    AutomationRunId
}

/// Serde as the hyphenated lowercase string, in events and on the wire
/// (phase 10's review ids use it too).
macro_rules! as_string {
    ($($name:ident),*) => {$(
        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <String as ::serde::Deserialize>::deserialize(deserializer)?
                    .parse()
                    .map_err(::serde::de::Error::custom)
            }
        }
    )*};
}

pub(crate) use as_string;

as_string!(
    ProjectId,
    WorkspaceId,
    WorktreeId,
    SessionId,
    HarnessSessionId,
    EnvironmentId,
    UploadId,
    MoveId,
    CallbackId,
    AutomationRunId
);

#[cfg(test)]
mod tests {
    use super::WorkspaceId;

    const SAMPLE: &str = "\"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e\"";

    #[test]
    fn an_id_is_written_as_its_string() {
        let id: WorkspaceId = serde_json::from_str(SAMPLE).unwrap();

        assert_eq!(serde_json::to_string(&id).unwrap(), SAMPLE);
    }

    #[test]
    fn a_string_that_is_not_an_id_is_refused() {
        assert!(serde_json::from_str::<WorkspaceId>("\"bach\"").is_err());
    }
}
