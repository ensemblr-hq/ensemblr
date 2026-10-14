//! The start time from `/proc/<pid>/stat`: its 22nd field, in clock ticks
//! since boot.

use std::fs;

/// The start time of `pid`, from its `/proc` entry.
pub(super) fn read(pid: u32) -> Option<String> {
    parse(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// The 22nd field of a `/proc/<pid>/stat` line. The command name in the
/// second field is in parentheses and may hold spaces and parentheses, so
/// the fields are counted from the last `)`.
fn parse(stat: &str) -> Option<String> {
    let after_command = stat.get(stat.rfind(')')? + 1..)?;
    // The first field after the command is the 3rd, the state.
    after_command
        .split_whitespace()
        .nth(22 - 3)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_time_is_the_22nd_field() {
        let stat = "4242 (claude) S 1 4242 4242 0 -1 4194560 1 0 0 0 1 2 0 0 20 0 9 0 \
                    123456 1000 200 18446744073709551615 0 0 0";

        assert_eq!(parse(stat).as_deref(), Some("123456"));
    }

    #[test]
    fn a_command_name_with_spaces_and_parentheses_doesnt_shift_the_fields() {
        let stat = "4242 (a b) c) S 1 4242 4242 0 -1 4194560 1 0 0 0 1 2 0 0 20 0 9 0 \
                    777 1000 200 18446744073709551615 0 0 0";

        assert_eq!(parse(stat).as_deref(), Some("777"));
    }

    #[test]
    fn a_line_that_is_cut_short_has_no_start_time() {
        assert_eq!(parse("4242 (claude) S 1 4242"), None);
        assert_eq!(parse("garbage"), None);
    }
}
