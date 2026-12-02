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
fn a_port_is_read_from_the_lines_popular_servers_print() {
    for (output, port) in [
        ("Example app listening on port 3000\n", 3000),
        ("myapp:server Listening on port 3001 +0ms\n", 3001),
        ("Server is running at PORT 8000.\n", 8000),
        ("Server is ready on port: 9000\n", 9000),
        ("Listening on port=4040\n", 4040),
        (
            "o.s.b.w.embedded.tomcat.TomcatWebServer : Tomcat started on port 8080 (http) with context path '/'\n",
            8080,
        ),
        (
            "Tomcat started on port(s): 8081 (http) with context path ''\n",
            8081,
        ),
        ("[GIN-debug] Listening and serving HTTP on :8082\n", 8082),
        ("2026/12/03 00:12:01 listening at :8083\n", 8083),
        (
            "INFO:     Uvicorn running on http://127.0.0.1:8000 (Press CTRL+C to quit)\n",
            8000,
        ),
        ("Now listening on: http://localhost:5000\n", 5000),
        ("\u{2502} Local    http://localhost:4321/\n", 4321),
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            Some(port),
            "{output:?}"
        );
    }
}

#[test]
fn a_port_a_line_calls_taken_or_failed_is_passed_over() {
    for output in [
        "? Something is already running on port 3000.\n",
        "Error: listen EADDRINUSE: address already in use 127.0.0.1:3000\n",
        "Port 5173 is in use, trying another one...\n",
        "\u{26a0} Port 3000 is in use, trying 3001 instead.\n",
        "Failed to start server on port 8080\n",
        "[vite] http proxy error: /api\nError: connect ECONNREFUSED 127.0.0.1:8080\n",
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            None,
            "{output:?}"
        );
    }
    assert_eq!(
        Scanner::default()
            .feed(b"Port 5173 is in use, trying another one...\n  Local: http://localhost:5174/\n"),
        Some(5174)
    );
}

#[test]
fn a_helpers_or_a_databases_port_printed_first_gives_way_to_the_apps() {
    for (output, port) in [
        (
            "o.s.b.d.a.OptionalLiveReloadServer : LiveReload server is running on port 35729\n\
             o.s.b.w.e.tomcat.TomcatWebServer : Tomcat started on port 8080 (http) with context path '/'\n",
            8080,
        ),
        (
            "    LiveReload address: http://127.0.0.1:35729\n    Server address: http://127.0.0.1:4000/\n",
            4000,
        ),
        (
            "o.f.c.i.database.base.BaseDatabaseType : Database: jdbc:postgresql://localhost:5432/app (PostgreSQL 16.1)\n\
             o.s.b.w.e.tomcat.TomcatWebServer : Tomcat started on port 8081 (http)\n",
            8081,
        ),
        (
            "Debugger listening on ws://127.0.0.1:9229/0f2c1e5a-8b1d-4c1a-9d3e-2f6a7b8c9d0e\n\
             For help, see: https://nodejs.org/en/docs/inspector\nExample app listening on port 3000\n",
            3000,
        ),
        (
            "Datasource \"db\": PostgreSQL database \"app\", schema \"public\" at \"localhost:5432\"\n\
             \n  - Local:        http://localhost:3001\n",
            3001,
        ),
        (
            "Connected to redis://localhost:6379 and mongodb://127.0.0.1:27017/app\nListening on http://localhost:3002/\n",
            3002,
        ),
        (
            "Connecting to postgresql://postgres:postgres@localhost:5432/app\n\
             Using redis://default:secret@127.0.0.1:6379\nServer listening on port 3005\n",
            3005,
        ),
        ("Compiled with 0 errors, listening on port 3003\n", 3003),
        ("failover ready, listening on port 3004\n", 3004),
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            Some(port),
            "{output:?}"
        );
    }
}

#[test]
fn a_port_without_a_listening_word_before_it_is_none() {
    for output in [
        "Tomcat initialized with port 8080 (http)\n",
        "export PORT=3000\n",
        "transport 3000\n",
        "{\"msg\":\"Waiting for connections\",\"attr\":{\"port\":27017}}\n",
        "listening on IPv4 address \"0.0.0.0\", port 5432\n",
        "Server running on: 3000\n",
        "started at 12:30 today\n",
        "upon :3000\n",
        "on     port 3000\n",
    ] {
        assert_eq!(
            Scanner::default().feed(output.as_bytes()),
            None,
            "{output:?}"
        );
    }
}

#[test]
fn a_refusal_far_back_on_the_line_still_counts_after_a_chunk_ends() {
    let mut scanner = Scanner::default();
    let line = format!("already busy {} on port 3000\n", "x".repeat(80));
    let (first, second) = line.as_bytes().split_at(line.len() - 2);

    assert_eq!(scanner.feed(first), None);
    assert_eq!(scanner.feed(second), None);
}

#[test]
fn a_port_word_split_across_chunks_is_still_found() {
    let output = b"compiled. Example app listening on port(s): 30002 (http)\n";
    for split in 1..output.len() {
        let mut scanner = Scanner::default();
        let (first, second) = output.split_at(split);

        let found = scanner.feed(first).or_else(|| scanner.feed(second));

        assert_eq!(found, Some(30002), "split at {split}");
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
