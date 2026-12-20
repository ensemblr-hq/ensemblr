//! PKCE (RFC 7636) with S256, and the random `state` a sign-in carries.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest as _, Sha256};
use zeroize::Zeroize as _;

/// A sign-in's verifier and its challenge.
#[derive(Clone, PartialEq, Eq)]
pub struct Pkce {
    /// Sent with the code, never before.
    pub verifier: String,
    /// Sent with the authorize URL.
    pub challenge: String,
}

impl std::fmt::Debug for Pkce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pkce")
            .field("challenge", &self.challenge)
            .finish_non_exhaustive()
    }
}

impl Drop for Pkce {
    fn drop(&mut self) {
        self.verifier.zeroize();
    }
}

impl Pkce {
    /// A fresh verifier, 32 random bytes as base64url (43 characters).
    ///
    /// # Errors
    ///
    /// When the OS has no randomness to give.
    pub fn new() -> Result<Self, getrandom::Error> {
        Ok(Self::of(random(32)?))
    }

    /// The pair for `verifier`.
    #[must_use]
    pub fn of(verifier: String) -> Self {
        let challenge = challenge(&verifier);
        Self {
            verifier,
            challenge,
        }
    }
}

/// `BASE64URL(SHA256(verifier))`, without padding.
#[must_use]
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// `bytes` random bytes as base64url: a verifier, a `state`.
///
/// # Errors
///
/// When the OS has no randomness to give.
pub fn random(bytes: usize) -> Result<String, getrandom::Error> {
    let mut buffer = vec![0; bytes];
    getrandom::fill(&mut buffer)?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}

#[cfg(test)]
mod tests {
    use super::{Pkce, challenge, random};

    #[test]
    fn the_challenge_matches_rfc_7636_appendix_b() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_fresh_verifier_is_43_url_safe_characters_and_never_repeats() {
        let one = Pkce::new().unwrap();
        let two = Pkce::new().unwrap();
        assert_eq!(one.verifier.len(), 43);
        assert!(
            one.verifier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(one.verifier, two.verifier);
        assert_eq!(random(24).unwrap().len(), 32);
        assert!(!format!("{one:?}").contains(&one.verifier));
    }
}
