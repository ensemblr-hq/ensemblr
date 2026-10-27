//! The Bridge token's five ops (ADR 0124, amended by ADR 0126), which only it reaches (the
//! policy refuses them to every other token, and it every other op):
//! `mintConciergeToken` and `releaseConciergeToken` on the registry, and
//! `takeConciergeMessages`, the long poll on the mailbox. The Bridge also
//! renews short-lived Task tokens and grants one-use settings permits.

use std::sync::Arc;

use ensemblr_bridge::ops::LIVE_TOKENS_MAX;
use ensemblr_control::args::bridge::Args;
use ensemblr_control::args::workspace;
use ensemblr_control::registry::Refused;
use ensemblr_control::{Code, Envelope, Op, OpArgs, Reply};
use serde_json::json;

use crate::control::server;
use crate::shared::Shared;

/// Runs one of the Bridge's ops; the policy let only the Bridge call it.
pub(crate) async fn run(shared: &Arc<Shared>, args: Args) -> Reply {
    match args {
        Args::MintConciergeToken(args) => {
            match server::registry(shared).mint_concierge(&args.task, &args.title) {
                Ok(token) => Ok(json!({ "token": token.hex() })),
                Err(Refused::Full) => Err(Envelope::new(
                    Code::DeniedQuota,
                    format!(
                        "{LIVE_TOKENS_MAX} Concierge Task tokens are live already. Release the \
                         ones whose processes stopped, then mint again."
                    ),
                )),
                Err(Refused::NoRandomness) => Err(Envelope::new(
                    Code::Internal,
                    "The system gave Ensemblr no randomness for a token. Try again.",
                )),
            }
        }
        Args::ReleaseConciergeToken(args) => {
            let released = server::registry(shared).release_concierge(&args.token);
            Ok(json!({ "released": released }))
        }
        Args::TakeConciergeMessages(args) => {
            let taken = shared.control.bridge.mailbox.take(&args).await;
            // A `Taken` is plain strings, so it always serializes.
            Ok(serde_json::to_value(taken).unwrap_or_else(|_| json!({ "messages": [] })))
        }
        Args::ApproveConciergeSettings(args) => {
            let parsed = ensemblr_control::args::parse(Op::UpdateAppSettings, args.input)?;
            let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) = parsed else {
                return Err(Envelope::new(
                    Code::Internal,
                    "The settings approval was parsed as the wrong operation. Retry once.",
                ));
            };
            crate::control::ops::workspace::validate_update_app_settings(&input)?;
            if !server::registry(shared).permit_concierge_settings(&args.token, *input) {
                return Err(expired_token());
            }
            Ok(json!({ "approved": true }))
        }
        Args::RenewConciergeToken(args) => {
            if !server::registry(shared).renew_concierge(&args.token) {
                return Err(expired_token());
            }
            Ok(json!({ "renewed": true }))
        }
    }
}

fn expired_token() -> Envelope {
    Envelope::new(
        Code::DeniedPermission,
        "That Concierge Task token is no longer live. Mint a fresh token before retrying.",
    )
}
