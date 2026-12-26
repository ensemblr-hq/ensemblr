//! Writing a Project's settings through a [`Client`]: the blocks of a
//! Workspace's `.ensemblr/settings.toml`, and the Personal settings.

use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::{Infisical, Scripts};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::Request;

use crate::client::{Changed, Client};
use crate::error::ClientError;

impl Client {
    /// Writes `[scripts]` into the live Workspace's
    /// `.ensemblr/settings.toml`, keeping every other byte.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_scripts(
        &self,
        workspace: WorkspaceId,
        scripts: Scripts,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::WriteScripts { workspace, scripts })
            .await
    }

    /// Writes `[infisical]` into the live Workspace's
    /// `.ensemblr/settings.toml`, or removes it with `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_infisical(
        &self,
        workspace: WorkspaceId,
        infisical: Option<Infisical>,
    ) -> Result<Changed, ClientError> {
        let request = Request::WriteInfisical {
            workspace,
            infisical,
        };
        self.changed(request).await
    }

    /// Writes the pickup blocks and scope lists `next` into the live
    /// Workspace's `.ensemblr/settings.toml`, keeping every other byte. `was`
    /// is what the file held when the user started.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_pickup(
        &self,
        workspace: WorkspaceId,
        was: PickupSettings,
        next: PickupSettings,
    ) -> Result<Changed, ClientError> {
        let request = Request::WritePickup {
            workspace,
            was,
            next,
        };
        self.changed(request).await
    }

    /// Sets or clears one of the user's personal overrides for a Project,
    /// kept on this Machine only.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_personal_setting(
        &self,
        project: ProjectId,
        setting: PersonalSetting,
    ) -> Result<(), ClientError> {
        self.done(Request::SetPersonalSetting { project, setting })
            .await
    }
}
