//! A turn of the fake `claude` that writes its session's transcript and
//! files in the Scratch, for the tests of what syncs.

use std::fmt::Write as _;
use std::path::Path;

use super::HANDSHAKE;

/// What starts a turn: the init line.
pub(crate) const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// What ends it.
pub(crate) const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{session_id}}\"}\n";

/// The shell that finds this `claude`'s transcript, in `$t`: the entry of
/// the directory it runs in, and the session it was started with.
pub(crate) const FIND_TRANSCRIPT: &str = "t=\"$HOME/.claude/projects/$(pwd -P | sed 's/[^A-Za-z0-9]/-/g')/$(sed -n 's/^--session-id=//p;s/^--resume=//p' \"$FAKE_CLAUDE_ARGS\").jsonl\"";

/// A turn that copies the transcript it finds when it starts to `seen`,
/// writes `files` into `scratch` and appends a line saying `marker` to the
/// transcript, as Claude Code would.
pub(crate) fn turn(scratch: &Path, files: &[(&str, &str)], marker: &str, seen: &Path) -> String {
    let mut steps = format!("{HANDSHAKE}<\n{INIT}");
    writeln!(
        steps,
        "run {FIND_TRANSCRIPT}; cat \"$t\" > '{}' 2>/dev/null; mkdir -p \"$(dirname \"$t\")\"; echo '{{\"turn\":\"{marker}\"}}' >> \"$t\"",
        seen.display()
    )
    .unwrap();
    for (name, text) in files {
        let path = scratch.join(name);
        writeln!(
            steps,
            "run mkdir -p '{}' && printf '%s' '{text}' > '{}'",
            path.parent().unwrap().display(),
            path.display()
        )
        .unwrap();
    }
    steps.push_str(RESULT);
    steps
}
