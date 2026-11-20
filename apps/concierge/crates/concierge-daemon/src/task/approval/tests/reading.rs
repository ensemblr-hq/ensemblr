//! How the shell reader handles runners, compound commands, `find -exec`,
//! scripts read from input, and a `cd` that may not run.

use std::fs;

use concierge_core::ActionKind;

use super::super::kind_of;
use super::{Task, bash};

#[test]
fn a_program_the_reader_does_not_know_may_run_a_deleting_word() {
    for command in [
        "nix develop -c rm -rf ~/x",
        "ionice -c3 rm x",
        "stdbuf -oL rm x",
        "setsid rm x",
        "flock /tmp/l rm x",
        "parallel rm ::: ~/a",
        "pkexec rm x",
        "busybox rm x",
        "xargs --max-procs 4 rm -f",
        "env - rm x",
        "sudo {rm,-rf,/x}",
        "chrt 10 rm x",
        "taskset 0x1 rm x",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_script_given_to_a_runner_is_read() {
    for command in [
        "su -c 'rm -rf /x'",
        "su root --command='rm -rf /x'",
        "runuser -l me -c 'rm -rf /x'",
        "script -q -c 'rm -rf /x' /dev/null",
        "flock /tmp/l -c 'rm -rf /x'",
        "nix-shell --run 'rm -rf /x'",
        "watch rm -rf /x",
        "parallel 'rm -rf {}' ::: ~/Documents ~/Desktop",
        "parallel -j4 'rm -rf {}' ::: ~/a",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_deleting_word_a_known_program_does_not_run_stays_a_shell_command() {
    for command in [
        "echo rm",
        "grep -r rm src",
        "git commit -m \"rm old files\"",
        "ssh host 'rm -rf /tmp/x'",
        "ssh host rm -rf /tmp/x",
        "man rm",
        "which rm",
        "command -v rm",
        "git rm --cached x",
        "parallel echo ::: 'rm'",
        "cat <<'EOF'\nrm -rf ~/x\nEOF",
        "echo $((1 + 2))",
        "(( i++ ))",
    ] {
        assert_eq!(bash(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_function_body_is_read() {
    for command in [
        "function clean { rm -rf ~/x; }",
        "function clean() { rm -rf ~/x; }",
        "clean() { rm -rf ~/x; }",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn find_reads_what_its_exec_runs() {
    for command in [
        "find -- ~/proj -delete",
        "find . -exec sh -c 'rm \"$1\"' _ {} \\;",
        "find . -exec sudo rm {} \\;",
        "find . -ok rm {} \\;",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
    assert_eq!(
        bash("find . -exec echo -delete \\;"),
        ActionKind::ShellCommand
    );
}

#[test]
fn arithmetic_does_not_hide_the_rest_of_the_script() {
    for command in [
        "(( mask = 1 << 4 )); rm -rf ~/x",
        "echo $[ 1 << 2 ]; rm -rf ~/x",
        "((rm -rf ~/x))",
        "echo ${x:-$(rm -rf ~/x)}",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_shell_reading_its_script_from_input_is_read() {
    for command in [
        "bash <<'EOF'\nrm -rf ~/x\nEOF",
        "bash -s <<EOF\necho hi\nrm -rf ~/x\nEOF",
        "bash <<< 'rm -rf ~/x'",
        "echo 'rm -rf ~/x' | sh",
        "cat <<EOF\n$(rm -rf ~/x)\nEOF",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
    // Nothing deletes anywhere in the command: there is nothing to ask.
    assert_eq!(bash("bash -s < f"), ActionKind::ShellCommand);
    assert_eq!(bash("echo ls | sh"), ActionKind::ShellCommand);
}

#[test]
fn scripts_nested_too_deep_count_as_deletes() {
    let command = format!("echo {}x{}", "$(echo ".repeat(12), ")".repeat(12));

    assert_eq!(bash(&command), ActionKind::PermanentDelete);
}

#[test]
fn find_execs_nested_too_deep_count_as_deletes() {
    let command = format!("{}echo x", "find . -exec ".repeat(12));

    assert_eq!(bash(&command), ActionKind::PermanentDelete);
}

#[test]
fn a_delete_in_the_scratch_through_a_known_runner_is_a_shell_command() {
    let task = Task::new();
    for command in [
        "nice -n 5 rm .work/tmp",
        "cd .work && rm -r tmp",
        "(cd .work && rm -rf tmp)",
        "nix develop -c rm -rf .work/x",
        "find . -name '*.tmp' -exec rm -f {} +",
        "find .work -execdir rm {} \\;",
        "git clean -fdx",
    ] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_cd_that_may_not_run_makes_the_directory_unknown() {
    let task = Task::new();
    let scratch = task.scratch();
    let scratch = scratch.display();
    let elsewhere = task.root.path();
    for command in [
        format!("false && cd {scratch}; rm -rf src"),
        format!("if true; then cd {scratch}; fi; rm -rf src"),
        format!("cd {scratch} | cat; rm -rf src"),
        format!("cd {scratch} & rm -rf src"),
        format!("true || cd {scratch}; rm -rf src"),
        format!("go() {{ cd {scratch}; }}; rm -rf src"),
        format!("for d in a; do cd {scratch}; done; rm -rf src"),
    ] {
        let sorted = task.sort_in(elsewhere, &[], &command);
        assert_eq!(sorted.kind, ActionKind::PermanentDelete, "{command}");
    }
    for command in [
        format!("cd {scratch}; rm -rf src"),
        format!("true && cd {scratch} && rm -rf src"),
        format!("{{ cd {scratch}; }}; rm -rf src"),
    ] {
        let sorted = task.sort_in(elsewhere, &[], &command);
        assert_eq!(sorted.kind, ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn find_execdir_paths_besides_what_it_finds_are_unknown() {
    let task = Task::new();

    assert_eq!(
        task.sort("find . -execdir rm ../x {} \\;"),
        ActionKind::PermanentDelete
    );
}

#[test]
fn deleters_that_follow_symlinks_are_judged_by_where_they_lead() {
    let task = Task::new();
    let outside = task.root.path().join("outside");
    fs::create_dir_all(&outside).expect("a folder outside");
    std::os::unix::fs::symlink(&outside, task.scratch().join("link")).expect("a symlink");

    assert_eq!(task.sort("shred link"), ActionKind::PermanentDelete);
    assert_eq!(task.sort("wipe -f link"), ActionKind::PermanentDelete);
    assert_eq!(
        task.sort("find link/. -delete"),
        ActionKind::PermanentDelete
    );
    assert_eq!(task.sort("rm link"), ActionKind::ShellCommand);
}

#[test]
fn git_clean_with_a_moved_work_tree_is_a_permanent_delete() {
    let task = Task::new();
    for command in [
        "GIT_WORK_TREE=/x git clean -fd",
        "GIT_DIR=/x/.git git clean -fd",
        "env GIT_WORK_TREE=/x git clean -fd",
        "git -c core.worktree=/x clean -fd",
        "git --work-tree=/x clean -fd",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn an_mcp_tool_counts_as_deleting_only_for_a_whole_deleting_word() {
    for tool in [
        "mcp__x__deleteFile",
        "mcp__db__drop_table",
        "mcp__db__DestroyTable",
        "mcp__github__remove-label",
        "mcp__files.purge",
    ] {
        assert_eq!(kind_of(tool), ActionKind::PermanentDelete, "{tool}");
    }
    for tool in [
        "mcp__dropbox__list_files",
        "mcp__x__dropdown",
        "mcp__x__undeleteFile",
        "mcp__notes__erasers",
    ] {
        assert_eq!(kind_of(tool), ActionKind::OutboundAction, "{tool}");
    }
}
