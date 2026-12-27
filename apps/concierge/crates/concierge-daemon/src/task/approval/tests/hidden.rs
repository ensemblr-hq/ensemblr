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

#[test]
fn a_here_document_body_after_the_substitution_it_starts_in_is_data() {
    for command in [
        "x=$(cat <<'EOF')\ndon't\nEOF\nrm -rf ~/y",
        "x=\"$(cat <<'EOF')\"\ndon't\nEOF\nrm -rf ~/y",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
    assert_eq!(
        bash("x=$(cat <<'EOF')\ndon't rm -rf ~/y\nEOF\necho \"$x\""),
        ActionKind::ShellCommand
    );
}

#[test]
fn a_case_pattern_does_not_close_the_substitution_it_is_in() {
    assert_eq!(
        bash("v=\"$(case $1 in a) echo \"it's\" ;; esac)\"; rm -rf ~/y"),
        ActionKind::PermanentDelete
    );
    assert_eq!(
        bash("v=\"$(case $1 in a) echo hi ;; esac)\"; echo \"$v\""),
        ActionKind::ShellCommand
    );
}

#[test]
fn installing_rimraf_is_not_a_delete_but_running_it_is() {
    for command in [
        "npm i -D rimraf",
        "pnpm add -D rimraf",
        "yarn add rimraf",
        "npm uninstall rimraf",
    ] {
        assert_eq!(bash(command), ActionKind::ShellCommand, "{command}");
    }
    for command in [
        "pnpm exec rimraf ~/x",
        "yarn exec rimraf ~/x",
        "npm exec rimraf ~/x",
        "npm exec -- rimraf ~/x",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn yarn_and_pnpm_run_a_package_program_by_its_bare_name() {
    for command in [
        "yarn rimraf ~/dist",
        "pnpm rimraf ~/dist",
        "yarn --cwd app rimraf ~/dist",
        "pnpm -C app rimraf@5 ~/dist",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
    for command in [
        "yarn add rimraf",
        "pnpm install",
        "yarn",
        "yarn run rimraf ~/dist",
        "pnpm run clean",
    ] {
        assert_eq!(bash(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_package_manager_option_before_its_subcommand_is_skipped() {
    for command in [
        "npm -w app exec rimraf ~/dist",
        "npm --workspace app exec rimraf ~/dist",
        "pnpm --filter app exec rimraf ~/dist",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_case_inside_a_compound_command_in_a_substitution_keeps_it_open() {
    for command in [
        "x=\"$(if true; then case $1 in a) echo \"it's\";; esac; fi)\"; rm -rf ~/y",
        "x=\"$(for f in a; do case $f in a) echo \"it's\";; esac; done)\"; rm -rf ~/y",
        "x=\"$(while true; do case $f in a) echo \"it's\";; esac; done)\"; rm -rf ~/y",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_package_version_after_npx_is_not_part_of_the_program() {
    let task = Task::new();

    assert_eq!(
        task.sort("npx --yes rimraf@5 ~/dist"),
        ActionKind::PermanentDelete
    );
    assert_eq!(
        task.sort("npx @scope/rimraf@5 ~/dist"),
        ActionKind::PermanentDelete
    );
    assert_eq!(
        task.sort("npx rimraf@5 .work/dist"),
        ActionKind::ShellCommand
    );
}

#[test]
fn a_prefixs_options_do_not_hide_what_it_runs() {
    let task = Task::new();
    for command in [
        "env -S 'rm ~/x'",
        "env -S 'rm -rf ~/x'",
        "env --split-string 'rm -rf ~/x'",
        "env --split-string='rm -rf ~/x'",
        "env -iS 'sh -c' 'rm -rf ~/x'",
        r"env -S 'rm\_/folder/x'",
        r#"env -S 'sh -c "rm\_/folder/x"'"#,
        "flock -xw 5 /tmp/l sh -c 'rm -rf ~/x'",
        "sudo -Eu me sh -c 'rm -rf ~/x'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_string_env_splits_always_asks_and_is_never_allowed_for_the_task() {
    let task = Task::new();
    for command in [
        r"env -S 'rm\cignored' /folder/x",
        r#"env -S 'sh -c "rm\t/folder/x"'"#,
        r#"env -S 'sh -c "true\n rm /folder/x"'"#,
        r"env -S 'echo \q'",
        "env -S 'echo hi'",
        "env -vS'echo hi'",
        "env --split='echo hi'",
        "env -u X -S 'echo hi'",
        "env -a name -S 'echo hi'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }

    let found = shell::deletes("env -S 'rm x'", None, None);

    let first = found.first().map(|delete| delete.deleter.as_str());
    assert_eq!(first, Some(shell::UNREADABLE));
}

#[test]
fn an_option_the_reader_does_not_know_is_read_both_ways() {
    let task = Task::new();
    for command in [
        "npm exec --loglevel warn rimraf /folder/x",
        "npm --loglevel warn exec rimraf /folder/x",
        "pnpm --loglevel warn exec rimraf /folder/x",
        "npm exec --loglevel warn --cache /c rimraf /folder/x",
        "sudo --other value nice --other value rimraf /folder/x",
        "sudo --other rimraf /folder/x",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
    for command in [
        "npx --yes rimraf@5 .work/dist",
        "pnpm -r exec rm -rf .work/dist",
        "sudo -E rm -rf .work/dist",
        "npm exec --loglevel warn rimraf .work/dist",
    ] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_command_with_too_many_readings_asks() {
    for prefixes in [80, 5000] {
        let command = format!("{}ls", "sudo -E ".repeat(prefixes));
        assert_eq!(bash(&command), ActionKind::PermanentDelete, "{prefixes}");
    }
    let scripts = "npx -c ls ".repeat(5000);
    assert_eq!(bash(&scripts), ActionKind::PermanentDelete);
    assert_eq!(bash("sudo -E sudo -E ls"), ActionKind::ShellCommand);
    assert_eq!(bash("npx -c ls npx -c ls"), ActionKind::ShellCommand);
}

#[test]
fn a_runners_script_and_the_command_it_wraps_are_both_read() {
    let task = Task::new();
    for command in [
        "flock /tmp/l git -c core.pager=cat clean -fdx /x",
        "npx git -c core.pager=cat clean -fdx /x",
        "npm exec --loglevel warn -c 'rm /folder/x'",
        "flock /tmp/l -c 'rm -rf ~/x'",
        "flock /tmp/l -c 'ls' -c 'rm -rf ~/x'",
        "npx --call='rm -rf ~/x'",
        "npx -c'rm -rf ~/x'",
        "su me -lc 'rm ~/x'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
    for command in [
        "flock /tmp/l grep -c rm f",
        "flock -n /tmp/l -c 'rm -rf .work/x'",
        "npx -c 'rm -rf .work/x'",
    ] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_prefix_that_changes_directory_makes_a_relative_delete_ask() {
    let task = Task::new();
    for command in [
        "pnpm -C /elsewhere exec rimraf dist",
        "pnpm --dir /elsewhere exec rimraf dist",
        "yarn --cwd /elsewhere rimraf dist",
        "npm --prefix /elsewhere exec rimraf dist",
        "npm exec --prefix=/elsewhere -c 'rm dist/a'",
        "env -C /elsewhere sh -c 'rm dist/a'",
        "env -iC /elsewhere rm -rf dist",
        "env -iC /elsewhere rm dist",
        "sudo -D /elsewhere sh -c 'rm dist/a'",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
    for command in ["env -uCOLOR rm dist", "env -u -C rm dist"] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}
