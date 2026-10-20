//! Commands that used to hide a delete from the reader, or ask when they
//! shouldn't.

use concierge_core::ActionKind;

use super::super::{allows_for_task, shell};
use super::{Task, bash};

/// How Claude Code writes a commit message.
const COMMIT: &str = "git commit -m \"$(cat <<'EOF'\nfix: don't keep temp files\n\n1) one item\n2) another (with parentheses)\nEOF\n)\"";

#[test]
fn a_commit_message_from_a_here_document_stays_a_shell_command() {
    assert_eq!(bash(COMMIT), ActionKind::ShellCommand);
}

#[test]
fn a_here_document_in_a_substitution_does_not_hide_what_follows() {
    for command in [
        format!("{COMMIT}\ncd /etc && rm -rf x"),
        "msg=\"$(cat <<'EOF'\ndon't\nEOF\n)\"; rm -rf ~/y".to_owned(),
        "x=$(cat <<EOF\n1) item\nEOF\n); rm -rf ~/y".to_owned(),
    ] {
        assert_eq!(bash(&command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_script_filled_in_by_find_or_xargs_touches_something_unknown() {
    let task = Task::new();
    for command in [
        "find / -name '*.log' -exec sh -c 'rm \"{}\"' \\;",
        "ls ~ | xargs -I{} sh -c 'rm -rf \"{}\"'",
        "ls ~ | xargs -I{} bash -c 'rm -rf {}'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_shell_option_with_a_value_is_not_taken_for_a_script_file() {
    for command in [
        "bash -euo pipefail -c 'rm -rf ~/x'",
        "bash -eo pipefail -c 'rm -rf ~/x'",
        "bash -o pipefail -c 'rm -rf ~/x'",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_program_named_by_an_expansion_is_read_for_its_deleting_words() {
    let task = Task::new();
    for command in [
        "$SUDO rm -rf /opt/x",
        "\"$@\" rm -rf /opt/x",
        "env \"PATH=$PATH\" rm -rf ~/x",
        "sudo 'HOME=/tmp' rm -rf /opt/x",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn programs_that_run_a_script_or_command_are_read() {
    for command in [
        "trap 'rm -f ~/lock' EXIT",
        "git submodule foreach git clean -xfd",
        "git submodule foreach --recursive 'rm -rf build'",
        "git rebase -x 'rm -rf build' main",
        "git rebase --exec='rm -rf build' main",
        "git bisect run rm -rf build",
        "fish -c 'rm -rf ~/x'",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
    assert_eq!(bash("trap - EXIT"), ActionKind::ShellCommand);
    assert_eq!(
        bash("git submodule update --init"),
        ActionKind::ShellCommand
    );
}

#[test]
fn a_plain_brace_list_in_a_path_is_expanded_before_it_is_judged() {
    let task = Task::new();

    assert_eq!(task.sort("rm -rf .work/{a,b}"), ActionKind::ShellCommand);
    assert_eq!(
        task.sort("rm -rf {notes.md,.work/c}"),
        ActionKind::ShellCommand
    );
    assert_eq!(
        task.sort("rm -rf .work/{a,../../x}"),
        ActionKind::PermanentDelete
    );
    assert_eq!(task.sort("rm -rf ~/{a,b}"), ActionKind::PermanentDelete);
}

#[test]
fn an_unreadable_script_is_never_offered_for_the_rest_of_the_task() {
    let nested = format!("echo {}x{}", "$(echo ".repeat(12), ")".repeat(12));

    let found = shell::deletes(&nested, None, None);

    let first = found.first().map(|delete| delete.deleter.as_str());
    assert_eq!(first, Some(shell::UNREADABLE));
    assert!(!allows_for_task(shell::UNREADABLE));
    assert!(allows_for_task("rm"));
}

#[test]
fn rimraf_and_package_runners_are_read_like_rm() {
    let task = Task::new();
    for command in [
        "rimraf ~/x",
        "npx rimraf ~/x",
        "npx --yes rimraf ~/x",
        "pnpm dlx rimraf ~/x",
        "yarn dlx rimraf ~/x",
        "bunx rimraf ~/x",
        "npx -c 'rm -rf ~/x'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
    for command in ["npx rimraf .work/tmp", "pnpm dlx rimraf .work/tmp"] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_case_pattern_does_not_end_the_subshell_it_is_in() {
    let task = Task::new();

    assert_eq!(
        task.sort("(cd / && case 1 in 1) ;; esac && rm -rf boot2)"),
        ActionKind::PermanentDelete
    );
    // A pattern written `(1)` opens and closes nothing.
    assert_eq!(
        task.sort("(cd .work && case 1 in (1) ls ;; esac && rm -rf tmp)"),
        ActionKind::ShellCommand
    );
}

#[test]
fn many_shells_reading_a_pipe_count_the_command_once() {
    let command = "echo 'rm x' | sh; echo 'rm y' | sh; echo 'rm z' | bash";

    let deletes = shell::deletes(command, None, None);

    assert_eq!(deletes.len(), 1);
}
