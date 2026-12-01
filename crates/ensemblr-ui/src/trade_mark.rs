//! The trade mark row both apps' About panes show (ADR 0227).

use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// The word mark ENSEMBLR's number in the EUIPO's register, its leading zero
/// included.
const EU_NUMBER: &str = "019409841";

/// Who owns the mark, as its certificate of registration names them.
const OWNER: &str = "Philipp Soldunov";

/// The row's label.
pub const LABEL: Msg = msg("ui-trade-mark-label");

/// Says that Ensemblr is a registered EU trade mark, in the language on screen.
///
/// The EU is named and ® left out, because the mark isn't registered
/// everywhere the apps are used.
///
/// # Returns
/// The sentence, with the mark's number and owner.
#[must_use]
pub fn notice() -> String {
    tr_with(
        "ui-trade-mark-notice",
        &[("number", EU_NUMBER.into()), ("owner", OWNER.into())],
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_lang::Language;

    use super::{EU_NUMBER, OWNER, notice};

    #[test]
    fn the_notice_gives_the_number_and_the_owner_without_the_symbol_in_every_language() {
        let _language = ensemblr_lang::serial();
        for language in Language::ALL {
            ensemblr_lang::set(language);
            let notice = notice();
            assert!(notice.contains(EU_NUMBER), "{language:?}: {notice}");
            assert!(notice.contains(OWNER), "{language:?}: {notice}");
            assert!(!notice.contains('®'), "{language:?}: {notice}");
        }
    }
}
