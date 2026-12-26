//! The reader's shell: the one page every Published copy is opened with
//! (ADR 0098). `reader/page.html` with `reader/reader.js` inlined at its
//! `<!--reader-script-->` marker, served under a policy that lets that
//! script run by its hash and nothing else. Both are built once.

use std::sync::LazyLock;

use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest as _, Sha256};

use super::page_under;

const PAGE: &str = include_str!("reader/page.html");
const SCRIPT: &str = include_str!("reader/reader.js");
const MARKER: &str = "<!--reader-script-->";

/// The shell's page and its Content-Security-Policy.
struct Shell {
    page: String,
    policy: HeaderValue,
}

static SHELL: LazyLock<Shell> = LazyLock::new(|| Shell {
    page: PAGE.replacen(MARKER, &format!("<script>{SCRIPT}</script>"), 1),
    policy: HeaderValue::try_from(policy(SCRIPT))
        .unwrap_or_else(|_| HeaderValue::from_static("default-src 'none'")),
});

/// The policy for a shell that inlines `script`: that script runs, it
/// fetches only from this server, and pictures come from the server or the
/// blobs it decrypts.
fn policy(script: &str) -> String {
    let hash = STANDARD.encode(Sha256::digest(script.as_bytes()));
    format!(
        "default-src 'none'; script-src 'sha256-{hash}'; connect-src 'self'; \
         img-src 'self' blob:; style-src 'unsafe-inline'; base-uri 'none'; \
         form-action 'self'; frame-ancestors 'none'"
    )
}

/// Builds the shell now, so the first reader doesn't.
pub(super) fn prepare() {
    LazyLock::force(&SHELL);
}

/// `GET /p/{id}` for a reader the server lets in: the page that decrypts
/// the copy, under the policy that lets only its own script run.
pub(super) fn shell() -> Response {
    page_under(StatusCode::OK, SHELL.page.clone(), SHELL.policy.clone())
}

#[cfg(test)]
mod tests {
    use super::{MARKER, PAGE, SCRIPT, SHELL};

    #[test]
    fn the_script_goes_in_once_and_cant_end_its_own_tag() {
        assert_eq!(PAGE.matches(MARKER).count(), 1);
        assert!(!SCRIPT.contains("</script"));
        assert!(!SCRIPT.contains("<!--"));
        assert!(
            SHELL
                .page
                .contains(&format!("<script>{SCRIPT}</script>\n</body>"))
        );
        assert!(!SHELL.page.contains(MARKER));
    }
}
