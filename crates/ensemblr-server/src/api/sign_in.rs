//! `POST /v1/codes` and `POST /v1/sign-in`: an emailed code traded for a
//! Machine's token.

use axum::Json;
use axum::extract::State;
use ensemblr_base::{AccountId, EmailAddress};
use ensemblr_sync::wire::{
    AppSignIn, CODE_LIFETIME, CodeRequest, CodeSent, ErrorKind, MAX_MACHINE_NAME, SignedIn,
};
use uuid::Builder;

use super::extract::{ClientIp, JsonBody};
use super::{ApiError, AppState};
use crate::clock::millis;
use crate::mail::CodeMail;
use crate::rate::{RateLimits, Rule, address_key, ip_key};
use crate::secret::{code_hash, new_code, new_token, random_id_bytes, token_hash};
use crate::store::{SignIn, SignInOutcome};

/// `POST /v1/codes`: mails a code to an address the server allows.
pub(super) async fn request_code(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    JsonBody(request): JsonBody<CodeRequest>,
) -> Result<Json<CodeSent>, ApiError> {
    let has_account = send_code(&state, ip, &request.email, false).await?;
    Ok(Json(CodeSent {
        new_account: !has_account,
        expires_in_seconds: u32::try_from(CODE_LIFETIME.as_secs()).unwrap_or(u32::MAX),
    }))
}

/// Mails a code to `email` under the rate limits and the domain rule, and
/// says whether the address has an Account. An address with none is refused
/// when sign-ups are closed, or when `account_only` says only an existing
/// Account may have a code, as for reading a Published copy.
pub(crate) async fn send_code(
    state: &AppState,
    ip: std::net::IpAddr,
    email: &EmailAddress,
    account_only: bool,
) -> Result<bool, ApiError> {
    let ip = ip_key(ip);
    let now = state.now();
    let per_address = address_key(email.as_str(), &ip);
    let client = [
        (Rule::CodesPerIp, ip.as_str()),
        (Rule::CodesPerAddress, per_address.as_str()),
    ];
    let limits = &state.0.limits;
    limits.admit(&client, now).map_err(ApiError::rate_limited)?;
    check_domain(state, email)?;
    let lookup = email.clone();
    let has_account = state.store(move |store| store.has_account(&lookup)).await?;
    if !has_account && (account_only || !state.0.config.accounts.sign_ups) {
        return Err(sign_ups_closed());
    }
    // Counted last, so only codes the server would mail fill the cap. A
    // request the cap refuses was never the client's doing, so its hits
    // against the client's own windows are taken back.
    if let Err(wait) = limits.admit(&[(Rule::CodesOnServer, "")], now) {
        limits.release(&client, now);
        tracing::warn!("the server reached mail.max_codes_per_hour");
        return Err(ApiError::rate_limited(wait));
    }
    mail_code(state, email, now).await?;
    tracing::info!(to = %email, new_account = !has_account, "mailed a code");
    Ok(has_account)
}

/// Stores a new code for `email`, then mails it. The code is stored first,
/// so of two requests at once the one stored last is the one that works,
/// whichever email arrives last. A failed send drops the code again, unless
/// a newer one has replaced it.
async fn mail_code(state: &AppState, email: &EmailAddress, now: i64) -> Result<(), ApiError> {
    let code = new_code().map_err(|error| ApiError::internal(&error))?;
    let hash = code_hash(&state.0.code_key, email, &code);
    let expires = now + millis(CODE_LIFETIME);
    let stored = email.clone();
    state
        .store(move |store| store.replace_code(&stored, &hash, expires, now))
        .await?;
    let mail = CodeMail {
        to: email.clone(),
        code,
        server: state.0.config.address.clone(),
    };
    let Err(error) = state.0.mailer.send(mail).await else {
        return Ok(());
    };
    tracing::error!(%error, to = %email, "couldn't mail a code");
    let dropped = email.clone();
    state
        .store(move |store| store.drop_code(&dropped, &hash))
        .await?;
    Err(ApiError::new(
        ErrorKind::MailFailed,
        "the server couldn't mail the code; try again later, or ask whoever runs it to check its mail settings",
    ))
}

