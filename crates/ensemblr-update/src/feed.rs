//! The feed document: Ensemblr 0.2's Squirrel-shaped JSON, frozen forever
//! (ADR 0220). One per release, platform and architecture.

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::source::Source;
use crate::target::{App, Target};
use crate::version::{self, VersionError};

/// What a feed document, or the lack of one, fails with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FeedError {
    /// The release has no document for this app and target, which would
    /// strand every installed copy.
    #[error("the release has no feed document `{name}`")]
    Missing {
        /// The document's asset name.
        name: String,
    },
    /// The bytes aren't JSON of the document's shape.
    #[error("the feed document is malformed: {0}")]
    Malformed(String),
    /// `name` isn't a strict version.
    #[error("the feed document's name is not a version")]
    Name(#[from] VersionError),
    /// `url` isn't an address.
    #[error("the feed document's url is not an address: {0}")]
    Url(String),
    /// `pub_date` isn't RFC 3339 in UTC.
    #[error("the feed document's pub_date is not RFC 3339 in UTC: {0}")]
    PubDate(String),
    /// The document's `name` isn't the version of the release it came from.
    #[error("the feed document says {name}, but its release is {tag}")]
    NameMismatch {
        /// The release's tag.
        tag: String,
        /// The document's `name`.
        name: String,
    },
    /// `url` isn't the expected asset of the same release.
    #[error("the feed document's url is `{found}`, not `{expected}`")]
    WrongAsset {
        /// The address the release's version, app and target call for.
        expected: String,
        /// The address the document holds.
        found: String,
    },
}

/// The document, its fields in the order Ensemblr 0.2 writes them.
///
/// `name` is the version without a `v`, `url` an asset of the same release,
/// `pub_date` RFC 3339 in UTC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedDocument {
    /// Where the artifact is.
    pub url: String,
    /// The version the artifact holds, without a `v`.
    pub name: String,
    /// The release notes.
    pub notes: String,
    /// When the release was made.
    pub pub_date: String,
}

impl FeedDocument {
    /// Builds the document for `app`'s release `version` and `target`, the
    /// writer the release workflow runs. `pub_date` defaults to now.
    ///
    /// # Errors
    ///
    /// [`FeedError::Name`] when `version` isn't a strict version.
    pub fn for_release(
        source: &Source,
        app: App,
        version: &str,
        target: Target,
        notes: &str,
        pub_date: Option<DateTime<Utc>>,
    ) -> Result<Self, FeedError> {
        version::parse(version)?;
        let url = source.asset_url(version, &app.artifact_name(version, target));
        let pub_date = pub_date
            .unwrap_or_else(Utc::now)
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        Ok(Self {
            url,
            name: version.to_owned(),
            notes: notes.to_owned(),
            pub_date,
        })
    }

    /// Reads and validates a document fetched from a release.
    ///
    /// # Errors
    ///
    /// [`FeedError::Malformed`] when `bytes` isn't the document's JSON, and
    /// whatever [`FeedDocument::validate`] says otherwise.
    pub fn parse(bytes: &[u8]) -> Result<Self, FeedError> {
        let document: Self = serde_json::from_slice(bytes)
            .map_err(|error| FeedError::Malformed(error.to_string()))?;
        document.validate()?;
        Ok(document)
    }

    /// Checks each field's form: a strict version in `name`, an address in
    /// `url`, RFC 3339 in UTC in `pub_date`.
    ///
    /// # Errors
    ///
    /// The [`FeedError`] of the first field that is wrong.
    pub fn validate(&self) -> Result<(), FeedError> {
        version::parse(&self.name)?;
        Url::parse(&self.url).map_err(|error| FeedError::Url(error.to_string()))?;
        let date = DateTime::parse_from_rfc3339(&self.pub_date)
            .map_err(|error| FeedError::PubDate(error.to_string()))?;
        if date.offset().local_minus_utc() != 0 {
            return Err(FeedError::PubDate(self.pub_date.clone()));
        }
        Ok(())
    }

    /// Checks that `url` is exactly the artifact `app` ships for `target` in
    /// the release `v<name>`, so a document can't send a check to another
    /// release, another host or another file.
    ///
    /// # Errors
    ///
    /// [`FeedError::WrongAsset`] when it is anything else, and
    /// [`FeedError::Name`] when `name` isn't a strict version.
    pub fn check_asset(&self, source: &Source, app: App, target: Target) -> Result<(), FeedError> {
        version::parse(&self.name)?;
        let expected = source.asset_url(&self.name, &app.artifact_name(&self.name, target));
        if self.url == expected {
            Ok(())
        } else {
            Err(FeedError::WrongAsset {
                expected,
                found: self.url.clone(),
            })
        }
    }

