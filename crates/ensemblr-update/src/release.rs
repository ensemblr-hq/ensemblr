//! Choosing the release to read from GitHub's answer to
//! `GET /repos/ensemblr-hq/ensemblr/releases?per_page=30`.

use semver::Version;
use serde::Deserialize;

use crate::version;

/// What choosing a release fails with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    /// The answer isn't a JSON list of releases.
    #[error("the release list is malformed: {0}")]
    Malformed(String),
    /// No release is a `v<semver>` tag that is neither a draft nor a
    /// prerelease.
    #[error("no published release carries a version tag")]
    NoRelease,
}

/// One file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseAsset {
    /// The file's name.
    pub name: String,
}

/// The release the updater reads: the highest published version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The tag, `v` and then the version.
    pub tag: String,
    /// The version the tag names.
    pub version: Version,
    /// The files attached to it.
    pub assets: Vec<ReleaseAsset>,
}

/// One entry of the list, as GitHub writes it.
#[derive(Debug, Deserialize)]
struct RawRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

impl Release {
    /// Whether the release carries an asset named `name`.
    #[must_use]
    pub fn has_asset(&self, name: &str) -> bool {
        self.assets.iter().any(|asset| asset.name == name)
    }
}

/// Picks the highest-semver `v*` tag that is neither a draft nor a
/// prerelease. A tag with a semver pre-release part (`v0.4.0-rc.1`) counts as
/// a prerelease whatever GitHub's flag says. An entry that isn't a release, or whose tag isn't `v` and a
/// strict version (`nightly`, say), is skipped rather than failing the pick.
///
/// # Errors
///
/// [`ReleaseError::Malformed`] when `body` isn't a JSON list, and
/// [`ReleaseError::NoRelease`] when no entry qualifies.
pub fn pick(body: &[u8]) -> Result<Release, ReleaseError> {
    let entries: Vec<serde_json::Value> =
        serde_json::from_slice(body).map_err(|error| ReleaseError::Malformed(error.to_string()))?;
    entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<RawRelease>(entry).ok())
        .filter(|raw| !raw.draft && !raw.prerelease)
        .filter_map(|raw| {
            let version = version::parse_tag(&raw.tag_name).ok()?;
            if !version.pre.is_empty() {
                return None;
            }
            Some(Release {
                tag: raw.tag_name,
                version,
                assets: raw.assets,
            })
        })
        .max_by(|a, b| a.version.cmp_precedence(&b.version))
        .ok_or(ReleaseError::NoRelease)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One list entry as GitHub writes it.
    fn entry(tag: &str, draft: bool, prerelease: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{prerelease},"assets":[{{"name":"update-darwin-arm64.json"}}]}}"#
        )
    }

    /// A list of `entries`.
    fn list(entries: &[String]) -> Vec<u8> {
        format!("[{}]", entries.join(",")).into_bytes()
    }

    #[test]
    fn the_highest_semver_wins_over_list_order() {
        let body = list(&[
            entry("v0.9.0", false, false),
            entry("v0.10.0", false, false),
            entry("v0.2.6", false, false),
        ]);
        let release = pick(&body).expect("a release");
        assert_eq!(release.tag, "v0.10.0");
        assert!(release.has_asset("update-darwin-arm64.json"));
        assert!(!release.has_asset("update-linux-x64.json"));
    }

    #[test]
    fn drafts_prereleases_and_other_tags_are_skipped() {
        let body = list(&[
            entry("v9.0.0", true, false),
            entry("v8.0.0", false, true),
            entry("nightly", false, false),
            entry("0.7.0", false, false),
            entry("v0.3.0", false, false),
        ]);
        assert_eq!(pick(&body).expect("a release").tag, "v0.3.0");
    }

    #[test]
    fn a_tag_with_a_prerelease_part_is_skipped_even_when_github_does_not_flag_it() {
        let body = list(&[
            entry("v0.4.0-rc.1", false, false),
            entry("v0.3.0", false, false),
        ]);
        assert_eq!(pick(&body).expect("a release").tag, "v0.3.0");
        assert_eq!(
            pick(&list(&[entry("v0.4.0-rc.1", false, false)])),
            Err(ReleaseError::NoRelease)
        );
    }

    #[test]
    fn an_unreadable_entry_does_not_hide_the_rest() {
        let body = format!(
            r#"[{{"tag_name":"v1.0.0"}},{}]"#,
            entry("v0.3.0", false, false)
        );
        assert_eq!(pick(body.as_bytes()).expect("a release").tag, "v0.3.0");
    }

    #[test]
    fn no_qualifying_release_is_a_typed_error() {
        assert_eq!(pick(b"[]"), Err(ReleaseError::NoRelease));
        assert_eq!(
            pick(&list(&[entry("v1.0.0", true, false)])),
            Err(ReleaseError::NoRelease)
        );
    }

    #[test]
    fn something_that_is_not_a_list_is_malformed() {
        assert!(matches!(
            pick(b"{\"message\":\"rate limited\"}"),
            Err(ReleaseError::Malformed(_))
        ));
        assert!(matches!(pick(b"<html>"), Err(ReleaseError::Malformed(_))));
    }
}
