//! How domain types from `concierge-core` go on the wire. The core stays
//! free of serde, so the protocol says here how each one is written.

use concierge_core::{
    AccessLevel, ApprovalMode, AskReason, ConnectorKind, ConnectorSetting, OutputChange,
};
use serde::{Deserialize, Serialize};

pub(crate) use ensemblr_base::serde_text::{id, opt_id as optional_id, texts as ids};

/// An [`OutputChange`](concierge_core::OutputChange) as `created` or
/// `changed`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "OutputChange", rename_all = "snake_case")]
pub(crate) enum OutputChangeWire {
    Created,
    Changed,
}
pub(crate) use OutputChangeWire as output_change;

/// An [`ApprovalMode`](concierge_core::ApprovalMode) as `ask`, `auto` or
/// `never_ask`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "ApprovalMode", rename_all = "snake_case")]
pub(crate) enum ApprovalModeWire {
    Ask,
    Auto,
    NeverAsk,
}
pub(crate) use ApprovalModeWire as approval_mode;

/// An [`AskReason`](concierge_core::AskReason) in snake case:
/// `approval_mode`, `permanent_delete`, `outside_access_level` or
/// `connector_asks_first`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "AskReason", rename_all = "snake_case")]
pub(crate) enum AskReasonWire {
    ApprovalMode,
    PermanentDelete,
    OutsideAccessLevel,
    ConnectorAsksFirst,
}
pub(crate) use AskReasonWire as ask_reason;

/// An [`AccessLevel`](concierge_core::AccessLevel) in snake case:
/// `sandboxed`, `folder_access`, `home_access` or `full_access`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "AccessLevel", rename_all = "snake_case")]
pub(crate) enum AccessLevelWire {
    Sandboxed,
    FolderAccess,
    HomeAccess,
    FullAccess,
}
pub(crate) use AccessLevelWire as access_level;

/// An optional [`ApprovalMode`](concierge_core::ApprovalMode) as `ask`,
/// `auto`, `never_ask` or `null`.
pub(crate) mod optional_approval_mode {
    use concierge_core::ApprovalMode;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Wire(#[serde(with = "super::approval_mode")] ApprovalMode);

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        mode: &Option<ApprovalMode>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        mode.map(Wire).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<ApprovalMode>, D::Error> {
        Ok(Option::<Wire>::deserialize(deserializer)?.map(|Wire(mode)| mode))
    }
}

/// An optional [`AccessLevel`](concierge_core::AccessLevel) in snake case,
/// or `null`.
pub(crate) mod optional_access_level {
    use concierge_core::AccessLevel;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Wire(#[serde(with = "super::access_level")] AccessLevel);

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        level: &Option<AccessLevel>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        level.map(Wire).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<AccessLevel>, D::Error> {
        Ok(Option::<Wire>::deserialize(deserializer)?.map(|Wire(level)| level))
    }
}

/// A [`Grant`](concierge_core::Grant) in snake case: `browser_control` or
/// `computer_use`.
pub(crate) mod grant {
    use concierge_core::Grant;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub(super) enum Wire {
        BrowserControl,
        ComputerUse,
    }

    impl From<Grant> for Wire {
        fn from(grant: Grant) -> Self {
            match grant {
                Grant::BrowserControl => Self::BrowserControl,
                Grant::ComputerUse => Self::ComputerUse,
            }
        }
    }

    impl From<Wire> for Grant {
        fn from(wire: Wire) -> Self {
            match wire {
                Wire::BrowserControl => Self::BrowserControl,
                Wire::ComputerUse => Self::ComputerUse,
            }
        }
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        grant: &Grant,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Wire::from(*grant).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Grant, D::Error> {
        Ok(Wire::deserialize(deserializer)?.into())
    }
}

/// A list of [`Grant`](concierge_core::Grant)s, each written as in [`grant`].
pub(crate) mod grants {
    use concierge_core::Grant;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::grant::Wire;

    pub(crate) fn serialize<S: Serializer>(
        grants: &[Grant],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        grants
            .iter()
            .copied()
            .map(Wire::from)
            .collect::<Vec<_>>()
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Grant>, D::Error> {
        Ok(Vec::<Wire>::deserialize(deserializer)?
            .into_iter()
            .map(Grant::from)
            .collect())
    }
}

/// An optional list of [`Grant`](concierge_core::Grant)s, each written as
/// in [`grant`], or `null`. Absent and `null` are both `None`; `[]` is an
/// empty list.
pub(crate) mod optional_grants {
    use concierge_core::Grant;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::grant::Wire;

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        grants: &Option<Vec<Grant>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        grants
            .as_ref()
            .map(|grants| grants.iter().copied().map(Wire::from).collect::<Vec<_>>())
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<Grant>>, D::Error> {
        Ok(Option::<Vec<Wire>>::deserialize(deserializer)?
            .map(|grants| grants.into_iter().map(Grant::from).collect()))
    }
}

/// An optional [`ThinkingLevel`](concierge_core::ThinkingLevel) as Claude
/// Code's word for it, `low` to `max`, or `null` for Claude Code's
/// default.
pub(crate) mod optional_thinking_level {
    use concierge_core::ThinkingLevel;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        level: &Option<ThinkingLevel>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        level.map(ThinkingLevel::word).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<ThinkingLevel>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|word| {
                ThinkingLevel::from_word(&word)
                    .ok_or_else(|| D::Error::custom(format!("{word:?} isn't a thinking level")))
            })
            .transpose()
    }
}

/// A [`Harness`](concierge_core::Harness) as its word: `claude-code`,
/// `codex` or `pi`.
pub(crate) mod harness {
    use concierge_core::Harness;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        harness: &Harness,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        harness.word().serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Harness, D::Error> {
        let word = String::deserialize(deserializer)?;
        Harness::from_word(&word)
            .ok_or_else(|| D::Error::custom(format!("{word:?} isn't a harness")))
    }
}

/// An optional [`Harness`](concierge_core::Harness) as its word, or `null`
/// for the default.
pub(crate) mod optional_harness {
    use concierge_core::Harness;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        harness: &Option<Harness>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        harness.map(Harness::word).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Harness>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|word| {
                Harness::from_word(&word)
                    .ok_or_else(|| D::Error::custom(format!("{word:?} isn't a harness")))
            })
            .transpose()
    }
}