    /// The document as the release publishes it: two-space JSON in the
    /// fields' order, with a newline at the end. A document of strings
    /// always serialises.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
        text.push('\n');
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::{Arch, Platform};

    const ELECTRON_MAC: &str = include_str!("../tests/fixtures/update-darwin-arm64.json");
    const ELECTRON_LINUX: &str = include_str!("../tests/fixtures/update-linux-x64.json");

    /// The macOS arm64 target.
    fn mac() -> Target {
        Target::new(Platform::Darwin, Arch::Arm64).expect("shipped")
    }

    /// A document that passes every check, for a test to break one field of.
    fn good() -> FeedDocument {
        FeedDocument::for_release(
            &Source::github(),
            App::Ensemblr,
            "0.3.0",
            mac(),
            "notes",
            DateTime::parse_from_rfc3339("2026-12-01T10:00:00Z")
                .ok()
                .map(|date| date.with_timezone(&Utc)),
        )
        .expect("valid")
    }

    #[test]
    fn electron_zero_two_six_documents_parse_and_survive_a_round_trip() {
        for sample in [ELECTRON_MAC, ELECTRON_LINUX] {
            let document = FeedDocument::parse(sample.as_bytes()).expect("0.2.6 sample");
            assert_eq!(document.name, "0.2.6");
            assert_eq!(document.to_json(), sample);
        }
    }

    #[test]
    fn keys_come_out_in_electron_order() {
        let json = good().to_json();
        let at = |key: &str| json.find(&format!("\"{key}\"")).expect("key present");
        assert!(at("url") < at("name") && at("name") < at("notes") && at("notes") < at("pub_date"));
        assert!(json.ends_with("}\n"));
    }

    #[test]
    fn the_writer_builds_the_contract_shape() {
        let document = good();
        assert_eq!(
            document.url,
            "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.0/Ensemblr-0.3.0-darwin-arm64.zip"
        );
        assert_eq!(document.pub_date, "2026-12-01T10:00:00Z");
        assert_eq!(
            document.check_asset(&Source::github(), App::Ensemblr, mac()),
            Ok(())
        );
    }

    #[test]
    fn a_loose_version_cannot_be_written() {
        let error =
            FeedDocument::for_release(&Source::github(), App::Ensemblr, "v0.3.0", mac(), "", None);
        assert!(matches!(error, Err(FeedError::Name(_))));
    }

    #[test]
    fn a_malformed_document_is_a_typed_error() {
        assert!(matches!(
            FeedDocument::parse(b"<html>404</html>"),
            Err(FeedError::Malformed(_))
        ));
        assert!(matches!(
            FeedDocument::parse(br#"{"url": "https://x.test/a"}"#),
            Err(FeedError::Malformed(_))
        ));
    }

    #[test]
    fn each_field_is_checked() {
        let mut bad_name = good();
        bad_name.name = "latest".to_owned();
        assert!(matches!(bad_name.validate(), Err(FeedError::Name(_))));

        let mut bad_url = good();
        bad_url.url = "not an address".to_owned();
        assert!(matches!(bad_url.validate(), Err(FeedError::Url(_))));

        let mut bad_date = good();
        bad_date.pub_date = "yesterday".to_owned();
        assert!(matches!(bad_date.validate(), Err(FeedError::PubDate(_))));

        let mut local_date = good();
        local_date.pub_date = "2026-12-01T10:00:00+02:00".to_owned();
        assert!(matches!(local_date.validate(), Err(FeedError::PubDate(_))));
    }

    /// Rejects feed URLs outside the expected app, version and release source.
    #[test]
    fn a_url_to_another_asset_or_release_or_host_is_refused() {
        let source = Source::github();
        for url in [
            "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.0/EnsemblrConcierge-0.3.0-darwin-arm64.zip",
            "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.2.9/Ensemblr-0.3.0-darwin-arm64.zip",
            "https://evil.test/ensemblr-hq/ensemblr/releases/download/v0.3.0/Ensemblr-0.3.0-darwin-arm64.zip",
        ] {
            let mut document = good();
            document.url = url.to_owned();
            assert!(
                matches!(
                    document.check_asset(&source, App::Ensemblr, mac()),
                    Err(FeedError::WrongAsset { .. })
                ),
                "{url}"
            );
        }
    }
}
