use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use concierge_core::{AccessLevel, ActionKind, ApprovalMode, AskReason, Decision};
use serde_json::{Value, json};

use super::{Context, Sorted, action, kind_of, shell, sort};

mod hidden;
mod reading;

/// How a shell command sorts wherever it runs: any delete it runs, with
/// its paths unknown, makes it a permanent delete.
fn bash(command: &str) -> ActionKind {
    if shell::deletes(command, None, None).is_empty() {
        ActionKind::ShellCommand
    } else {
        ActionKind::PermanentDelete
    }
}

/// A Scratch, with the working directory in it, and a home beside it.
struct Task {
    root: tempfile::TempDir,
}

impl Task {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir_all(root.path().join("scratch/.work")).expect("the Scratch");
        fs::create_dir_all(root.path().join("home")).expect("the home");
        Self { root }
    }

    fn scratch(&self) -> std::path::PathBuf {
        self.root.path().join("scratch")
    }

    fn sort_in(&self, working_directory: &Path, allowed: &[&str], command: &str) -> Sorted {
        let allowed: BTreeSet<String> = allowed.iter().map(|&name| name.to_owned()).collect();
        let scratch = self.scratch();
        let home = self.root.path().join("home");
        let context = Context {
            scratch: &scratch,
            working_directory,
            home: &home,
            allowed: &allowed,
        };
        sort("Bash", &json!({ "command": command }), &context)
    }

    /// How a command run in the Scratch sorts.
    fn sort(&self, command: &str) -> ActionKind {
        self.sort_in(&self.scratch(), &[], command).kind
    }
}

#[test]
fn claude_codes_tools_are_sorted_by_what_they_do() {
    assert_eq!(kind_of("Read"), ActionKind::Read);
    assert_eq!(kind_of("WebFetch"), ActionKind::Read);
    assert_eq!(kind_of("Edit"), ActionKind::Write);
    assert_eq!(bash("ls -la"), ActionKind::ShellCommand);
}

#[test]
fn mcp_and_unknown_tools_count_as_outbound_actions() {
    assert_eq!(kind_of("mcp__gmail__send"), ActionKind::OutboundAction);
    assert_eq!(kind_of("SomethingNew"), ActionKind::OutboundAction);
}

#[test]
fn a_shell_command_that_deletes_is_a_permanent_delete() {
    for command in [
        "rm -rf /tmp/x",
        "/bin/rm file",
        "cd /tmp && rm x",
        "ls; rmdir empty",
        "echo $(unlink a)",
        "sudo shred -u secret",
        "true|xargs srm",
        "'rm' quoted",
        "find . -name '*.o' -delete",
        "git clean -fdx",
        "git -C repo clean -n",
        "ls\nwipe disk",
        "\\rm file",
        "r''m file",
        "\"r\"m file",
        "{rm,-rf,/tmp/x}",
        "rsync -a --delete src/ dst/",
        "rsync -a --delete-after src/ dst/",
        "sudo rm x",
        "sudo -u root rm x",
        "env FOO=1 rm x",
        "FOO=1 rm x",
        "xargs rm < list",
        "bash -c 'rm -rf /tmp/x'",
        "sh -ec \"rm -rf /tmp/x\"",
        "eval 'rm x'",
        "echo $(rm a)",
        "echo \"$(rm a)\"",
        "echo `rm a`",
        "diff <(rm a) b",
        "find . -exec rm {} \\;",
        "if true; then rm x; fi",
        "for f in *; do rm \"$f\"; done",
        "(cd /tmp && rm x)",
        "{ rm x; }",
        "nohup timeout 5 nice -n 10 rm x",
        "ls | grep x | xargs -I{} rm {}",
    ] {
        assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
    }
}

