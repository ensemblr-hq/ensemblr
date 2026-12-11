//! Copying a sign-in to another Environment (ADR 0191, 0193):
//! `ExportSignIn` → `SignInExported` and `ImportGhToken` → `Done`. The one
//! answer that carries a secret, and only on request: an Infisical Machine
//! Identity's client secret from the keyring, and `gh`'s token from
//! `gh auth token`. The other end stores them as it would store a new
//! account (`InfisicalAddAccount`, which logs in first) and gives `gh` its
//! token with `gh auth login --with-token`. Nothing here logs a secret.

use std::sync::Arc;

use ensemblr_protocol::{
    Failure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue, SignInExport,
    SignInRef,
};

use crate::gh;
use crate::shared::Shared;

/// The answer to `ExportSignIn` and `ImportGhToken`.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::ExportSignIn {
            what: SignInRef::Infisical { account },
        } => {
            let export = super::infisical::export(shared, account).await?;
            Ok(Response::Integrations(
                IntegrationsResponse::SignInExported(export),
            ))
        }
        IntegrationsRequest::ExportSignIn {
            what: SignInRef::Gh,
        } => {
            let token = gh::auth_token(&shared.config).await?;
            Ok(Response::Integrations(
                IntegrationsResponse::SignInExported(SignInExport::Gh {
                    token: SecretValue::new(token),
                    from_environment: false,
                }),
            ))
        }
        IntegrationsRequest::ImportGhToken { token } => {
            if token.expose().trim().is_empty() {
                return Err(Failure::InvalidRequest {
                    field: "token".to_owned(),
                });
            }
            gh::auth_login(&shared.config, token.expose().trim()).await?;
            Ok(Response::Done)
        }
        _ => Err(Failure::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_protocol::{
        Failure, IntegrationsRequest as R, IntegrationsResponse, Response, SecretValue,
        SignInExport, SignInRef,
    };

    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::integrations::handle;

    /// A `gh` that keeps the token it is given and prints it back.
    const GH: &str = r#"#!/bin/sh
state="$(dirname "$0")"
case "$1 $2" in
"auth token")
    if [ -s "$state/token" ]; then exec cat "$state/token"; fi
    echo "no oauth token found" >&2; exit 1 ;;
"auth login")
    cat > "$state/token"; exit 0 ;;
esac
exit 2
"#;

    async fn world() -> (Fixture, std::path::PathBuf) {
        let directory = tempfile::tempdir().unwrap().keep();
        let gh = directory.join("gh");
        std::fs::write(&gh, GH).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = gh.clone();
        let fixture = Fixture::with_config(move |config| config.gh = path).await;
        (fixture, directory)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_gh_token_goes_out_and_in_through_gh_itself() {
        let (fixture, directory) = world().await;
        let shared = &fixture.shared;

        let signed_out = handle(
            shared,
            R::ExportSignIn {
                what: SignInRef::Gh,
            },
        )
        .await;
        assert!(matches!(signed_out, Err(Failure::GhFailed { .. })));

        let imported = handle(
            shared,
            R::ImportGhToken {
                token: SecretValue::new("ghp_example".to_owned()),
            },
        )
        .await;
        assert!(matches!(imported, Ok(Response::Done)));
        assert_eq!(
            std::fs::read_to_string(directory.join("token"))
                .unwrap()
                .trim(),
            "ghp_example"
        );

        let exported = handle(
            shared,
            R::ExportSignIn {
                what: SignInRef::Gh,
            },
        )
        .await;
        let Ok(Response::Integrations(IntegrationsResponse::SignInExported(SignInExport::Gh {
            token,
            ..
        }))) = exported
        else {
            panic!("{exported:?}");
        };
        assert_eq!(token.expose(), "ghp_example");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_empty_token_is_refused_before_gh_runs() {
        let (fixture, directory) = world().await;

        let refused = handle(
            &fixture.shared,
            R::ImportGhToken {
                token: SecretValue::new("  ".to_owned()),
            },
        )
        .await;

        assert!(matches!(refused, Err(Failure::InvalidRequest { .. })));
        assert!(!directory.join("token").exists());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_unknown_machine_identity_is_not_exported() {
        let (fixture, _directory) = world().await;

        let refused = handle(
            &fixture.shared,
            R::ExportSignIn {
                what: SignInRef::Infisical {
                    account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(
                        uuid::Uuid::now_v7(),
                    ),
                },
            },
        )
        .await;

        assert!(matches!(refused, Err(Failure::Integrations(_))));
    }
}
