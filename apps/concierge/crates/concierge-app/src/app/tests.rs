//! Starting the app: reading a Share from stdin and what a failed install says.

use std::io::{self, Read};

use super::{MAX_STDIN_SHARE, install_notice, read_share_json};

#[test]
fn a_failed_install_is_told_in_the_language_on_screen() {
    let _language = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);
    let notice = install_notice("Read-only file system (os error 30)");

    assert!(
        notice.starts_with("Concierge konnte sich nicht"),
        "{notice}"
    );
    assert!(notice.contains("--install"), "{notice}");
    assert!(
        notice.contains("Read-only file system (os error 30)"),
        "{notice}"
    );
}

#[test]
fn a_share_on_stdin_over_the_cap_is_called_too_large() {
    let over = io::repeat(b' ').take(MAX_STDIN_SHARE + 1);
    assert_eq!(
        read_share_json(over),
        Err("the Share on stdin is larger than 4 MiB".to_owned())
    );
}

#[test]
fn a_share_on_stdin_at_the_cap_is_parsed() {
    let padding = usize::try_from(MAX_STDIN_SHARE).unwrap() - 2;
    let at_cap = format!("{{}}{}", " ".repeat(padding));
    assert_eq!(
        read_share_json(at_cap.as_bytes()),
        Ok(serde_json::json!({}))
    );
}
