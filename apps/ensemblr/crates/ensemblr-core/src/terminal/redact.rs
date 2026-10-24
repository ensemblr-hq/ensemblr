//! Takes secret values out of a terminal's output before its grid sees
//! them, so no row sent to the app, no saved scrollback, no control-layer
//! read and no detector holds one (ADR 0114). Phase 14 hands it the values
//! Infisical resolved; until then every terminal gets [`Redactor::none`].
//! The password prompt's echo mask reuses it. Best effort: a value split
//! by an escape sequence isn't found. Phase 9, Builder B.

use std::fmt;

/// A streaming search and replace over a terminal's output.
#[derive(Clone, Default)]
pub struct Redactor {
    /// Each value, by the name `[redacted:NAME]` shows.
    values: Vec<(String, Vec<u8>)>,
    /// A value the password field sent, masked until the next newline.
    echo: Option<Vec<u8>>,
    /// Bytes held back because a value may start in them.
    carry: Vec<u8>,
}

impl Redactor {
    /// One that changes nothing.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// One that replaces each of `values`, by name, with
    /// `[redacted:NAME]`. Empty values are ignored.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn with(values: Vec<(String, Vec<u8>)>) -> Self {
        drop(values);
        unimplemented!("phase 9, Builder B")
    }

    /// Whether it changes nothing, so the reader can pass its bytes on
    /// without a copy.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn is_empty(&self) -> bool {
        let _ = (&self.values, &self.echo, &self.carry);
        unimplemented!("phase 9, Builder B")
    }

    /// Masks `value` with a fixed run of `•` wherever the output echoes it,
    /// until the next newline passes; then forgets it.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn mask_echo(&mut self, value: Vec<u8>) {
        drop(value);
        unimplemented!("phase 9, Builder B")
    }

    /// Appends `input` to `out` with every value replaced, holding back at
    /// most the longest value's length less one byte for the next call.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn apply(&mut self, input: &[u8], out: &mut Vec<u8>) {
        let _ = (input, out);
        unimplemented!("phase 9, Builder B")
    }

    /// Appends what it holds back, as the output ends.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        let _ = out;
        unimplemented!("phase 9, Builder B")
    }
}

/// Names only: the values are secrets.
impl fmt::Debug for Redactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.values.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Redactor")
            .field("values", &names)
            .field("masking_echo", &self.echo.is_some())
            .finish_non_exhaustive()
    }
}
