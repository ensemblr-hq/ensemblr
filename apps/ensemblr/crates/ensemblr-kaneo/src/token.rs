//! An OAuth token: its `Debug` hides it, it has no `Display`, and it is
//! wiped when dropped.

use std::fmt;

use zeroize::Zeroizing;

/// An access or refresh token.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(Zeroizing<String>);

impl Token {
    /// `value` as a token.
    #[must_use]
    pub fn new(value: String) -> Self {
        Self(Zeroizing::new(value))
    }

    /// The token, for a header or the keyring.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    /// Writes a redacted token marker to the supplied formatter.
    /// # Errors
    /// Returns the formatter's write error if the marker cannot be written.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::Token;

    /// Verifies Debug never includes the token value.
    #[test]
    fn a_tokens_debug_shows_none_of_it() {
        let token = Token::new("lin_oauth_secret".to_owned());
        assert_eq!(format!("{token:?}"), "Token(..)");
        assert_eq!(token.expose(), "lin_oauth_secret");
    }
}
