//! `concierge memory` and `concierge skill` against an in-process daemon
//! (ADR 0090). Text goes in with `--file`, as stdin is closed here.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;

use support::{HANDSHAKE, Harness, REPLY, text};

const SKILL: &str =
    "---\nname: tidy-invoices\ndescription: Use when sorting invoices.\n---\n\nRename them.\n";

async fn project(harness: &Harness) {
    let output = harness.concierge(&["project", "create", "Taxes"]).await;
    assert!(output.status.success(), "{output:?}");
}

fn input(harness: &Harness, name: &str, contents: &str) -> String {
    let path = harness.directory.path().join(name);
    fs::write(&path, contents).unwrap();
    path.display().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_memory_file_is_written_listed_shown_and_deleted_with_its_index_line() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    project(&harness).await;
    let index = input(
        &harness,
        "index.md",
        "- [Tone](tone.md) - how to sound\n- [Other](other.md) - kept\n",
    );
    let tone = input(
        &harness,
        "tone.md",
        "---\nname: Tone\ndescription: How to sound\n---\nPlain.\n",
    );
    for (file, from) in [("MEMORY.md", &index), ("tone.md", &tone)] {
        let output = harness
            .concierge(&["memory", "write", "taxes", file, "--file", from])
            .await;
        assert!(output.status.success(), "{output:?}");
    }

    let listed = harness.concierge(&["memory", "list", "taxes"]).await;
    let shown = harness
        .concierge(&["memory", "show", "taxes", "tone.md"])
        .await;

    let listed = text(&listed.stdout);
    assert!(listed.contains("MEMORY.md"), "{listed}");
    assert!(
        listed.find("MEMORY.md") < listed.find("tone.md"),
        "{listed}"
    );
    assert!(listed.contains("How to sound"), "{listed}");
    assert!(text(&shown.stdout).contains("Plain."));

    let deleted = harness
        .concierge(&["memory", "delete", "taxes", "tone.md"])
        .await;
    assert!(deleted.status.success(), "{deleted:?}");
    let index = harness
        .concierge(&["memory", "show", "taxes", "MEMORY.md"])
        .await;
    let index = text(&index.stdout);
    assert!(!index.contains("tone.md"), "{index}");
    assert!(index.contains("other.md"), "{index}");
    let gone = harness
        .concierge(&["memory", "show", "taxes", "tone.md"])
        .await;
    assert!(!gone.status.success());
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_commands_refuse_an_unknown_project() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["memory", "list", "nowhere"]).await;

    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("no Project"), "{output:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_write_refuses_a_name_that_is_not_a_markdown_file() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    project(&harness).await;
    let from = input(&harness, "x.md", "text");

    let output = harness
        .concierge(&["memory", "write", "taxes", "../x.txt", "--file", &from])
        .await;

    assert!(!output.status.success());
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_write_without_a_file_or_piped_stdin_reads_nothing_and_writes_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    project(&harness).await;

    let output = harness
        .concierge(&[
            "memory",
            "write",
            "taxes",
            "tone.md",
            "--file",
            "/nowhere/x.md",
        ])
        .await;

    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("couldn't read"), "{output:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skill_is_saved_listed_shown_switched_off_and_deleted() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let from = input(&harness, "SKILL.md", SKILL);

    let saved = harness.concierge(&["skill", "save", "--file", &from]).await;
    assert!(saved.status.success(), "{saved:?}");
    assert_eq!(text(&saved.stdout), "tidy-invoices\n");

    let listed = text(&harness.concierge(&["skill", "list"]).await.stdout);
    assert!(listed.contains("tidy-invoices"), "{listed}");
    assert!(listed.contains("on"), "{listed}");
    let shown = harness.concierge(&["skill", "show", "tidy-invoices"]).await;
    assert_eq!(text(&shown.stdout), SKILL);

    let off = harness
        .concierge(&["skill", "disable", "tidy-invoices"])
        .await;
    assert!(off.status.success(), "{off:?}");
    let listed = text(&harness.concierge(&["skill", "list"]).await.stdout);
    assert!(listed.contains("off"), "{listed}");
    let on = harness
        .concierge(&["skill", "enable", "tidy-invoices"])
        .await;
    assert!(on.status.success(), "{on:?}");

    let deleted = harness
        .concierge(&["skill", "delete", "tidy-invoices"])
        .await;
    assert!(deleted.status.success(), "{deleted:?}");
    let listed = text(&harness.concierge(&["skill", "list"]).await.stdout);
    assert!(!listed.contains("tidy-invoices"), "{listed}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_save_with_replace_renames_the_skill() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let old = input(&harness, "old.md", SKILL);
    let new = input(
        &harness,
        "new.md",
        &SKILL.replace("tidy-invoices", "sort-invoices"),
    );
    harness.concierge(&["skill", "save", "--file", &old]).await;

    let renamed = harness
        .concierge(&[
            "skill",
            "save",
            "--replace",
            "tidy-invoices",
            "--file",
            &new,
        ])
        .await;

    assert!(renamed.status.success(), "{renamed:?}");
    assert_eq!(text(&renamed.stdout), "sort-invoices\n");
    let listed = text(&harness.concierge(&["skill", "list"]).await.stdout);
    assert!(listed.contains("sort-invoices"), "{listed}");
    assert!(!listed.contains("tidy-invoices"), "{listed}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_save_refuses_a_skill_without_a_description() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let from = input(&harness, "bad.md", "---\nname: bad\n---\nbody\n");

    let output = harness.concierge(&["skill", "save", "--file", &from]).await;

    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("description"), "{output:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn skill_help_explains_the_front_matter() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["skill", "save", "--help"]).await;

    let help = text(&output.stdout);
    assert!(help.contains("name: tidy-invoices"), "{help}");
    assert!(help.contains("description:"), "{help}");
    assert!(help.contains("64 KiB"), "{help}");
    harness.stop().await;
}
