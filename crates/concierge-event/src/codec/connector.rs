//! How what a Project, an Automation, a Task or the defaults say about
//! Connectors is written down (ADR 0056).

use std::collections::BTreeMap;

use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting};
use serde::{Deserialize, Serialize};

/// [`ConnectorChoices`] as JSON: `{"named": {"linear": "off"}, "others":
/// "ask"}`, each setting by its word.
///
/// A name or a word this version can't read is left out rather than
/// refused, so choices a newer Concierge wrote on another Machine still
/// read, as far as they can (ADR 0011).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredConnectorChoices {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    named: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    others: Option<String>,
}

impl StoredConnectorChoices {
    pub fn from_choices(choices: &ConnectorChoices) -> Self {
        Self {
            named: choices
                .named()
                .map(|(name, setting)| (name.as_str().to_owned(), setting.word().to_owned()))
                .collect(),
            others: choices.others().map(|setting| setting.word().to_owned()),
        }
    }

    pub fn to_choices(&self) -> ConnectorChoices {
        let named = self.named.iter().filter_map(|(name, word)| {
            Some(ConnectorChange {
                connector: Some(ConnectorName::new(name.as_str()).ok()?),
                setting: Some(ConnectorSetting::from_word(word)?),
            })
        });
        let others = ConnectorChange {
            connector: None,
            setting: self.others.as_deref().and_then(ConnectorSetting::from_word),
        };
        named
            .chain([others])
            .fold(ConnectorChoices::new(), |choices, change| {
                choices.changed(&change)
            })
    }

    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.others.is_none()
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting};
    use serde_json::json;

    use super::StoredConnectorChoices;

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    #[test]
    fn choices_are_written_as_words_and_read_back() {
        let choices =
            ConnectorChoices::only([name("plugin:hm:mailspring")]).changed(&ConnectorChange {
                connector: Some(name("claude.ai Slack")),
                setting: Some(ConnectorSetting::AskFirst),
            });
        let stored = StoredConnectorChoices::from_choices(&choices);
        assert_eq!(
            serde_json::to_value(&stored).unwrap(),
            json!({"named": {"plugin:hm:mailspring": "allowed", "claude.ai Slack": "ask"},
                   "others": "off"})
        );
        assert_eq!(stored.to_choices(), choices);
    }

    #[test]
    fn a_word_or_name_this_version_cant_read_is_left_out() {
        let stored: StoredConnectorChoices = serde_json::from_value(
            json!({"named": {"linear": "sometimes", "": "off", "slack": "off"}, "others": "maybe"}),
        )
        .unwrap();
        let choices = stored.to_choices();
        assert_eq!(choices.get(&name("slack")), Some(ConnectorSetting::Off));
        assert_eq!(choices.get(&name("linear")), None);
        assert_eq!(choices.others(), None);
        assert_eq!(
            serde_json::from_value::<StoredConnectorChoices>(json!({})).unwrap(),
            StoredConnectorChoices::default()
        );
    }
}
