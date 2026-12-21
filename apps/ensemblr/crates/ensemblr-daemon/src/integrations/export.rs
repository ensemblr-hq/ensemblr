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

/// Handles `request` against `shared`, returning a sign-in export or import acknowledgement.
/// # Errors
/// Returns a typed failure for invalid hosts, empty tokens, unavailable CLIs, expired credentials or keyring errors.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::ExportSignIn {
            what: SignInRef::Kaneo { account },
        } => export_kaneo(shared, account).await,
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
        IntegrationsRequest::ExportSignIn {
            what: SignInRef::Glab { host },
        } => {
            validate_host(&host)?;
            let (token, from_environment, oauth) = glab_token(&shared.config, &host).await?;
            Ok(Response::Integrations(
                IntegrationsResponse::SignInExported(SignInExport::Glab {
                    host,
                    token: SecretValue::new(token),
                    from_environment,
                    oauth,
                }),
            ))
        }
        IntegrationsRequest::ImportGlabToken { host, token } => {
            import_glab(shared, &host, &token).await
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

/// Exports `account`'s Kaneo sign-in from `shared`, holding its request lane.
///
/// # Errors
/// Returns expired credentials or keyring errors.
async fn export_kaneo(
    shared: &Arc<Shared>,
    account: ensemblr_core::integrations::KaneoAccountId,
) -> Result<Response, Failure> {
    let lane = super::kaneo::call::lane(shared, account);
    let _guard = lane.lock().await;
    let credential = super::kaneo::tokens::get(shared, account).await?;
    let row = super::kaneo::accounts::get(shared, account)?;
    Ok(Response::Integrations(
        IntegrationsResponse::SignInExported(SignInExport::Kaneo {
            address: row.address,
            api_address: row.api_address,
            credential: SecretValue::new(credential.token().expose().to_owned()),
            kind: super::kaneo::accounts::kind(shared, account)?,
            expires_at: row.expires_at,
        }),
    ))
}

/// Signs glab in to `host` with `token` through `shared`, returning the acknowledgement.
///
/// # Errors
/// Returns invalid hosts, empty or multi-line tokens, or glab failures.
async fn import_glab(
    shared: &Arc<Shared>,
    host: &str,
    token: &SecretValue,
) -> Result<Response, Failure> {
    validate_host(host)?;
    if token.expose().trim().is_empty() || token.expose().contains(['\n', '\r']) {
        return Err(Failure::InvalidRequest {
            field: "token".into(),
        });
    }
    glab_secret(
        &shared.config,
        &["auth", "login", "--hostname", host, "--stdin"],
        Some(token.expose()),
    )
    .await?;
    crate::forge::refresh_hosts(shared).await;
    if crate::setup::git_identity::after_glab_sign_in(&shared.config, host)
        .await
        .is_err()
    {
        tracing::warn!(
            "GitLab sign-in was copied, but the missing global git identity could not be filled"
        );
    }
    Ok(Response::Done)
}

/// Validates the explicit `host` before passing it to glab; returns a typed refusal.
fn validate_host(host: &str) -> Result<(), Failure> {
    if host.is_empty()
        || host.starts_with('-')
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b':'))
    {
        return Err(Failure::InvalidRequest {
            field: "host".into(),
        });
    }
    Ok(())
}

/// Runs glab with `args` and optional secret `input`, returning stdout without logging output.
async fn glab_secret(
    config: &crate::config::Config,
    args: &[&str],
    input: Option<&str>,
) -> Result<String, Failure> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt as _;
    let failed = || Failure::GlabFailed {
        command: ensemblr_protocol::GlabCommand::Api,
        status: None,
    };
    let mut command = crate::spawn::command(config, &config.glab);
    crate::glab::scope_api_tokens(
        config,
        &mut command,
        args.windows(2).find_map(|pair| match pair {
            [flag, host] if matches!(*flag, "--hostname" | "--host") => Some(*host),
            _ => None,
        }),
    )
    .await;
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let args = crate::glab::host_arguments(&mut command, &args);
    command
        .args(&args)
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = command.spawn().map_err(|_| failed())?;
    let result = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        if let Some(input) = input {
            let mut stdin = child.stdin.take().ok_or_else(failed)?;
            stdin
                .write_all(input.as_bytes())
                .await
                .map_err(|_| failed())?;
            stdin.write_all(b"\n").await.map_err(|_| failed())?;
        }
        let output = child.wait_with_output().await.map_err(|_| failed())?;
        if !output.status.success() {
            return Err(failed());
        }
        let bytes = if args.iter().any(|arg| arg == "--show-token") {
            [output.stdout, output.stderr].concat()
        } else {
            output.stdout
        };
        String::from_utf8(bytes).map_err(|_| failed())
    })
    .await
    .map_err(|_| failed())??;
    Ok(result.trim().to_owned())
}

/// Exports `host`'s token from `config`'s effective environment, then glab's store, entirely in memory.
async fn glab_token(
    config: &crate::config::Config,
    host: &str,
) -> Result<(String, bool, bool), Failure> {
    let mut snapshot = crate::spawn::command(config, &config.glab);
    crate::glab::scope_api_tokens(config, &mut snapshot, Some(host)).await;
    for name in ["GITLAB_TOKEN", "GITLAB_ACCESS_TOKEN", "OAUTH_TOKEN"] {
        if let Some(token) =
            crate::spawn::forge_value(&snapshot, name).filter(|token| !token.trim().is_empty())
        {
            return Ok((token, true, name == "OAUTH_TOKEN"));
        }
    }
    if let Ok(token) = glab_secret(config, &["config", "get", "token", "--host", host], None).await
        && !token.is_empty()
        && !token.contains(['\n', '\r'])
    {
        let oauth = glab_secret(
            config,
            &["config", "get", "is_oauth2", "--host", host],
            None,
        )
        .await
        .is_ok_and(|value| value == "true");
        return Ok((token, false, oauth));
    }
    let status = glab_secret(
        config,
        &["auth", "status", "--hostname", host, "--show-token"],
        None,
    )
    .await?;
    let token = status
        .lines()
        .find_map(|line| {
            let lower = line.to_ascii_lowercase();
            let at = lower.find("token:")? + "token:".len();
            line.get(at..).map(str::trim)
        })
        .filter(|token| !token.is_empty() && !token.contains('*'))
        .ok_or(Failure::GlabFailed {
            command: ensemblr_protocol::GlabCommand::Api,
            status: None,
        })?;
    let oauth = glab_secret(
        config,
        &["config", "get", "is_oauth2", "--host", host],
        None,
    )
    .await
    .is_ok_and(|value| value == "true");
    Ok((token.to_owned(), false, oauth))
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
