//! Pure HTML pages of the Sync server's web side: the Published copy's page
//! comes from `concierge-published`; these are the sign-in pages around it
//! (ADR 0095).

use std::fmt::Write;

use concierge_published::{document_start as start, escape};

/// No script, frame or off-server image; only inline styles and local forms.
pub(crate) const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; img-src 'self'; \
    style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

pub(crate) fn sign_in_page(id: &str, notice: Option<&str>) -> String {
    let mut html = start("Sign in");
    html.push_str("<main class=auth><h1>Sign in</h1><p>We'll email you a six-digit code. Only people with an Account on this server can read this copy.</p>");
    if let Some(notice) = notice {
        let _ = write!(html, "<p role=alert>{}</p>", escape(notice));
    }
    let _ = write!(
        html,
        "<form method=\"post\" action=\"/p/{}/code\"><label for=email>Email</label><input id=email name=email type=email autocomplete=email required><button type=submit>Send code</button></form></main></body></html>",
        escape(id)
    );
    html
}

pub(crate) fn code_page(id: &str, email: &str, notice: Option<&str>) -> String {
    let mut html = start("Enter code");
    let _ = write!(
        html,
        "<main class=auth><h1>Enter code</h1><p>Type the code we sent to {}. It works for ten minutes.</p>",
        escape(email)
    );
    if let Some(notice) = notice {
        let _ = write!(html, "<p role=alert>{}</p>", escape(notice));
    }
    let _ = write!(
        html,
        "<form method=\"post\" action=\"/p/{}/sign-in\"><input type=hidden name=email value=\"{}\"><label for=code>Six-digit code</label><input id=code name=code inputmode=numeric autocomplete=one-time-code pattern=\"[0-9]{{6}}\" required><button type=submit>Sign in</button></form></main></body></html>",
        escape(id),
        escape(email)
    );
    html
}

pub(crate) fn message_page(title: &str, text: &str) -> String {
    let mut html = start(title);
    let _ = write!(
        html,
        "<main class=auth><h1>{}</h1><p>{}</p></main></body></html>",
        escape(title),
        escape(text)
    );
    html
}

#[cfg(test)]
mod tests {
    use super::{code_page, message_page, sign_in_page};

    #[test]
    fn message_page_escapes_its_title_and_text() {
        assert!(message_page("<script>", "<img onerror=x>").contains("&lt;script&gt;"));
    }

    #[test]
    fn forms_post_to_local_paths_and_escape_email_and_notice() {
        let sign = sign_in_page("<id>", Some("<notice>"));
        let code = code_page("<id>", "\"<email>&", Some("<notice>"));
        assert!(sign.contains("action=\"/p/&lt;id&gt;/code\""));
        assert!(sign.contains("name=email type=email autocomplete=email required"));
        assert!(code.contains("action=\"/p/&lt;id&gt;/sign-in\""));
        assert!(code.contains("name=email value=\"&quot;&lt;email&gt;&amp;\""));
        assert!(code.contains("pattern=\"[0-9]{6}\""));
        assert!(code.contains("&lt;notice&gt;"));
    }
}
