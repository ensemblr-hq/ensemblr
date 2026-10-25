//! The detectors every terminal runs, seen or not (plan §3.8): a script's
//! password prompt, the port a run script listens on, and the links in a
//! row.

use ensemblr_core::terminal::listening::Scanner;
use ensemblr_core::terminal::{links, prompt};

#[test]
fn the_prompts_of_sudo_doas_ssh_and_git_are_found_in_each_language() {
    for line in [
        "[sudo] password for philipp: ",
        "[sudo: authenticate] Password:",
        "doas (philipp@host) password:",
        "Enter passphrase for key '/home/philipp/.ssh/id_ed25519': ",
        "Password for 'https://philipp@github.com':",
        "Passwort:",
        "Mot de passe :",
        "Contraseña:",
        "[sudo] пароль для philipp: ",
        "[sudo] κωδικός πρόσβασης για τον philipp:",
        "ПАРОЛЬ：",
        "  PASSWORD:  ",
    ] {
        assert_eq!(
            prompt::detect(line).as_deref(),
            Some(line.trim()),
            "{line:?}"
        );
    }
}

#[test]
fn a_line_that_names_a_password_without_asking_for_one_is_no_prompt() {
    for line in [
        "password",
        "Password reset complete.",
        "Enter your password",
        "Username:",
        "",
        "   ",
    ] {
        assert_eq!(prompt::detect(line), None, "{line:?}");
    }
    let long = format!("{}password:", "x".repeat(prompt::MAX_PROMPT));
    assert_eq!(prompt::detect(&long), None);
    let longest = format!("{}password:", "é".repeat(prompt::MAX_PROMPT - 10));
    assert!(
        prompt::detect(&longest).is_some(),
        "200 characters, not bytes"
    );
}

#[test]
fn a_port_is_read_from_each_kind_of_address() {
    for (output, port) in [
        ("  ➜  Local:   http://localhost:5173/\n", 5173),
        ("Listening on 127.0.0.1:8080\n", 8080),
        (
            "ready - started server on 0.0.0.0:3000, url: http://localhost:3000\n",
            3000,
        ),
        ("serving on [::1]:4000.\n", 4000),
        ("bound [::]:65535 ok\n", 65535),
        ("HTTPS://LOCALHOST:8443/x\n", 8443),
        ("│ http://localhost:3000 │\n", 3000),
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            Some(port),
            "{output:?}"
        );
    }
}

#[test]
fn what_isnt_a_listening_address_gives_no_port() {
    for output in [
        "localhost:8\n",
        "localhost:123456\n",
        "localhost:3000abc\n",
        "localhost:00\n",
        "example.com:3000\n",
        "127.0.0.2:3000\n",
        "localhost: 3000\n",
        "localhost:70000\n",
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            None,
            "{output:?}"
        );
    }
}

#[test]
fn an_address_split_across_chunks_is_still_found() {
    let output = b"compiled. Listening on http://localhost:30001/ now\n";
    for split in 1..output.len() {
        let mut scanner = Scanner::default();
        let (first, second) = output.split_at(split);

        let found = scanner.feed(first).or_else(|| scanner.feed(second));

        assert_eq!(found, Some(30001), "split at {split}");
    }
}

#[test]
fn digits_at_a_chunks_end_wait_for_the_next_one() {
    let mut scanner = Scanner::default();

    assert_eq!(scanner.feed(b"on localhost:30"), None);
    assert_eq!(scanner.feed(b"00\n"), Some(3000));

    let mut scanner = Scanner::default();
    assert_eq!(scanner.feed(b"on localhost:12345"), None);
    assert_eq!(scanner.feed(b"6\n"), None, "six digits are no port");
}

#[test]
fn only_the_first_port_counts_even_across_a_long_run_of_output() {
    let mut scanner = Scanner::default();
    let noise = "x".repeat(10_000);

    assert_eq!(scanner.feed(noise.as_bytes()), None);
    assert_eq!(
        scanner.feed(b"a: localhost:00 b: localhost:4321 c: localhost:9999\n"),
        Some(4321)
    );
}

fn found(text: &str) -> Vec<&str> {
    links::detect(text)
        .into_iter()
        .map(|range| &text[range])
        .collect()
}

#[test]
fn links_end_at_whitespace_quotes_and_angle_brackets() {
    assert_eq!(
        found("see https://example.com/a?b=1 and http://x.dev/\"q\""),
        ["https://example.com/a?b=1", "http://x.dev/"]
    );
    assert_eq!(found("<https://example.com/x>"), ["https://example.com/x"]);
    assert_eq!(
        found("'http://a.b/c' `http://d.e`"),
        ["http://a.b/c", "http://d.e"]
    );
    assert_eq!(
        found("no links, http:// alone, ftp://x.y, httpx://z"),
        [] as [&str; 0]
    );
}

#[test]
fn a_links_closing_bracket_and_last_punctuation_stay_out_unless_it_opens_them() {
    assert_eq!(
        found("(see https://example.com/x)."),
        ["https://example.com/x"]
    );
    assert_eq!(
        found("https://en.wikipedia.org/wiki/Rust_(language), next"),
        ["https://en.wikipedia.org/wiki/Rust_(language)"]
    );
    assert_eq!(found("[https://a.b/[1]]"), ["https://a.b/[1]"]);
    assert_eq!(found("Go to https://a.b/c?!"), ["https://a.b/c"]);
}

#[test]
fn link_ranges_are_bytes_into_text_with_wide_characters() {
    let text = "→ 日本 https://例え.jp/パス end";

    let ranges = links::detect(text);

    assert_eq!(ranges.len(), 1);
    assert_eq!(&text[ranges[0].clone()], "https://例え.jp/パス");
}
