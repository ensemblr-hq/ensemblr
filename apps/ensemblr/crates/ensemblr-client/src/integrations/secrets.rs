//! Builder A's [`crate::Client`] methods: accepting the weaker file store,
//! the Machine Identities and Secrets links, and Secret rows. A secret's
//! value goes down as a [`SecretValue`] and no answer carries one.

use ensemblr_core::integrations::{InfisicalAccountId, SecretScope};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{
    InfisicalAccountInfo, InfisicalLinkStatus, InfisicalNarrowed, InfisicalProject,
    IntegrationsInfo, IntegrationsRequest, IntegrationsResponse, SecretRow, SecretValue,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// The keyring and every account on this Machine.
    ///
    /// # Errors
    ///
    /// As every request.
    pub async fn integrations_info(&self) -> Result<IntegrationsInfo, ClientError> {
        info(self.integrations(IntegrationsRequest::Overview).await?)
    }

    /// The Machine Identities on this Machine.
    ///
    /// # Errors
    ///
    /// As every request.
    pub async fn infisical_accounts(&self) -> Result<Vec<InfisicalAccountInfo>, ClientError> {
        Ok(info(self.integrations(IntegrationsRequest::Overview).await?)?.infisical)
    }

    /// Keeps secrets in the weaker file store from now on, as the user
    /// accepted → the info.
    ///
    /// # Errors
    ///
    /// `keyring_unavailable` when even that store can't be opened.
    pub async fn accept_weak_secret_store(&self) -> Result<IntegrationsInfo, ClientError> {
        info(
            self.integrations(IntegrationsRequest::AcceptWeakSecretStore)
                .await?,
        )
    }

    /// Adds a Machine Identity, which logs in first → the info.
    ///
    /// # Errors
    ///
    /// `infisical_insecure_url`, `infisical_auth_failed`,
    /// `infisical_unreachable`, `keyring_unavailable`.
    pub async fn add_infisical_account(
        &self,
        label: Option<String>,
        site_url: String,
        client_id: String,
        client_secret: SecretValue,
    ) -> Result<IntegrationsInfo, ClientError> {
        info(
            self.integrations(IntegrationsRequest::InfisicalAddAccount {
                label,
                site_url,
                client_id,
                client_secret,
            })
            .await?,
        )
    }

    /// Logs the Machine Identity in again → the info, with how it went.
    ///
    /// # Errors
    ///
    /// `unknown_infisical_account`.
    pub async fn check_infisical_account(
        &self,
        account: InfisicalAccountId,
    ) -> Result<IntegrationsInfo, ClientError> {
        info(
            self.integrations(IntegrationsRequest::InfisicalCheckAccount { account })
                .await?,
        )
    }

    /// Forgets the Machine Identity, its client secret and its fallbacks →
    /// the info.
    ///
    /// # Errors
    ///
    /// `unknown_infisical_account`.
    pub async fn remove_infisical_account(
        &self,
        account: InfisicalAccountId,
    ) -> Result<IntegrationsInfo, ClientError> {
        info(
            self.integrations(IntegrationsRequest::InfisicalRemoveAccount { account })
                .await?,
        )
    }

    /// Every project every Machine Identity reaches, and the ones that
    /// couldn't list theirs.
    ///
    /// # Errors
    ///
    /// As every request.
    pub async fn infisical_projects(
        &self,
    ) -> Result<(Vec<InfisicalProject>, Vec<InfisicalNarrowed>), ClientError> {
        match self
            .integrations(IntegrationsRequest::InfisicalProjects)
            .await?
        {
            IntegrationsResponse::InfisicalProjects { projects, narrowed } => {
                Ok((projects, narrowed))
            }
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The Workspace's Secrets link, where it comes from, which account
    /// resolves it and the names it resolved last.
    ///
    /// # Errors
    ///
    /// `unknown_workspace`.
    pub async fn infisical_link(
        &self,
        workspace: WorkspaceId,
    ) -> Result<InfisicalLinkStatus, ClientError> {
        match self
            .integrations(IntegrationsRequest::InfisicalLinkStatus { workspace })
            .await?
        {
            IntegrationsResponse::InfisicalLink { status } => Ok(*status),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Resolves the Project's link with `account`, on this Machine.
    ///
    /// # Errors
    ///
    /// `unknown_project`, `unknown_infisical_account`.
    pub async fn choose_infisical_account(
        &self,
        project: ProjectId,
        account: InfisicalAccountId,
    ) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::ChooseInfisicalAccount { project, account })
            .await
    }

    /// Stops using the Project's detected `.infisical.json` on this
    /// Machine.
    ///
    /// # Errors
    ///
    /// `unknown_project`.
    pub async fn dismiss_detected_infisical(&self, project: ProjectId) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::DismissDetectedInfisical { project })
            .await
    }

    /// `scope`'s Secret rows, without values.
    ///
    /// # Errors
    ///
    /// As every request.
    pub async fn secret_rows(&self, scope: SecretScope) -> Result<Vec<SecretRow>, ClientError> {
        rows(
            self.integrations(IntegrationsRequest::ListSecretRows { scope })
                .await?,
        )
    }

    /// Sets the Secret row `name` of `scope` to `value` → its scope's rows.
    /// `only_here` keeps the row on this Machine or shares it; `None` leaves a
    /// row as it is and shares a new one.
    ///
    /// # Errors
    ///
    /// `invalid_env_name`, `keyring_unavailable`, `unknown_project`,
    /// `unknown_workspace`.
    pub async fn set_secret_row(
        &self,
        scope: SecretScope,
        name: String,
        value: SecretValue,
        only_here: Option<bool>,
    ) -> Result<Vec<SecretRow>, ClientError> {
        rows(
            self.integrations(IntegrationsRequest::SetSecretRow {
                scope,
                name,
                value,
                only_here,
            })
            .await?,
        )
    }

    /// Marks the Secret row `name` of `scope` "Only on this Machine", or
    /// shares it, as `only_here` says → its scope's rows.
    ///
    /// # Errors
    ///
    /// `keyring_unavailable`, `unknown_project`, `unknown_workspace`.
    pub async fn share_secret_row(
        &self,
        scope: SecretScope,
        name: String,
        only_here: bool,
    ) -> Result<Vec<SecretRow>, ClientError> {
        rows(
            self.integrations(IntegrationsRequest::ShareSecretRow {
                scope,
                name,
                only_here,
            })
            .await?,
        )
    }

    /// Removes the Secret row `name` of `scope` → its scope's rows.
    ///
    /// # Errors
    ///
    /// `keyring_unavailable`.
    pub async fn delete_secret_row(
        &self,
        scope: SecretScope,
        name: String,
    ) -> Result<Vec<SecretRow>, ClientError> {
        rows(
            self.integrations(IntegrationsRequest::DeleteSecretRow { scope, name })
                .await?,
        )
    }
}

fn info(response: IntegrationsResponse) -> Result<IntegrationsInfo, ClientError> {
    match response {
        IntegrationsResponse::Info { info } => Ok(info),
        _ => Err(ClientError::Unexpected),
    }
}

fn rows(response: IntegrationsResponse) -> Result<Vec<SecretRow>, ClientError> {
    match response {
        IntegrationsResponse::SecretRows { rows } => Ok(rows),
        _ => Err(ClientError::Unexpected),
    }
}
