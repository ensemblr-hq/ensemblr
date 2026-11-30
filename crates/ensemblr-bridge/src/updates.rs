//! Optional version hints exchanged over the Ensemblr Bridge.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The same authenticated hints travel in either direction.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExchangeUpdates {
    /// A version this app has seen in its own feed.
    pub available: Option<String>,
    /// A version this app's user chose to install.
    pub restarting: Option<String>,
}

impl ExchangeUpdates {
    /// Validates both version hints before either can schedule work.
    ///
    /// # Errors
    ///
    /// Either hint exceeds the length limit or is invalid semver.
    pub fn check(&self) -> Result<(), &'static str> {
        if [&self.available, &self.restarting]
            .into_iter()
            .flatten()
            .any(|version| version.len() > 128 || semver::Version::parse(version).is_err())
        {
            return Err("Update hints must be valid semver versions of at most 128 bytes.");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::ExchangeUpdates;

    #[test]
    fn update_exchange_carries_only_optional_versions() {
        let wire = serde_json::json!({"available": "0.3.1", "restarting": "0.3.2"});
        let parsed: ExchangeUpdates = serde_json::from_value(wire.clone()).unwrap();
        assert!(parsed.check().is_ok());
        assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
        assert!(serde_json::from_str::<ExchangeUpdates>(r#"{"force":true}"#).is_err());
        assert!(serde_json::from_str::<ExchangeUpdates>("{}").is_ok());
        let untrusted = ExchangeUpdates {
            available: Some("https://example.test/update".into()),
            restarting: None,
        };
        assert!(untrusted.check().is_err());
    }
}
