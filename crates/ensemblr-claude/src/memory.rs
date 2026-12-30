//! Claude Code's native memory switches.

use std::borrow::Cow;

use ensemblr_harness::SpawnSettings;
use serde_json::{Map, Value};

/// Disables auto memory in `settings`, preserving other keys and environment values.
pub fn turn_memory_off(settings: &mut Map<String, Value>) {
    settings.insert("autoMemoryEnabled".to_owned(), Value::Bool(false));
    let env = settings
        .entry("env")
        .or_insert_with(|| Value::Object(Map::new()));
    if !env.is_object() {
        *env = Value::Object(Map::new());
    }
    if let Some(env) = env.as_object_mut() {
        env.insert(
            "CLAUDE_CODE_DISABLE_AUTO_MEMORY".to_owned(),
            Value::String("1".to_owned()),
        );
    }
}

/// Returns `settings` with native memory disabled in inline JSON; file settings are caller-owned.
pub(crate) fn applied(settings: &SpawnSettings) -> Cow<'_, SpawnSettings> {
    if settings.native_memory {
        return Cow::Borrowed(settings);
    }
    let Ok(Value::Object(mut object)) =
        serde_json::from_str(settings.settings.as_deref().unwrap_or("{}"))
    else {
        return Cow::Borrowed(settings);
    };
    turn_memory_off(&mut object);
    Cow::Owned(SpawnSettings {
        settings: Some(Value::Object(object).to_string()),
        ..settings.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn memory_off_preserves_ask_rules_and_environment() {
        let settings = SpawnSettings {
            native_memory: false,
            settings: Some(json!({"permissions":{"ask":["Read"]},"env":{"KEEP":"yes","CLAUDE_CODE_DISABLE_AUTO_MEMORY":"0"}}).to_string()),
            ..SpawnSettings::new("/work")
        };
        let off = applied(&settings);
        let asked = crate::command::asking_about_bash(&off).unwrap();
        let value: Value = serde_json::from_str(asked.settings.as_deref().unwrap()).unwrap();
        assert_eq!(value["autoMemoryEnabled"], false);
        assert_eq!(
            value["env"],
            json!({"KEEP":"yes","CLAUDE_CODE_DISABLE_AUTO_MEMORY":"1"})
        );
        assert_eq!(value["permissions"]["ask"], json!(["Read", "Bash"]));
        let on = SpawnSettings {
            native_memory: true,
            ..settings
        };
        assert!(matches!(applied(&on), Cow::Borrowed(_)));
    }

    #[test]
    fn settings_files_are_left_to_the_caller() {
        let settings = SpawnSettings {
            native_memory: false,
            settings: Some("/sandbox/settings.json".to_owned()),
            ..SpawnSettings::new("/work")
        };
        assert!(matches!(applied(&settings), Cow::Borrowed(_)));
    }
}
