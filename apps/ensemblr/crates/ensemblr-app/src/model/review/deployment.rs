//! Who hosts a pull request's deployment preview, read from its URL's host
//! (`ChecksView::deployment`, from GitHub's deployment statuses): the PR
//! band's preview chip wears that provider's mark and names it.

/// Where a deployment preview is hosted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provider {
    /// `*.vercel.app` or `vercel.com`.
    Vercel,
    /// `*.netlify.app` or `netlify.com`.
    Netlify,
    /// Anywhere else, or a URL with no host to read.
    Other,
}

/// The provider of the preview at `url`.
pub(crate) fn provider(url: &str) -> Provider {
    let Some(host) = host(url) else {
        return Provider::Other;
    };
    let under = |domain: &str| {
        host == domain
            || host
                .strip_suffix(domain)
                .is_some_and(|sub| sub.ends_with('.'))
    };
    if under("vercel.app") || under("vercel.com") {
        Provider::Vercel
    } else if under("netlify.app") || under("netlify.com") {
        Provider::Netlify
    } else {
        Provider::Other
    }
}

/// `url`'s host, lower-cased: past the scheme and any user, up to its
/// port, path, query or fragment; `None` without a scheme or a host.
fn host(url: &str) -> Option<String> {
    let (_, rest) = url.trim().split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{Provider, provider};

    #[test]
    fn the_preview_s_host_names_its_provider() {
        for (url, expected) in [
            ("https://pr-482-ensemblr.vercel.app", Provider::Vercel),
            ("https://vercel.com/team/app/AbC123", Provider::Vercel),
            ("https://App-git-x.Vercel.App/path?q=1", Provider::Vercel),
            (
                "https://deploy-preview-12--site.netlify.app/",
                Provider::Netlify,
            ),
            (
                "https://app.netlify.com/sites/site/deploys/1",
                Provider::Netlify,
            ),
            ("https://pr-482.preview.ensemblr.dev", Provider::Other),
            // Only a whole domain counts: no look-alikes, no paths.
            ("https://notvercel.app", Provider::Other),
            ("https://vercel.app.example.com", Provider::Other),
            ("https://example.com/vercel.app", Provider::Other),
            ("https://user@site.netlify.app:443/x", Provider::Netlify),
            ("vercel.app", Provider::Other),
            ("", Provider::Other),
        ] {
            assert_eq!(provider(url), expected, "{url}");
        }
    }
}
