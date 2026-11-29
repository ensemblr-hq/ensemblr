//! Where the releases live: GitHub's API for the list, and the download
//! address every asset of a release shares.

/// The repository both apps release from, the name Ensemblr 0.2 gave it up to
/// when it moved to `ensemblr-hq/ensemblr-electron` (ADR 0220).
pub const RELEASES_REPO: &str = "ensemblr-hq/ensemblr";

/// The most releases one list request reads, as Ensemblr 0.2 reads them.
pub const RELEASES_PER_PAGE: u32 = 30;

/// The addresses a check and a download use. [`Source::github`] is the
/// product; [`Source::custom`] points tests and mirrors elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    api_base: String,
    download_base: String,
    repo: String,
}

impl Source {
    /// GitHub's own addresses and [`RELEASES_REPO`].
    #[must_use]
    pub fn github() -> Self {
        Self {
            api_base: "https://api.github.com".to_owned(),
            download_base: "https://github.com".to_owned(),
            repo: RELEASES_REPO.to_owned(),
        }
    }

    /// A source with addresses of the caller's choosing, `repo` being
    /// `owner/name`. Plain `http` is accepted here and nowhere else.
    #[must_use]
    pub fn custom(api_base: &str, download_base: &str, repo: &str) -> Self {
        Self {
            api_base: api_base.trim_end_matches('/').to_owned(),
            download_base: download_base.trim_end_matches('/').to_owned(),
            repo: repo.to_owned(),
        }
    }

    /// The address of the release list, newest page of
    /// [`RELEASES_PER_PAGE`].
    #[must_use]
    pub fn releases_url(&self) -> String {
        format!(
            "{}/repos/{}/releases?per_page={RELEASES_PER_PAGE}",
            self.api_base, self.repo
        )
    }

    /// The address every asset of the release `v<version>` shares, ending in
    /// a slash.
    #[must_use]
    pub fn download_prefix(&self, version: &str) -> String {
        format!(
            "{}/{}/releases/download/v{version}/",
            self.download_base, self.repo
        )
    }

    /// The address of one asset of the release `v<version>`.
    #[must_use]
    pub fn asset_url(&self, version: &str, asset: &str) -> String {
        format!("{}{asset}", self.download_prefix(version))
    }

    /// Whether every request to this source must use TLS: true unless a
    /// custom source says `http`.
    #[must_use]
    pub fn requires_tls(&self) -> bool {
        self.api_base.starts_with("https://") && self.download_base.starts_with("https://")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_addresses_match_the_electron_contract() {
        let source = Source::github();
        assert_eq!(
            source.releases_url(),
            "https://api.github.com/repos/ensemblr-hq/ensemblr/releases?per_page=30"
        );
        assert_eq!(
            source.asset_url("0.3.0", "update-linux-x64.json"),
            "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.0/update-linux-x64.json"
        );
        assert!(source.requires_tls());
    }

    #[test]
    fn a_plain_http_source_does_not_require_tls() {
        let source = Source::custom("http://127.0.0.1:9/", "http://127.0.0.1:9", "o/r");
        assert!(!source.requires_tls());
        assert_eq!(
            source.download_prefix("1.0.0"),
            "http://127.0.0.1:9/o/r/releases/download/v1.0.0/"
        );
    }
}
