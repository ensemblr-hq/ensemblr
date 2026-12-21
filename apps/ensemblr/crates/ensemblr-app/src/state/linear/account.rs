//! Linear's account: connecting over OAuth, giving a sign-in up, and
//! disconnecting.

use ensemblr_client::ClientError;
use ensemblr_core::integrations::{LinearAccountId, SignInId};
use gpui::{AnyWindowHandle, Context};

use crate::state::app::AppState;
use crate::state::issues::upsert_account;
use crate::strings::failures;

impl AppState {
    /// Starts OAuth, opens Linear, then waits for the loopback callback.
    pub(crate) fn connect_linear(
        &mut self,
        _window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_linear_sign_in(None, cx);
    }

    /// Starts browser sign-in with `organization` named in the waiting row.
    /// `cx` runs the request and opens the authorize page.
    pub(crate) fn reconnect_linear(&mut self, organization: String, cx: &mut Context<'_, Self>) {
        self.start_linear_sign_in(Some(organization), cx);
    }

    /// Starts OAuth for a connect or reconnect and publishes its progress through `cx`.
    /// `organization` tells the user what to select when reconnecting.
    fn start_linear_sign_in(&mut self, organization: Option<String>, cx: &mut Context<'_, Self>) {
        if self.linear.sign_in_starting || self.linear.sign_in.is_some() {
            return;
        }
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        self.linear.sign_in_starting = true;
        self.linear.reconnect_organization = organization;
        self.issues.linear_failure = None;
        self.issues.notice = None;
        let started = io.run({
            let client = client.clone();
            async move { client.linear_sign_in().await }
        });
        let io = io.clone();
        let client = client.clone();
        cx.spawn(async move |this, cx| {
            let start = match started.await.unwrap_or(Err(ClientError::Disconnected)) {
                Ok(start) => start,
                Err(error) => {
                    let _gone = this.update(cx, |app, cx| {
                        app.linear.sign_in_starting = false;
                        app.linear.reconnect_organization = None;
                        app.issues.linear_failure = Some(failures::of(&error).clone());
                        cx.notify();
                    });
                    return;
                }
            };
            let attempt = start.attempt;
            let _gone = this.update(cx, |app, cx| {
                app.linear.sign_in_starting = false;
                app.linear.sign_in = Some(attempt);
                cx.notify();
            });
            cx.update(|cx| cx.open_url(&start.url));
            let done = io.run(async move { client.await_linear_sign_in(attempt).await });
            let answer = done.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.linear.sign_in != Some(attempt) {
                    return;
                }
                app.linear.sign_in = None;
                app.linear.reconnect_organization = None;
                match answer {
                    Ok(account) => {
                        app.issues.linear_failure = None;
                        upsert_account(&mut app.issues, account);
                    }
                    Err(error) => app.issues.linear_failure = Some(failures::of(&error).clone()),
                }
                app.refresh_issues(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Stops the browser sign-in that is waiting now.
    pub(crate) fn cancel_linear_sign_in(&mut self, attempt: SignInId, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        self.linear.sign_in = None;
        self.linear.reconnect_organization = None;
        let asked = io.run({
            let client = client.clone();
            async move { client.cancel_linear_sign_in(attempt).await }
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = asked.await.unwrap_or(Err(ClientError::Disconnected)) {
                let _gone = this.update(cx, |app, cx| {
                    app.issues.linear_failure = Some(failures::of(&error).clone());
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Disconnects one account after the UI's confirmation.
    pub(crate) fn disconnect_linear(
        &mut self,
        account: LinearAccountId,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        self.issues.linear_failure = None;
        let asked = io.run({
            let client = client.clone();
            async move { client.linear_sign_out(account).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                match answer {
                    Ok(info) => {
                        app.issues.linear_failure = None;
                        app.issues.set_info(info);
                    }
                    Err(error) => app.issues.linear_failure = Some(failures::of(&error).clone()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
