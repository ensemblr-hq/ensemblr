use super::{line, mask, summary};

fn ran(command: &str) -> (String, Option<String>) {
    line(command, None, false)
}

#[test]
fn a_command_reads_as_its_program_and_subcommand() {
    assert_eq!(summary("git status").as_deref(), Some("git status"));
    assert_eq!(summary("npm test").as_deref(), Some("npm test"));
    assert_eq!(summary("npm run build").as_deref(), Some("npm run build"));
    assert_eq!(
        summary("playwright-cli open https://example.com/login").as_deref(),
        Some("playwright-cli open")
    );
    assert_eq!(summary("cargo test -p core").as_deref(), Some("cargo test"));
    assert_eq!(
        ran("git status"),
        (
            format!("Ran {}", ensemblr_lang::TARGET_MARKER),
            Some("git status".to_owned())
        )
    );
    assert_eq!(
        line("git status", None, true),
        (
            format!("Running {}", ensemblr_lang::TARGET_MARKER),
            Some("git status".to_owned())
        )
    );
}

#[test]
fn a_file_argument_reads_as_its_name() {
    assert_eq!(
        summary("python3 /home/me/scripts/summarize.py --month 3").as_deref(),
        Some("python3 summarize.py")
    );
    assert_eq!(
        summary("/usr/bin/python3 summarize.py").as_deref(),
        Some("python3 summarize.py")
    );
    assert_eq!(
        summary("ls -la ~/Documents/Invoices").as_deref(),
        Some("ls Invoices")
    );
}

#[test]
fn a_chain_reads_as_its_last_command() {
    assert_eq!(
        summary("cd ~/Documents/Invoices && python3 totals.py").as_deref(),
        Some("python3 totals.py")
    );
    assert_eq!(
        summary("cd /repo; git status | head -5").as_deref(),
        Some("git status")
    );
}

#[test]
fn env_prefixes_and_sudo_are_dropped() {
    assert_eq!(
        summary("NODE_ENV=test DEBUG=1 npm test").as_deref(),
        Some("npm test")
    );
    assert_eq!(summary("sudo apt update").as_deref(), Some("apt update"));
    assert_eq!(
        summary("env PATH=/opt/bin sudo -E make install").as_deref(),
        Some("make install")
    );
}

#[test]
fn a_description_wins_in_the_tense_of_the_call() {
    let description = Some("Check the working tree");
    assert_eq!(
        line("git status --porcelain", description, false),
        ("Checked the working tree".to_owned(), None)
    );
    assert_eq!(
        line("git status --porcelain", description, true),
        ("Checking the working tree".to_owned(), None)
    );
    assert_eq!(
        line("make", Some("Run the tests"), false).0,
        "Ran the tests"
    );
    assert_eq!(
        line("ls", Some("List the invoices"), true).0,
        "Listing the invoices"
    );
    assert_eq!(
        line("cp a b", Some("Copied the file"), true).0,
        "Copied the file"
    );
    // An empty one says nothing.
    assert_eq!(
        line("git status", Some("  "), false).1.as_deref(),
        Some("git status")
    );
}

#[test]
fn secrets_are_masked() {
    assert_eq!(
        mask("curl --token=abc123 https://api.example.com"),
        "curl --token=••• https://api.example.com"
    );
    assert_eq!(
        mask("curl -H 'Authorization: Bearer eyJhbGciOi' https://x.dev"),
        "curl -H 'Authorization: Bearer •••' https://x.dev"
    );
    assert_eq!(
        mask("gh auth login --token abc123 --hostname github.com"),
        "gh auth login --token ••• --hostname github.com"
    );
    assert_eq!(
        mask("GITHUB_TOKEN=x1 deploy 0123456789abcdef0123456789abcdef"),
        "GITHUB_TOKEN=••• deploy •••"
    );
    assert_eq!(
        mask("tool c2stQWJjRGVmR2hpSmtsTW5vUHFyU3R1dld4eVo="),
        "tool •••"
    );
    // Words and paths stay.
    assert_eq!(
        mask("python3 /home/me/scripts/summarize_all_the_invoices.py"),
        "python3 /home/me/scripts/summarize_all_the_invoices.py"
    );
    // A secret never reaches the summary.
    assert_eq!(
        summary("deploy-tool Zm9vYmFyMTIzNDU2Nzg5MGFiY2RlZmdoaWprbG1u"),
        Some("deploy-tool".to_owned())
    );
}

