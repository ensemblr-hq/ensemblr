//! The secrets the server hands out, codes and tokens, and the hashes it
//! keeps of them instead.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use concierge_core::{EmailAddress, SignInCode};
use concierge_sync::wire::MachineToken;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// How many random bytes a token carries.
const TOKEN_BYTES: usize = 32;
/// How many codes there are.
const CODES: u32 = 1_000_000;
/// The largest multiple of [`CODES`] a `u32` holds. A random number at or
/// above it is drawn again, so every code is equally likely.
const UNBIASED_BELOW: u32 = u32::MAX / CODES * CODES;

/// The SHA-256 the server keeps of a code or a token.
pub(crate) type Hash = [u8; 32];

/// The operating system had no randomness to give.
#[derive(Debug, thiserror::Error)]
#[error("the operating system's randomness failed: {0}")]
pub(crate) struct RandomnessFailed(getrandom::Error);

/// A new code, uniform over the million there are.
pub(crate) fn new_code() -> Result<SignInCode, RandomnessFailed> {
    loop {
        if let Some(code) = code_from(getrandom::u32().map_err(RandomnessFailed)?) {
            return Ok(code);
        }
    }
}

/// The code for the random number `number`, or `None` when it falls in the
/// top sliver that taking it modulo a million would bias.
fn code_from(number: u32) -> Option<SignInCode> {
    if number < UNBIASED_BELOW {
        SignInCode::from_number(number % CODES).ok()
    } else {
        None
    }
}

/// A new token for a Machine.
pub(crate) fn new_token() -> Result<MachineToken, RandomnessFailed> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(RandomnessFailed)?;
    Ok(MachineToken::new(URL_SAFE_NO_PAD.encode(bytes)))
}

/// A Published copy's id: 32 random bytes in URL-safe base64, which are 43
/// characters (ADR 0095).
pub(crate) fn new_page_id() -> Result<String, RandomnessFailed> {
    new_token().map(|token| token.as_str().to_owned())
}

/// A visitor's session token for the pages of Published copies: 32 random
/// bytes in URL-safe base64.
pub(crate) fn new_session_token() -> Result<String, RandomnessFailed> {
    new_page_id()
}

/// Sixteen random bytes, for an id.
pub(crate) fn random_id_bytes() -> Result<[u8; 16], RandomnessFailed> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(RandomnessFailed)?;
    Ok(bytes)
}

/// The secret key code hashes are made with: 32 random bytes made when the
/// server starts and kept only in its memory.
///
/// With only a million codes, an unkeyed hash in a stolen or backed-up
/// database would give each waiting code away in a million tries. Keyed,
/// the database alone gives nothing. The price is that a restart makes a
/// new key, so the codes waiting when it stopped stop working, and anyone
/// who asked for one in the ten minutes before asks again.
pub(crate) struct CodeKey([u8; 32]);

impl CodeKey {
    /// A new key.
    pub(crate) fn new() -> Result<Self, RandomnessFailed> {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(RandomnessFailed)?;
        Ok(Self(bytes))
    }
}

/// Keeps the key out of logs.
impl std::fmt::Debug for CodeKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodeKey(..)")
    }
}

/// What the server keeps of the code it mailed to `email`: SHA-256 of the
/// key, the address and the code. The address is in it, so a hash says
/// nothing about another address's code; see [`CodeKey`] for the key.
pub(crate) fn code_hash(key: &CodeKey, email: &EmailAddress, code: &SignInCode) -> Hash {
    let mut hasher = Sha256::new();
    hasher.update(key.0);
    hasher.update(email.as_str().as_bytes());
    hasher.update(b"\n");
    hasher.update(code.as_str().as_bytes());
    hasher.finalize().into()
}

/// What the server keeps of a token, and looks it up by.
pub(crate) fn token_hash(token: &str) -> Hash {
    Sha256::digest(token.as_bytes()).into()
}

/// Whether two hashes are equal, in time that doesn't depend on where they
/// differ.
pub(crate) fn hashes_match(a: &[u8], b: &[u8]) -> bool {
    a.ct_eq(b).into()
}

#[cfg(test)]
mod tests {
    use concierge_core::{EmailAddress, SignInCode};

    use super::{CodeKey, UNBIASED_BELOW, code_from, code_hash, hashes_match, new_code, new_token};

    #[test]
    fn numbers_in_the_biased_top_are_drawn_again() {
        assert_eq!(UNBIASED_BELOW, 4_294_000_000);
        assert_eq!(code_from(UNBIASED_BELOW - 1).unwrap().as_str(), "999999");
        assert!(code_from(UNBIASED_BELOW).is_none());
        assert!(code_from(u32::MAX).is_none());
        assert_eq!(code_from(42).unwrap().as_str(), "000042");
        assert_eq!(code_from(3_000_123).unwrap().as_str(), "000123");
    }

    #[test]
    fn a_new_code_is_six_digits() {
        for _ in 0..100 {
            let code = new_code().unwrap();
            assert_eq!(code.as_str().len(), 6);
            assert!(code.as_str().chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn a_new_token_is_32_bytes_of_unpadded_base64url() {
        let token = new_token().unwrap();
        assert_eq!(token.as_str().len(), 43);
        assert!(
            token
                .as_str()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(new_token().unwrap(), token);
    }

    #[test]
    fn a_code_hash_depends_on_the_key_and_the_address() {
        let key = CodeKey::new().unwrap();
        let code = SignInCode::parse("123456").unwrap();
        let ada = EmailAddress::parse("ada@example.com").unwrap();
        let bob = EmailAddress::parse("bob@example.com").unwrap();
        assert!(hashes_match(
            &code_hash(&key, &ada, &code),
            &code_hash(&key, &ada, &code)
        ));
        assert!(!hashes_match(
            &code_hash(&key, &ada, &code),
            &code_hash(&key, &bob, &code)
        ));
        let restarted = CodeKey::new().unwrap();
        assert!(!hashes_match(
            &code_hash(&key, &ada, &code),
            &code_hash(&restarted, &ada, &code)
        ));
        assert_eq!(format!("{key:?}"), "CodeKey(..)");
    }
}
