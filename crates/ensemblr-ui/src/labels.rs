//! The names of the shared domain types, in the language on screen. Their
//! `Display` is English, for logs and the wire; every label a UI draws for
//! one comes from here (ADR 0212).

use ensemblr_base::{AccessLevel, ConnectorSetting, Grant, ThinkingLevel};

use crate::words::tr;

/// A Connector setting's name.
///
/// # Arguments
/// * `setting` - The setting to name.
///
/// # Returns
/// Allowed, Ask first or Off, in the language on screen.
#[must_use]
pub fn connector_setting(setting: ConnectorSetting) -> &'static str {
    match setting {
        ConnectorSetting::Allowed => tr("ui-setting-allowed"),
        ConnectorSetting::AskFirst => tr("ui-setting-ask-first"),
        ConnectorSetting::Off => tr("ui-setting-off"),
    }
}

/// An Access level's name.
///
/// # Arguments
/// * `level` - The level to name.
///
/// # Returns
/// Its name in the language on screen.
#[must_use]
pub fn access_level(level: AccessLevel) -> &'static str {
    match level {
        AccessLevel::Sandboxed => tr("ui-access-sandboxed"),
        AccessLevel::FolderAccess => tr("ui-access-folder-access"),
        AccessLevel::HomeAccess => tr("ui-access-home-access"),
        AccessLevel::FullAccess => tr("ui-access-full-access"),
    }
}

/// A Grant's name.
///
/// # Arguments
/// * `grant` - The Grant to name.
///
/// # Returns
/// Its name in the language on screen.
#[must_use]
pub fn grant(grant: Grant) -> &'static str {
    match grant {
        Grant::BrowserControl => tr("ui-grant-browser-control"),
        Grant::ComputerUse => tr("ui-grant-computer-use"),
    }
}

/// A thinking level's name.
///
/// # Arguments
/// * `level` - The level to name.
///
/// # Returns
/// Its name in the language on screen.
#[must_use]
pub fn thinking_level(level: ThinkingLevel) -> &'static str {
    match level {
        ThinkingLevel::Low => tr("ui-thinking-low"),
        ThinkingLevel::Medium => tr("ui-thinking-medium"),
        ThinkingLevel::High => tr("ui-thinking-high"),
        ThinkingLevel::Xhigh => tr("ui-thinking-extra-high"),
        ThinkingLevel::Max => tr("ui-thinking-max"),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_base::{AccessLevel, ConnectorSetting, Grant, ThinkingLevel};

    #[test]
    fn english_names_match_the_display_of_each_type() {
        for setting in ConnectorSetting::ALL {
            assert_eq!(super::connector_setting(setting), setting.to_string());
        }
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
            AccessLevel::FullAccess,
        ] {
            assert_eq!(super::access_level(level), level.to_string());
        }
        for each in [Grant::BrowserControl, Grant::ComputerUse] {
            assert_eq!(super::grant(each), each.to_string());
        }
        for level in ThinkingLevel::ALL {
            assert_eq!(super::thinking_level(level), level.to_string());
        }
    }
}
