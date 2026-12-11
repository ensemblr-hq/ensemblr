//! [`crate::Client`]'s requests for a Linear sign-in relayed through the
//! app, and for copying a sign-in to another Environment (ADR 0191, 0193).

use ensemblr_core::CallbackId;
use ensemblr_core::integrations::SignInId;
use ensemblr_protocol::{
    IntegrationsRequest, IntegrationsResponse, LinearAccountInfo, LinearRelay, SecretValue,
    SignInExport, SignInRef,
};

use super::SignIn;
use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Starts signing in to Linear without binding a callback here: the
    /// app's own Environment holds it (`relay`), the app opens the `url`,
    /// and [`Client::finish_linear_sign_in`] ends it.
    ///
    /// # Errors
    ///
    /// `linear_client_id_missing`, and a refusal of a `relay` whose address
    /// isn't one of this Environment's callback ports.
    pub async fn linear_sign_in_relayed(&self, relay: LinearRelay) -> Result<SignIn, ClientError> {
        let request = IntegrationsRequest::LinearSignIn { relay: Some(relay) };
        match self.integrations(request).await? {
            IntegrationsResponse::SignInStarted { attempt, url } => Ok(SignIn { attempt, url }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Ends a relayed sign-in with the `code` the app's callback caught.
    ///
    /// # Errors
    ///
    /// `unknown_sign_in`, and a `state` that isn't the one the sign-in began
    /// with.
    pub async fn finish_linear_sign_in(
        &self,
        attempt: SignInId,
        code: SecretValue,
        state: String,
    ) -> Result<LinearAccountInfo, ClientError> {
        let request = IntegrationsRequest::FinishLinearSignIn {
            attempt,
            code,
            state,
        };
        match self.integrations(request).await? {
            IntegrationsResponse::LinearSignedIn { account } => Ok(account),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// On the app's own Environment: binds Linear's loopback callback for a
    /// sign-in another Environment runs. The answer is the callback, its
    /// redirect address and the `state` it expects.
    ///
    /// # Errors
    ///
    /// `linear_sign_in_ports_busy`.
    pub async fn bind_linear_callback(&self) -> Result<(CallbackId, String, String), ClientError> {
        match self
            .integrations(IntegrationsRequest::BindLinearCallback)
            .await?
        {
            IntegrationsResponse::LinearCallbackBound {
                callback,
                redirect_uri,
                state,
            } => Ok((callback, redirect_uri, state)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Waits for that callback's code, at most five minutes.
    ///
    /// # Errors
    ///
    /// `linear_sign_in_timed_out`, `linear_sign_in_canceled`.
    pub async fn await_linear_callback(
        &self,
        callback: CallbackId,
    ) -> Result<SecretValue, ClientError> {
        let request = IntegrationsRequest::AwaitLinearCallback { callback };
        match self.integrations(request).await? {
            IntegrationsResponse::LinearCallbackCaught { code } => Ok(code),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stops waiting for a callback and frees its port.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn cancel_linear_callback(&self, callback: CallbackId) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::CancelLinearCallback { callback })
            .await
    }

    /// A sign-in of this Environment, for the app to give another: the one
    /// answer that carries a secret (ADR 0191).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn export_sign_in(&self, what: SignInRef) -> Result<SignInExport, ClientError> {
        match self
            .integrations(IntegrationsRequest::ExportSignIn { what })
            .await?
        {
            IntegrationsResponse::SignInExported(export) => Ok(export),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Gives this Environment's `glab` a token for `host`, as `glab auth
    /// login --hostname <host> --stdin` does.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn import_glab_token(
        &self,
        host: String,
        token: SecretValue,
    ) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::ImportGlabToken { host, token })
            .await
    }

    /// Gives this Environment's `gh` a token, as `gh auth login --with-token`
    /// does.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn import_gh_token(&self, token: SecretValue) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::ImportGhToken { token })
            .await
    }
}
