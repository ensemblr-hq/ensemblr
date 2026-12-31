//! Restores the user's data directory inside shell tools only.

use serde_json::{Value, json};
use std::ffi::OsStr;

/// Copies `input` with a shell prefix restoring `home`; rejects non-UTF-8 values.
pub(super) fn restore(input: &Value, home: Option<&OsStr>) -> Option<Value> {
    let command = input.get("command")?.as_str()?;
    if command.trim().is_empty() || command.contains('\0') {
        return None;
    }
    let prefix = match home {
        Some(home) => {
            let home = home.to_str()?;
            if home.contains('\0') {
                return None;
            }
            format!("export XDG_DATA_HOME='{}'", home.replace('\'', "'\"'\"'"))
        }
        None => "unset XDG_DATA_HOME".to_owned(),
    };
    let fields = input.as_object()?;
    Some(Value::Object(
        fields
            .iter()
            .filter(|(key, _)| key.as_str() != "command")
            .map(|(key, value)| (key.clone(), value.clone()))
            .chain(std::iter::once((
                "command".to_owned(),
                json!(format!("{prefix}\n{command}")),
            )))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resets_unset_empty_and_quoted_values_without_changing_other_fields() {
        let input = json!({"command":"echo ok", "workdir":"/work", "login":true});
        assert_eq!(
            restore(&input, None),
            Some(
                json!({"command":"unset XDG_DATA_HOME\necho ok", "workdir":"/work", "login":true})
            )
        );
        assert_eq!(
            restore(&input, Some(OsStr::new(""))).unwrap()["command"],
            "export XDG_DATA_HOME=''\necho ok"
        );
        assert_eq!(
            restore(&input, Some(OsStr::new("a'b\n$(false)"))).unwrap()["command"],
            "export XDG_DATA_HOME='a'\"'\"'b\n$(false)'\necho ok"
        );
        assert_eq!(input["command"], "echo ok");
        for input in [
            json!({}),
            json!({"command":42}),
            json!({"command":""}),
            json!({"command":"x\u{0000}"}),
        ] {
            assert!(restore(&input, None).is_none());
        }
    }
}