#[test]
fn a_quoted_secret_of_many_words_is_masked_whole() {
    assert_eq!(
        mask("tool --password \"correct horse battery\" --user me"),
        "tool --password \"•••\" --user me"
    );
    assert_eq!(
        mask("tool --password='correct horse' --user me"),
        "tool --password='•••' --user me"
    );
    assert_eq!(
        mask("tool --password 'one' --user me"),
        "tool --password '•••' --user me"
    );
}

#[test]
fn an_escaped_quote_inside_a_quoted_secret_does_not_close_it() {
    // The escaped quote in a later word, then in the first.
    assert_eq!(
        mask("tool --password \"correct \\\"horse battery\" --user me"),
        "tool --password \"•••\" --user me"
    );
    let first = mask("tool --password \"correct\\\" horse\" --user me");
    assert!(!first.contains("horse"), "{first}");
    assert!(first.ends_with(" --user me"), "{first}");
    // In single quotes a backslash is a plain character.
    assert_eq!(
        mask("tool --password 'a\\' --user me"),
        "tool --password '•••' --user me"
    );
    // An escaped quote right before the closing one ends the value there.
    let last = mask("tool --password \"abc\\\"\" --user me");
    assert!(!last.contains("abc"), "{last}");
    assert!(last.ends_with("\" --user me"), "{last}");
}

#[test]
fn a_secret_of_adjacent_quoted_fragments_is_masked_to_its_end() {
    assert_eq!(
        mask("tool --password 'alpha bravo''charlie' --user me"),
        "tool --password '•••' --user me"
    );
    assert_eq!(
        mask("tool --password=\"alpha bravo\"'charlie delta' --user me"),
        "tool --password=\"•••' --user me"
    );
}

#[test]
fn a_secret_is_hidden_to_the_end_of_its_shell_argument() {
    for (command, shown) in [
        (r"tool --password alpha\ bravo x", "tool --password ••• x"),
        (r"tool --password=alpha\ bravo x", "tool --password=••• x"),
        ("tool --password alpha' bravo' x", "tool --password •••' x"),
        ("tool --password=alpha' bravo' x", "tool --password=•••' x"),
        ("tool '--password=alpha bravo' x", "tool '--password=•••' x"),
        ("env 'API_KEY=alpha bravo' run", "env 'API_KEY=•••' run"),
        (
            "tool --password=' alpha bravo' x",
            "tool --password='•••' x",
        ),
        ("env 'API_KEY= alpha bravo' run", "env 'API_KEY=•••' run"),
        (
            "sh -c 'tool --password a b' x",
            "sh -c 'tool --password •••' x",
        ),
        ("tool --password 'a b", "tool --password '•••"),
        (
            "tool --password alpha\u{a0}bravo x",
            "tool --password ••• x",
        ),
        (
            "tool --password=alpha\u{a0}bravo x",
            "tool --password=••• x",
        ),
        ("API_KEY=alpha\u{a0}bravo run", "API_KEY=••• run"),
        ("tool --password \u{a0}alpha x", "tool --password ••• x"),
        ("tool --password\talpha\tx", "tool --password\t•••\tx"),
        ("tool --password= x", "tool --password= x"),
        ("tool --password='' x", "tool --password='' x"),
    ] {
        assert_eq!(mask(command), shown, "{command}");
    }
}

#[test]
fn a_scheme_hides_the_token_after_it_wherever_the_quotes_are() {
    for (command, shown) in [
        (
            "curl -H 'X-Auth: Bearer abc' x",
            "curl -H 'X-Auth: Bearer •••' x",
        ),
        (
            "curl -H 'Authorization: Bearer  abc' x",
            "curl -H 'Authorization: Bearer  •••' x",
        ),
        (
            "curl -H \"Authorization: Bearer $T\" https://x",
            "curl -H \"Authorization: Bearer •••\" https://x",
        ),
        (
            r"printf 'Authorization: %s\n' 'Bearer abc' | curl -H @- x",
            r"printf 'Authorization: %s\n' 'Bearer •••' | curl -H @- x",
        ),
        (
            r"printf 'Authorization: %s %s\n' Bearer abc | curl -H @- x",
            r"printf 'Authorization: %s %s\n' Bearer ••• | curl -H @- x",
        ),
    ] {
        assert_eq!(mask(command), shown, "{command}");
    }
}

