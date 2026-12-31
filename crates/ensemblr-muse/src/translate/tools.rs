//! Muse's tools under the names and inputs the daemons know. The gate's
//! request, the timeline's call and its result all go through here.

use std::path::Path;

use serde_json::Value;

/// The name and input of Muse's call of `tool` with `input`, paths made
/// absolute against `working_directory`. Passes both through until built.
pub(crate) fn canonical(tool: &str, input: &Value, working_directory: &Path) -> (String, Value) {
    let _ = working_directory;
    (tool.to_owned(), input.clone())
}