#[test]
fn a_shell_command_that_only_mentions_deleting_stays_a_shell_command() {
    for command in [
        "echo firm",
        "grep -r remove src",
        "find . -name '*.rs'",
        "git status",
        "./cleanup.sh",
        "rsync -a src/ dst/",
        "echo --delete",
        "echo {a,b}",
        "echo \"rm -rf /\"",
        "grep -r rm src",
        "git commit -m \"rm old files\"",
        "ls /usr/bin/rm",
        "ssh host 'rm -rf /tmp/x'",
        "cat notes-rm.txt",
        "echo rm",
        "ls # rm x",
        "cat > script.sh <<'EOF'\nrm -rf /\nEOF\nchmod +x script.sh",
        "echo $((1 + 2))",
        "printf 'rm %s' x 2>/dev/null",
    ] {
        assert_eq!(bash(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_delete_of_nothing_but_the_scratch_is_a_shell_command() {
    let task = Task::new();
    for command in [
        "rm -rf -- save-backups trashed-items.md .work",
        "rm -rf .work/tmp && ls",
        "find . -name '*.tmp' -delete",
        "rm -f *.log",
        "cd .work && rm -rf *",
        "rm -rf ./.work/../build",
        "mkdir -p .work/out && rm -rf .work/out/old",
        "npm run build && rm -rf .work/tmp",
        "touch .work/a && cd .work && rm -rf *",
    ] {
        assert_eq!(task.sort(command), ActionKind::ShellCommand, "{command}");
    }
}

#[test]
fn a_delete_that_reaches_outside_the_scratch_is_a_permanent_delete() {
    let task = Task::new();
    let scratch = task.scratch();
    let scratch = scratch.display();
    for command in [
        "cd /elsewhere && rm x".to_owned(),
        "rm -rf ../other".to_owned(),
        "rm \"$X\"".to_owned(),
        format!("rm -rf {scratch}"),
        "rm -rf .".to_owned(),
        "rm -rf ../*".to_owned(),
        "rm -rf ~/notes".to_owned(),
        "xargs rm < list".to_owned(),
        "cd; rm x".to_owned(),
        "rm -rf .work/*/cache".to_owned(),
        "cd missing; rm -rf *".to_owned(),
        "git -C /elsewhere clean -fdx".to_owned(),
        "rsync -a --delete src/ host:dst/".to_owned(),
        // A link made earlier in the line isn't there yet when it is sorted.
        "ln -s ~/Documents .work/d && rm -rf .work/d/*".to_owned(),
        "rm -rf .work/d && ln -s ~/Documents .work/d && rm -rf .work/d/*".to_owned(),
        "ln -s ~/Documents .work/d && cd .work/d && rm -rf *".to_owned(),
        "parallel 'rm -rf {}' ::: ~/Documents".to_owned(),
        "cp -R ~/somewhere/link .work/d && rm -rf .work/d/*".to_owned(),
    ] {
        assert_eq!(
            task.sort(&command),
            ActionKind::PermanentDelete,
            "{command}"
        );
    }
}

#[test]
fn a_symlink_out_of_the_scratch_is_followed() {
    let task = Task::new();
    let outside = task.root.path().join("outside");
    fs::create_dir_all(&outside).expect("a folder outside");
    std::os::unix::fs::symlink(&outside, task.scratch().join("link")).expect("a symlink");

    assert_eq!(task.sort("rm -rf link/"), ActionKind::PermanentDelete);
    assert_eq!(task.sort("rm -rf link/../x"), ActionKind::PermanentDelete);
    // `cd -P` (or `set -P`) resolves the link before `..`.
    for command in [
        "cd -P link/.. && rm -rf *",
        "set -P; cd link/.. && rm -rf *",
        "set -o physical; cd link/.. && rm -rf *",
    ] {
        assert_eq!(task.sort(command), ActionKind::PermanentDelete, "{command}");
    }
    assert_eq!(
        task.sort("cd link/.. && rm -rf *"),
        ActionKind::ShellCommand
    );
    // Without the slash, `rm` deletes the symlink, not what it leads to.
    assert_eq!(task.sort("rm link"), ActionKind::ShellCommand);
}

#[test]
fn a_delete_in_the_scratch_by_its_full_path_is_a_shell_command() {
    let task = Task::new();
    let command = format!("rm {}/a.txt", task.scratch().display());

    let sorted = task.sort_in(task.root.path(), &[], &command);

    assert_eq!(sorted.kind, ActionKind::ShellCommand);
}

#[test]
fn an_allowed_deleter_goes_ahead_and_others_still_ask() {
    let task = Task::new();
    let scratch = task.scratch();

    assert_eq!(
        task.sort_in(&scratch, &["rm"], "rm /tmp/x").kind,
        ActionKind::ShellCommand
    );
    let find = task.sort_in(&scratch, &["rm"], "find /tmp -delete");
    assert_eq!(find.kind, ActionKind::PermanentDelete);
    assert_eq!(find.deleter.as_deref(), Some("find -delete"));
}

#[test]
fn sort_names_the_deleter_and_quotes_the_command_that_deletes() {
    let task = Task::new();
    let elsewhere = task.root.path();

    let sorted = task.sort_in(elsewhere, &[], "cd /tmp && rm -rf build && ls");

    assert_eq!(
        sorted,
        Sorted {
            kind: ActionKind::PermanentDelete,
            deleter: Some("rm".to_owned()),
            trigger: Some("rm -rf build".to_owned()),
        }
    );
    let find = task.sort_in(elsewhere, &[], "find /tmp -name x -exec rm {} +");
    assert_eq!(find.deleter.as_deref(), Some("rm"));
    let git = task.sort_in(elsewhere, &[], "git -C /tmp clean -fd");
    assert_eq!(git.deleter.as_deref(), Some("git clean"));
    let rsync = task.sort_in(elsewhere, &[], "rsync -a --delete a/ /tmp/b/");
    assert_eq!(rsync.deleter.as_deref(), Some("rsync --delete"));
}

#[test]
fn a_long_trigger_is_cut() {
    let task = Task::new();
    let command = format!("rm /tmp/{}", "é".repeat(300));

    let trigger = task
        .sort_in(task.root.path(), &[], &command)
        .trigger
        .expect("a trigger");

    assert_eq!(trigger.chars().count(), 201);
    assert!(trigger.ends_with('…'));
}

#[test]
fn an_mcp_tool_named_for_deleting_is_a_permanent_delete() {
    for tool in [
        "mcp__drive__delete_file",
        "mcp__db__DestroyTable",
        "mcp__mail__purge",
        "mcp__disk__erase",
        "mcp__notes__wipe_all",
        "mcp__github__remove_label",
        "mcp__db__drop_table",
        "mcp__fs__unlink",
        "mcp__db__TruncateTable",
    ] {
        assert_eq!(kind_of(tool), ActionKind::PermanentDelete, "{tool}");
    }
}

#[test]
fn an_mcp_call_codex_couldnt_name_counts_as_a_permanent_delete() {
    assert_eq!(
        kind_of("mcp__drive__unknown_tool"),
        ActionKind::PermanentDelete
    );
    // Only Codex's name for it, not a tool that merely mentions it.
    assert_eq!(
        kind_of("mcp__drive__unknown_tool_list"),
        ActionKind::OutboundAction
    );
}

#[test]
fn an_allowed_mcp_tool_is_an_outbound_action() {
    let task = Task::new();
    let scratch = task.scratch();
    let tool = "mcp__drive__delete_file";
    let nothing = BTreeSet::new();
    let just_this = BTreeSet::from([tool.to_owned()]);
    let sort_with = |allowed: &BTreeSet<String>| {
        let context = Context {
            scratch: &scratch,
            working_directory: &scratch,
            home: &scratch,
            allowed,
        };
        sort(tool, &Value::Null, &context)
    };

    let asked = sort_with(&nothing);
    let allowed = sort_with(&just_this);

    assert_eq!(asked.kind, ActionKind::PermanentDelete);
    assert_eq!(asked.deleter.as_deref(), Some(tool));
    assert_eq!(asked.trigger.as_deref(), Some(tool));
    assert_eq!(allowed, Sorted::plain(ActionKind::OutboundAction));
}

#[test]
fn auto_mode_still_asks_before_a_permanent_delete() {
    let delete = action("Bash", bash("rm -rf /tmp/x"), AccessLevel::FullAccess);

    assert_eq!(
        ApprovalMode::Auto.decide(delete),
        Decision::Ask(AskReason::PermanentDelete)
    );
}

#[test]
fn at_full_access_ask_asks_before_a_write_and_auto_does_not() {
    let write = action("Write", ActionKind::Write, AccessLevel::FullAccess);
    let read = action("Read", ActionKind::Read, AccessLevel::FullAccess);

    assert!(ApprovalMode::Ask.asks_before(write));
    assert!(!ApprovalMode::Auto.asks_before(write));
    assert!(!ApprovalMode::Ask.asks_before(read));
}

#[test]
fn inside_the_sandbox_auto_goes_ahead_and_ask_asks_before_a_write() {
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let write = action("Write", ActionKind::Write, level);
        let shell = action("Bash", bash("ls"), level);

        assert!(!ApprovalMode::Auto.asks_before(write), "{level}");
        assert!(!ApprovalMode::Auto.asks_before(shell), "{level}");
        assert!(ApprovalMode::Ask.asks_before(write), "{level}");
    }
}

#[test]
fn a_shell_command_at_sandboxed_is_asked_about_whatever_the_mode() {
    let shell = action("Bash", bash("ls"), AccessLevel::Sandboxed);
    let write = action("Write", ActionKind::Write, AccessLevel::Sandboxed);

    assert!(ApprovalMode::Auto.asks_before(shell));
    assert!(!ApprovalMode::Auto.asks_before(write));
}

#[test]
fn a_bash_delete_at_sandboxed_is_outside_the_access_level_but_an_mcp_delete_is_not() {
    let shell_delete = action("Bash", bash("rm -r /tmp/x"), AccessLevel::Sandboxed);
    let mcp_delete = action(
        "mcp__drive__delete_file",
        ActionKind::PermanentDelete,
        AccessLevel::Sandboxed,
    );

    assert_eq!(
        ApprovalMode::Auto.decide(shell_delete),
        Decision::Ask(AskReason::OutsideAccessLevel)
    );
    assert_eq!(
        ApprovalMode::NeverAsk.decide(shell_delete),
        Decision::Refuse
    );
    assert_eq!(ApprovalMode::NeverAsk.decide(mcp_delete), Decision::GoAhead);
}
