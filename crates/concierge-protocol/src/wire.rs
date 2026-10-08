//! How domain types from `concierge-core` go on the wire. The core stays
//! free of serde, so the protocol says here how each one is written.

/// An id as its hyphenated UUID string.
pub(crate) mod id {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(crate) fn serialize<T: Display, S: Serializer>(
        id: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(id)
    }

    pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}

/// An [`ApprovalMode`](concierge_core::ApprovalMode) as `ask` or `auto`.
pub(crate) mod approval_mode {
    use concierge_core::ApprovalMode;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Wire {
        Ask,
        Auto,
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        mode: &ApprovalMode,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match mode {
            ApprovalMode::Ask => Wire::Ask,
            ApprovalMode::Auto => Wire::Auto,
        }
        .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ApprovalMode, D::Error> {
        Ok(match Wire::deserialize(deserializer)? {
            Wire::Ask => ApprovalMode::Ask,
            Wire::Auto => ApprovalMode::Auto,
        })
    }
}

/// An [`AccessLevel`](concierge_core::AccessLevel) in snake case:
/// `sandboxed`, `folder_access`, `home_access` or `full_access`.
pub(crate) mod access_level {
    use concierge_core::AccessLevel;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Wire {
        Sandboxed,
        FolderAccess,
        HomeAccess,
        FullAccess,
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(
        level: &AccessLevel,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match level {
            AccessLevel::Sandboxed => Wire::Sandboxed,
            AccessLevel::FolderAccess => Wire::FolderAccess,
            AccessLevel::HomeAccess => Wire::HomeAccess,
            AccessLevel::FullAccess => Wire::FullAccess,
        }
        .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<AccessLevel, D::Error> {
        Ok(match Wire::deserialize(deserializer)? {
            Wire::Sandboxed => AccessLevel::Sandboxed,
            Wire::FolderAccess => AccessLevel::FolderAccess,
            Wire::HomeAccess => AccessLevel::HomeAccess,
            Wire::FullAccess => AccessLevel::FullAccess,
        })
    }
}
