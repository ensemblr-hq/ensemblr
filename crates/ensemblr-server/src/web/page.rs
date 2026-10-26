//! The server's own pages around a Published copy: the sign-in in front of
//! it and the messages that stand in for it (ADR 0095, 0098). They carry no
//! script.
//!
//! The forms have no `action`, so they post to the address the browser
//! shows, the copy's page with its `#` and key. A browser keeps that
//! fragment through the post and the redirect after it, so the reader still
//! has its key once the visitor is signed in.

use std::fmt::Write;

/// No script, frame or off-server image; only inline styles and local forms.
pub(crate) const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; img-src 'self'; \
    style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

const STYLE: &str = r"<style>
:root{color-scheme:light dark;font-family:system-ui,-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#fafaf9;color:#252523}
body{margin:0;padding:0 1.25rem;line-height:1.6}
main{max-width:26rem;margin:0 auto;padding:min(14vh,7rem) 0 4rem}
h1{font-size:1.5rem;line-height:1.25;margin:0 0 .6rem}p{margin:0 0 1rem}
label{display:block;margin-top:1.25rem;font-weight:600}
input{box-sizing:border-box;width:100%;min-height:2.75rem;margin-top:.35rem;padding:.55rem .7rem;font:inherit;color:inherit;background:transparent;border:1px solid #a7a7a2;border-radius:8px}
button{margin-top:1.25rem;min-height:2.75rem;padding:.5rem 1.15rem;font:inherit;cursor:pointer;color:#fafaf9;background:#245c9a;border:0;border-radius:8px}
[role=alert]{padding:.6rem .8rem;border-radius:8px;background:#f6e7e4;color:#7a1f1f}
:focus-visible{outline:2px solid #245c9a;outline-offset:2px}
@media(prefers-color-scheme:dark){:root{background:#1c1e1e;color:#e7e9e5}input{border-color:#5d625b}button{background:#9ac6ff;color:#1c1e1e}[role=alert]{background:#3a2423;color:#ffc9c4}:focus-visible{outline-color:#9ac6ff}}
</style>";

/// The page up to its `<main>`.
fn start(title: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><title>{} · Concierge</title>{STYLE}</head><body><main>",
        escape(title)
    )
}

fn notice_html(notice: Option<&str>) -> String {
    notice.map_or_else(String::new, |notice| {
        format!("<p role=alert>{}</p>", escape(notice))
    })
}

pub(crate) fn sign_in_page(notice: Option<&str>) -> String {
    let mut html = start("Sign in");
    html.push_str("<h1>Sign in to read this copy</h1><p>Only people with an Account on this server can read it. We'll email you a six-digit code.</p>");
    html.push_str(&notice_html(notice));
    html.push_str("<form method=\"post\"><label for=email>Email</label><input id=email name=email type=email autocomplete=email required autofocus><button type=submit>Send code</button></form></main></body></html>");
    html
}

pub(crate) fn code_page(email: &str, notice: Option<&str>) -> String {
    let mut html = start("Enter code");
    let _ = write!(
        html,
        "<h1>Enter the code</h1><p>We sent it to {}. It works for ten minutes.</p>",
        escape(email)
    );
    html.push_str(&notice_html(notice));
    let _ = write!(
        html,
        "<form method=\"post\"><input type=hidden name=email value=\"{}\"><label for=code>Six-digit code</label><input id=code name=code inputmode=numeric autocomplete=one-time-code pattern=\"[0-9]{{6}}\" required autofocus><button type=submit>Sign in</button></form></main></body></html>",
        escape(email)
    );
    html
}

pub(crate) fn message_page(title: &str, text: &str) -> String {
    let mut html = start(title);
    let _ = write!(
        html,
        "<h1>{}</h1><p>{}</p></main></body></html>",
        escape(title),
        escape(text)
    );
    html
}

/// `value` as HTML text or a quoted attribute: the five characters that
/// could close one are entities. The same escape as Concierge's Published
/// copy page, kept here since the server moved to the shared side.
fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for char in value.chars() {
        match char {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(char),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{code_page, message_page, sign_in_page};

    #[test]
    fn message_page_escapes_its_title_and_text() {
        let page = message_page("<script>", "<img onerror=x>");
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains("&lt;img onerror=x&gt;"));
    }

    #[test]
    fn forms_post_back_to_the_page_and_escape_email_and_notice() {
        let sign = sign_in_page(Some("<notice>"));
        let code = code_page("\"<email>&", Some("<notice>"));
        assert!(!sign.contains("action="), "the key after # has to survive");
        assert!(!code.contains("action="));
        assert!(sign.contains("name=email type=email autocomplete=email required"));
        assert!(code.contains("name=email value=\"&quot;&lt;email&gt;&amp;\""));
        assert!(code.contains("pattern=\"[0-9]{6}\""));
        assert!(code.contains("&lt;notice&gt;"));
        assert!(!sign.contains("<script"));
    }
}