/// A list of [`Harness`](concierge_core::Harness)es as their words. A word
/// this version doesn't know is left out, so a newer Harness never spoils
/// the rest.
pub(crate) mod harnesses {
    use concierge_core::Harness;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        harnesses: &[Harness],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        harnesses
            .iter()
            .map(|harness| harness.word())
            .collect::<Vec<_>>()
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Harness>, D::Error> {
        Ok(Vec::<String>::deserialize(deserializer)?
            .iter()
            .filter_map(|word| Harness::from_word(word))
            .collect())
    }
}

/// An optional list of [`ThinkingLevel`](concierge_core::ThinkingLevel)s
/// as Claude Code's words, or `null`. Absent and `null` are both `None`;
/// `[]` is an empty list. A word this version doesn't know is left out, so
/// a newer level never spoils the rest.
pub(crate) mod optional_thinking_levels {
    use concierge_core::ThinkingLevel;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        levels: &Option<Vec<ThinkingLevel>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        levels
            .as_ref()
            .map(|levels| levels.iter().map(|level| level.word()).collect::<Vec<_>>())
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<ThinkingLevel>>, D::Error> {
        Ok(
            Option::<Vec<String>>::deserialize(deserializer)?.map(|words| {
                words
                    .iter()
                    .filter_map(|word| ThinkingLevel::from_word(word))
                    .collect()
            }),
        )
    }
}

/// A [`ConnectorSetting`](concierge_core::ConnectorSetting) by its word:
/// `allowed`, `ask` or `off`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "ConnectorSetting", rename_all = "snake_case")]
pub(crate) enum ConnectorSettingWire {
    Allowed,
    #[serde(rename = "ask")]
    AskFirst,
    Off,
}
pub(crate) use ConnectorSettingWire as connector_setting;

/// An optional [`ConnectorSetting`](concierge_core::ConnectorSetting) by
/// its word, or `null`.
pub(crate) mod optional_connector_setting {
    use concierge_core::ConnectorSetting;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Wire(#[serde(with = "super::connector_setting")] ConnectorSetting);

    #[expect(
        clippy::ref_option,
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        setting: &Option<ConnectorSetting>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        setting.map(Wire).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<ConnectorSetting>, D::Error> {
        Ok(Option::<Wire>::deserialize(deserializer)?.map(|Wire(setting)| setting))
    }
}

/// A [`ConnectorKind`](concierge_core::ConnectorKind) in snake case:
/// `online_service`, `app_on_this_computer` or `program_on_this_computer`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "ConnectorKind", rename_all = "snake_case")]
pub(crate) enum ConnectorKindWire {
    OnlineService,
    AppOnThisComputer,
    ProgramOnThisComputer,
}
pub(crate) use ConnectorKindWire as connector_kind;

/// An [`AccountChoice`](concierge_core::AccountChoice) as `this-machine`
/// or the Account's id (ADR 0097).
pub(crate) mod account_choice {
    use concierge_core::AccountChoice;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::placement::{account_choice_word, parse_account_choice};

    pub(crate) fn serialize<S: Serializer>(
        choice: &AccountChoice,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&account_choice_word(*choice))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<AccountChoice, D::Error> {
        let word = String::deserialize(deserializer)?;
        parse_account_choice(&word)
            .ok_or_else(|| D::Error::custom(format!("{word:?} isn't an Account")))
    }

    /// This Machine only, for a field a daemon from before Accounts left
    /// out.
    pub(crate) const fn this_machine_only() -> AccountChoice {
        AccountChoice::ThisMachineOnly
    }
}

/// An optional [`AccountChoice`](concierge_core::AccountChoice), as
/// [`account_choice`] writes one, or `null` for the default.
pub(crate) mod optional_account_choice {
    use concierge_core::AccountChoice;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        choice: &Option<AccountChoice>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire(#[serde(with = "super::account_choice")] AccountChoice);
        choice.map(Wire).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<AccountChoice>, D::Error> {
        #[derive(Deserialize)]
        struct Wire(#[serde(with = "super::account_choice")] AccountChoice);
        Ok(Option::<Wire>::deserialize(deserializer)?.map(|Wire(choice)| choice))
    }
}
