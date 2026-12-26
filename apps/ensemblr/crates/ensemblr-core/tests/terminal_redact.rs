//! The redactor (plan §3.9): values found across chunks, the longest of
//! two that start together, as little held back as can be, the empty fast
//! path, the flush at the end, and the password's echo masked until the
//! next newline.

use ensemblr_core::terminal::Redactor;

fn redactor(values: &[(&str, &str)]) -> Redactor {
    Redactor::with(
        values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.as_bytes().to_vec()))
            .collect(),
    )
}

/// Everything `redactor` lets out of `chunks`, flushed at the end.
fn through(redactor: &mut Redactor, chunks: &[&str]) -> String {
    let mut out = Vec::new();
    for chunk in chunks {
        redactor.apply(chunk.as_bytes(), &mut out);
    }
    redactor.flush(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn a_value_split_across_three_chunks_is_replaced_by_its_name() {
    let mut redactor = redactor(&[("API_TOKEN", "sk-0123456789")]);

    let out = through(&mut redactor, &["token=sk-01", "23456", "789 done\n"]);

    assert_eq!(out, "token=[redacted:API_TOKEN] done\n");
}

#[test]
fn a_multi_line_value_is_replaced_as_a_terminal_writes_it() {
    let mut redactor = redactor(&[("KEY", "-----BEGIN-----\nabc123\n-----END-----")]);

    let out = through(
        &mut redactor,
        &["-----BEGIN-----\r\nabc1", "23\r\n-----END-----\r\n"],
    );
    let plain = through(&mut redactor, &["-----BEGIN-----\nabc123\n-----END-----\n"]);

    assert_eq!(out, "[redacted:KEY]\r\n");
    assert_eq!(plain, "[redacted:KEY]\n");
}

#[test]
fn two_values_are_each_replaced_wherever_they_occur() {
    let mut redactor = redactor(&[("A", "alpha-secret"), ("B", "beta-secret")]);

    let out = through(
        &mut redactor,
        &["beta-secret alpha-", "secret beta-secretbeta-secret\n"],
    );

    assert_eq!(out, "[redacted:B] [redacted:A] [redacted:B][redacted:B]\n");
}

#[test]
fn of_two_values_that_start_together_the_longer_wins() {
    let mut redactor = redactor(&[("SHORT", "hunter"), ("LONG", "hunter2-long")]);

    let out = through(&mut redactor, &["x hunter2-lo", "ng y hunter z\n"]);

    assert_eq!(out, "x [redacted:LONG] y [redacted:SHORT] z\n");
}

#[test]
fn only_a_possible_start_of_a_value_is_held_back() {
    let mut redactor = redactor(&[("T", "secret-value")]);
    let mut out = Vec::new();

    redactor.apply(b"$ prompt> ", &mut out);
    assert_eq!(out, b"$ prompt> ", "a shell's prompt shows at once");

    out.clear();
    redactor.apply(b"echo sec", &mut out);
    assert_eq!(out, b"echo ");
    out.clear();
    redactor.apply(b"ond\n", &mut out);
    assert_eq!(out, b"second\n");
}

#[test]
fn what_is_held_back_comes_out_when_the_output_ends() {
    let mut redactor = redactor(&[("T", "secret-value")]);

    assert_eq!(
        through(&mut redactor, &["the end: secret-val"]),
        "the end: secret-val"
    );
}

#[test]
fn a_redactor_with_nothing_to_find_changes_nothing_and_says_so() {
    let mut none = Redactor::none();
    let mut empty = redactor(&[("EMPTY", "")]);

    assert!(none.is_empty());
    assert!(empty.is_empty(), "an empty value is ignored");
    assert_eq!(through(&mut none, &["a", "b\n"]), "ab\n");
    assert_eq!(through(&mut empty, &["a", "b\n"]), "ab\n");
    assert!(!redactor(&[("T", "x")]).is_empty());
}

#[test]
fn a_passwords_echo_is_masked_until_the_next_newline() {
    let mut redactor = Redactor::none();
    redactor.mask_echo(b"hunter2".to_vec());
    assert!(!redactor.is_empty());

    let out = through(&mut redactor, &["hun", "ter2\r\n", "hunter2 again\n"]);

    assert_eq!(out, "••••••••\r\nhunter2 again\n");
    assert!(redactor.is_empty(), "the echo is forgotten");
}

#[test]
fn an_echo_after_the_newline_is_left_as_it_is() {
    let mut redactor = Redactor::none();
    redactor.mask_echo(b"pw".to_vec());

    assert_eq!(through(&mut redactor, &["ok\npw\n"]), "ok\npw\n");
}

#[test]
fn its_debug_names_the_values_but_never_shows_them() {
    let mut redactor = redactor(&[("API_TOKEN", "sk-0123456789")]);
    redactor.mask_echo(b"hunter2".to_vec());

    let debug = format!("{redactor:?}");

    assert!(debug.contains("API_TOKEN"), "{debug}");
    assert!(
        !debug.contains("sk-0123456789") && !debug.contains("hunter2"),
        "{debug}"
    );
}