#[test]
fn a_secrets_flag_hides_the_next_argument_even_when_hidden_itself() {
    assert_eq!(
        mask("tool --token --password abc x"),
        "tool --token ••• ••• x"
    );
    assert_eq!(
        mask("tool --password \\\n abc x"),
        "tool --password \\\n ••• x"
    );
    assert_eq!(
        mask("tool --password\\\n abc x"),
        "tool --password\\\n ••• x"
    );
}

#[test]
fn after_what_the_masker_cannot_follow_a_secret_hides_the_rest() {
    for (command, shown) in [
        (
            "tool --password \"$(echo \"a b\")\" x",
            "tool --password •••",
        ),
        (r"tool --password $'a\' b' x", "tool --password •••"),
        ("tool --password=${A:-b c} x", "tool --password=•••"),
        (
            "# don't\ntool --password 'a b' x",
            "# don't\ntool --password •••",
        ),
        (
            "cat <<E\ndon't\nE\ntool --password 'a b' x",
            "cat <<E\ndon't\nE\ntool --password •••",
        ),
        (
            "T=$(gh auth token) curl -H \"Authorization: Bearer $T\" https://x",
            "T=$(gh auth token) curl -H \"Authorization: Bearer •••",
        ),
        ("echo $(date) # done", "echo $(date) # done"),
    ] {
        assert_eq!(mask(command), shown, "{command}");
    }
}

#[test]
fn a_long_summary_or_description_is_cut_with_an_ellipsis() {
    let long = format!("{} run", "a".repeat(80));
    let cut = summary(&long).unwrap();
    assert_eq!(cut.chars().count(), 60);
    assert!(cut.ends_with('…'));
    let described = line(
        "x",
        Some(&format!("Check {}", "the tree ".repeat(12))),
        false,
    )
    .0;
    assert!(described.chars().count() <= 60, "{described}");
    assert!(described.ends_with('…'));
}

#[test]
fn nothing_usable_reads_as_a_command() {
    for command in ["", "   ", "$(cat script)", "VAR=1", "sudo"] {
        assert_eq!(
            ran(command),
            ("Ran a command".to_owned(), None),
            "{command:?}"
        );
    }
    assert_eq!(line("", None, true), ("Running a command".to_owned(), None));
}

#[test]
fn a_description_not_led_by_a_verb_stays_as_it_is() {
    let said = |description: &str| line("make", Some(description), false).0;
    assert_eq!(said("Full test run"), "Full test run");
    assert_eq!(said("Scan the repo"), "Scanned the repo");
    assert_eq!(said("Copies the file"), "Copied the file");
    assert_eq!(line("make", Some("Skip a test"), true).0, "Skipping a test");
}

#[test]
fn a_second_blank_after_a_secret_flag_is_not_masked() {
    assert_eq!(mask("tool --password  abc"), "tool --password  •••");
}

#[test]
fn every_accepted_verb_is_spelt_right_in_both_tenses() {
    for (said, running, done) in [
        ("Debug", "Debugging", "Debugged"),
        ("Dig", "Digging", "Dug"),
        ("Begin", "Beginning", "Began"),
        ("Split", "Splitting", "Split"),
        ("Shut", "Shutting", "Shut"),
        ("Grab", "Grabbing", "Grabbed"),
        ("Cat", "Catting", "Catted"),
        ("Format", "Formatting", "Formatted"),
        ("Output", "Outputting", "Output"),
        ("Sleep", "Sleeping", "Slept"),
    ] {
        let description = format!("{said} it");
        let tensed = |running| line("x", Some(&description), running).0;
        assert_eq!(tensed(true), format!("{running} it"));
        assert_eq!(tensed(false), format!("{done} it"));
    }
}
