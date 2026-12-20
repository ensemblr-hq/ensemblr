//! Kaneo connect, browser sign-in and relay requests.
use super::SignIn;
use crate::{client::Client, error::ClientError};
use ensemblr_core::{
    CallbackId,
    integrations::{KaneoAccountId, SignInId},
};
use ensemblr_protocol::{
    IntegrationsInfo, IntegrationsRequest, IntegrationsResponse, KaneoAccountInfo,
    KaneoCredentialKind, KaneoRelay, SecretValue, SignInExport,
};

impl Client {
    /// Resolves `link` within `account`, returning the issue's opaque id.
    /// # Errors
    /// Returns connection failures or refusals for unknown organizations and mismatched links.
    pub async fn resolve_kaneo_link(
        &self,
        account: KaneoAccountId,
        link: String,
    ) -> Result<ensemblr_core::integrations::KaneoIssueId, ClientError> {
        match self
            .integrations(IntegrationsRequest::ResolveKaneoLink { account, link })
            .await?
        {
            IntegrationsResponse::KaneoIssueResolved { issue } => Ok(issue),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Connects `key` to `address` and optional `api_address`, returning its account.
    /// # Errors
    /// Returns a connection, validation or daemon refusal error.
    pub async fn kaneo_connect(
        &self,
        address: String,
        api_address: Option<String>,
        key: SecretValue,
    ) -> Result<KaneoAccountInfo, ClientError> {
        kaneo_account(
            self.integrations(IntegrationsRequest::KaneoConnect {
                address,
                api_address,
                key,
                kind: KaneoCredentialKind::ApiKey,
                expires_at: None,
            })
            .await?,
        )
    }

    /// Imports a copied Kaneo `export`, preserving its credential kind and expiry.
    /// Returns the account connected on this Environment.
    /// # Errors
    /// Returns a connection, daemon refusal or wrong-provider export error.
    pub async fn import_kaneo_sign_in(
        &self,
        export: SignInExport,
    ) -> Result<KaneoAccountInfo, ClientError> {
        let SignInExport::Kaneo {
            address,
            api_address,
            credential,
            kind,
            expires_at,
        } = export
        else {
            return Err(ClientError::Unexpected);
        };
        kaneo_account(
            self.integrations(IntegrationsRequest::KaneoConnect {
                address,
                api_address: Some(api_address),
                key: credential,
                kind,
                expires_at,
            })
            .await?,
        )
    }

    /// Starts browser sign-in at `address` and optional `api_address`; returns its attempt and URL.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn kaneo_sign_in(
        &self,
        address: String,
        api_address: Option<String>,
    ) -> Result<SignIn, ClientError> {
        self.kaneo_sign_in_with_relay(address, api_address, None)
            .await
    }

    /// Starts browser sign-in with `relay` holding the callback for `address` and `api_address`.
    /// Returns the attempt and browser URL.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn kaneo_sign_in_relayed(
        &self,
        address: String,
        api_address: Option<String>,
        relay: KaneoRelay,
    ) -> Result<SignIn, ClientError> {
        self.kaneo_sign_in_with_relay(address, api_address, Some(relay))
            .await
    }

    /// Sends the sign-in for `address`, `api_address` and optional `relay`; returns the browser handoff.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    async fn kaneo_sign_in_with_relay(
        &self,
        address: String,
        api_address: Option<String>,
        relay: Option<KaneoRelay>,
    ) -> Result<SignIn, ClientError> {
        match self
            .integrations(IntegrationsRequest::KaneoSignIn {
                address,
                api_address,
                relay,
            })
            .await?
        {
            IntegrationsResponse::SignInStarted { attempt, url } => Ok(SignIn { attempt, url }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Waits for `attempt`, returning the connected account.
    /// # Errors
    /// Returns a connection, timeout, cancellation or daemon refusal error.
    pub async fn await_kaneo_sign_in(
        &self,
        attempt: SignInId,
    ) -> Result<KaneoAccountInfo, ClientError> {
        kaneo_account(
            self.integrations(IntegrationsRequest::AwaitKaneoSignIn { attempt })
                .await?,
        )
    }

    /// Cancels `attempt`, returning once the daemon acknowledges it.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn cancel_kaneo_sign_in(&self, attempt: SignInId) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::CancelKaneoSignIn { attempt })
            .await
    }

    /// Finishes `attempt` with callback `code` and `state`, returning the account.
    /// # Errors
    /// Returns a connection, invalid state or daemon refusal error.
    pub async fn finish_kaneo_sign_in(
        &self,
        attempt: SignInId,
        code: SecretValue,
        state: String,
    ) -> Result<KaneoAccountInfo, ClientError> {
        kaneo_account(
            self.integrations(IntegrationsRequest::FinishKaneoSignIn {
                attempt,
                code,
                state,
            })
            .await?,
        )
    }

    /// Binds an ephemeral callback, returning its handle, redirect URI and state.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn bind_kaneo_callback(&self) -> Result<(CallbackId, String, String), ClientError> {
        match self
            .integrations(IntegrationsRequest::BindKaneoCallback)
            .await?
        {
            IntegrationsResponse::KaneoCallbackBound {
                callback,
                redirect_uri,
                state,
            } => Ok((callback, redirect_uri, state)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Waits for `callback`, returning the authorization code.
    /// # Errors
    /// Returns a connection, timeout, cancellation or daemon refusal error.
    pub async fn await_kaneo_callback(
        &self,
        callback: CallbackId,
    ) -> Result<SecretValue, ClientError> {
        match self
            .integrations(IntegrationsRequest::AwaitKaneoCallback { callback })
            .await?
        {
            IntegrationsResponse::KaneoCallbackCaught { code } => Ok(code),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Cancels `callback` and waits for acknowledgment.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn cancel_kaneo_callback(&self, callback: CallbackId) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::CancelKaneoCallback { callback })
            .await
    }

    /// Forgets `account`, returning the updated integrations.
    /// # Errors
    /// Returns a connection or daemon refusal error.
    pub async fn kaneo_sign_out(
        &self,
        account: KaneoAccountId,
    ) -> Result<IntegrationsInfo, ClientError> {
        match self
            .integrations(IntegrationsRequest::KaneoSignOut { account })
            .await?
        {
            IntegrationsResponse::Info { info } => Ok(info),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// Extracts the Kaneo account from `response`, or returns an unexpected-answer error.
///
/// # Errors
/// Returns Unexpected unless the response contains a signed-in Kaneo account.
fn kaneo_account(response: IntegrationsResponse) -> Result<KaneoAccountInfo, ClientError> {
    match response {
        IntegrationsResponse::KaneoSignedIn { account } => Ok(account),
        _ => Err(ClientError::Unexpected),
    }
}