/// `POST /v1/sign-in`: signs a Machine in with the code, making the
/// Account if the address has none.
pub(super) async fn sign_in(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    JsonBody(AppSignIn { request, app }): JsonBody<AppSignIn>,
) -> Result<Json<SignedIn>, ApiError> {
    let now = state.now();
    let limits = &state.0.limits;
    let address = request.email.as_str();
    let ip = ip_key(ip);
    admit_sign_in(limits, &ip, address, now).map_err(ApiError::rate_limited)?;
    check_domain(&state, &request.email)?;
    if !state.0.config.accounts.sign_ups {
        let lookup = request.email.clone();
        if !state.store(move |store| store.has_account(&lookup)).await? {
            return Err(sign_ups_closed());
        }
    }
    let name = machine_name(&request.machine_name)?;
    let token = new_token().map_err(|error| ApiError::internal(&error))?;
    let new_account = random_id_bytes()
        .map(|bytes| AccountId::from_uuid(Builder::from_random_bytes(bytes).into_uuid()))
        .map_err(|error| ApiError::internal(&error))?;
    let attempt_email = request.email.clone();
    let new_keys = request.new_account_keys;
    if new_keys.as_ref().is_some_and(|keys| {
        !super::account::is_wrapped_key(&keys.wrapped_key)
            || !super::account::is_public_key(&keys.public_key)
    }) {
        return Err(ApiError::invalid(
            "the new Account's keys are base64 of 60 and 32 bytes",
        ));
    }
    let attempt = (
        code_hash(&state.0.code_key, &request.email, &request.code),
        request.machine,
        token_hash(token.as_str()),
        state.0.config.accounts.sign_ups,
    );
    let outcome = state
        .store(move |store| {
            let (code_hash, machine, token_hash, sign_ups) = attempt;
            store.sign_in(&SignIn {
                email: &attempt_email,
                code_hash,
                machine,
                machine_name: &name,
                app,
                token_hash,
                sign_ups,
                new_account,
                new_keys: new_keys.as_ref(),
                now,
            })
        })
        .await?;
    match outcome {
        SignInOutcome::SignedIn {
            account,
            new,
            wrapped_key,
            public_key,
        } => {
            tracing::info!(
                email = %account.email,
                machine = %request.machine,
                %app,
                new_account = new,
                "a Machine signed in"
            );
            Ok(Json(SignedIn {
                account,
                token,
                wrapped_key,
                public_key,
            }))
        }
        SignInOutcome::NoCode => Err(ApiError::new(
            ErrorKind::CodeExpired,
            "no code is waiting for this address: it expired, was used or was tried too often; ask for a new one",
        )),
        SignInOutcome::WrongCode => {
            count_wrong_code(limits, &ip, address, now);
            Err(ApiError::new(
                ErrorKind::WrongCode,
                "that isn't the code the server mailed",
            ))
        }
        SignInOutcome::SignUpsClosed => Err(sign_ups_closed()),
        SignInOutcome::MachineSignedIn => Err(ApiError::new(
            ErrorKind::MachineSignedIn,
            "a Machine with this id is already signed in, which is what a copied database looks like",
        )),
    }
}

/// Lets a sign-in for `address` from `ip` through the rate limits, or says
/// how many seconds it waits. Only the IP's window is counted here. The
/// address's are only checked: the caller counts a wrong code with
/// [`count_wrong_code`], so a try that found no code waiting can't hold the
/// address, and neither can a wrong code from another network.
pub(crate) fn admit_sign_in(
    limits: &RateLimits,
    ip: &str,
    address: &str,
    now: i64,
) -> Result<(), u32> {
    let per_address = address_key(address, ip);
    limits.check(Rule::WrongCodesOnAddress, address, now)?;
    limits.check(Rule::WrongCodesPerAddress, &per_address, now)?;
    limits.check(Rule::SignInsPerAddress, &per_address, now)?;
    limits.admit(&[(Rule::SignInsPerIp, ip)], now)
}

/// Counts a wrong code for `address` from `ip` against every window that
/// holds one.
pub(crate) fn count_wrong_code(limits: &RateLimits, ip: &str, address: &str, now: i64) {
    let per_address = address_key(address, ip);
    limits.count(Rule::WrongCodesOnAddress, address, now);
    limits.count(Rule::WrongCodesPerAddress, &per_address, now);
    limits.count(Rule::SignInsPerAddress, &per_address, now);
}

/// Refuses an address outside the domains the server allows.
pub(crate) fn check_domain(state: &AppState, email: &EmailAddress) -> Result<(), ApiError> {
    if state.0.config.accounts.allows_domain(email.domain()) {
        Ok(())
    } else {
        Err(ApiError::new(
            ErrorKind::DomainNotAllowed,
            format!("this server doesn't take addresses at {}", email.domain()),
        ))
    }
}

fn sign_ups_closed() -> ApiError {
    ApiError::new(
        ErrorKind::SignUpsClosed,
        "this address has no Account, and this server takes no new ones",
    )
}

/// The name a Machine gave, cut to [`MAX_MACHINE_NAME`] characters and
/// without the characters that could rewrite what shows around it: control
/// characters, terminal escapes among them, and the bidi controls that
/// reorder text. The other Machines show the name, and so does
/// `machines list` in the operator's terminal.
fn machine_name(name: &str) -> Result<String, ApiError> {
    let kept: String = name.chars().filter(|c| !is_hidden_control(*c)).collect();
    let kept = kept.trim();
    if kept.is_empty() {
        return Err(ApiError::invalid("a Machine's name can't be blank"));
    }
    Ok(kept
        .chars()
        .take(MAX_MACHINE_NAME)
        .collect::<String>()
        .trim_end()
        .to_owned())
}

/// Whether `c` is a control character or one of Unicode's bidi format
/// characters: the marks U+200E and U+200F, the embeddings and overrides
/// U+202A to U+202E, and the isolates U+2066 to U+2069.
fn is_hidden_control(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

#[cfg(test)]
mod tests {
    use ensemblr_sync::wire::MAX_MACHINE_NAME;

    use super::machine_name;

    #[test]
    fn a_long_machine_name_is_cut_and_a_blank_one_refused() {
        assert_eq!(machine_name("  workstation ").unwrap(), "workstation");
        let long = "é".repeat(MAX_MACHINE_NAME + 10);
        assert_eq!(
            machine_name(&long).unwrap().chars().count(),
            MAX_MACHINE_NAME
        );
        assert!(machine_name(" \t ").is_err());
    }

    #[test]
    fn control_and_bidi_characters_are_stripped_from_a_machine_name() {
        assert_eq!(
            machine_name("work\u{1b}[31mstation\u{7}").unwrap(),
            "work[31mstation"
        );
        assert_eq!(
            machine_name("\u{202E}noitats\u{202C}\u{2066}x\u{2069}\u{200F}").unwrap(),
            "noitatsx"
        );
        assert_eq!(machine_name("line\nbreak\r\t").unwrap(), "linebreak");
        assert_eq!(machine_name("Ada’s Mac — 💻").unwrap(), "Ada’s Mac — 💻");
        assert!(machine_name("\u{1b}\u{202E}\n").is_err());
    }
}
