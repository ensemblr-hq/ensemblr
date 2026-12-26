//! Published copies: published as ciphertext, served with the reader's
//! shell, listed and unpublished (ADR 0095, 0098).

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_event::BlobHash;
use ensemblr_server::{ByteSize, PublishedAudience};
use ensemblr_sync::wire::{ErrorKind, PublishedUploadFile};
use sha2::{Digest as _, Sha256};

use crate::copy_support::{
    ADA, BOB, copy_of, file, new_id, on_disk, publish, push, scratch_stored, sealed_page, task,
    upload,
};
use crate::support::{Cli as _, TestServer, Web, machine};

const NOTES: &[u8] = b"sealed notes";
const DATA: &[u8] = &[0, 159, 146, 150, 1, 2];

/// Checks the headers every answer of encrypted bytes carries.
fn assert_ciphertext(answer: &Web) {
    assert_eq!(answer.status, 200);
    assert_eq!(
        answer.header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(answer.header("cache-control"), Some("no-store"));
    assert_eq!(answer.header("referrer-policy"), Some("no-referrer"));
    assert_eq!(
        answer.header("cross-origin-resource-policy"),
        Some("same-origin")
    );
    assert_eq!(answer.header("content-disposition"), None);
}

/// The script the shell inlines.
fn inlined_script(page: &str) -> &str {
    let start = page.find("<script>").unwrap() + "<script>".len();
    let end = page.find("</script>").unwrap();
    &page[start..end]
}

#[test]
fn a_copy_opens_as_the_readers_shell_and_serves_its_ciphertext() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let data = upload(&server, &ada, DATA);
    let copy = copy_of(
        task(1),
        "Plan my trip",
        vec![
            file("report/notes.md", NOTES, Some(notes)),
            file("huge.bin", DATA, None),
            file("data.bin", DATA, Some(data)),
        ],
    );

    let info = publish(&server, &ada, &copy);

    assert_eq!(info.id, copy.id);
    assert_eq!(
        info.url.as_deref(),
        Some(format!("https://sync.example.com/p/{}", info.id).as_str())
    );
    let page = server.web_get(&format!("/p/{}", info.id), None);
    assert_eq!(page.status, 200);
    assert_eq!(
        page.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(page.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(page.header("referrer-policy"), Some("no-referrer"));
    assert_eq!(page.header("cache-control"), Some("no-store"));
    assert_eq!(page.header("x-robots-tag"), Some("noindex, nofollow"));
    let text = page.text();
    let hash = STANDARD.encode(Sha256::digest(inlined_script(&text).as_bytes()));
    assert_eq!(
        page.header("content-security-policy"),
        Some(
            format!(
                "default-src 'none'; script-src 'sha256-{hash}'; connect-src 'self'; \
                 img-src 'self' blob:; style-src 'unsafe-inline'; base-uri 'none'; \
                 form-action 'self'; frame-ancestors 'none'"
            )
            .as_str()
        )
    );
    assert_eq!(text.matches("<script>").count(), 1);
    assert!(!text.contains("<!--reader-script-->"));
    assert!(!text.contains("Plan my trip"), "the server can't read it");

    let document = server.web_get(&format!("/p/{}/document", info.id), None);
    assert_ciphertext(&document);
    assert_eq!(document.body, sealed_page("Plan my trip"));
    let first = server.web_get(&format!("/p/{}/files/0", info.id), None);
    assert_ciphertext(&first);
    assert_eq!(first.body, NOTES);
    let third = server.web_get(&format!("/p/{}/files/2", info.id), None);
    assert_eq!(third.body, DATA);
    for missing in ["1", "3", "x"] {
        let answer = server.web_get(&format!("/p/{}/files/{missing}", info.id), None);
        assert_eq!(answer.status, 404, "file {missing}");
    }
    assert_eq!(server.web_get("/p/no-such-copy/document", None).status, 404);
}

#[test]
fn unpublishing_removes_the_page_and_files_unless_an_event_names_them() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let kept = upload(&server, &ada, NOTES);
    let lonely = upload(&server, &ada, DATA);
    push(
        &server,
        &ada,
        vec![scratch_stored(&server, (1, 1), task(1), kept)],
    );
    let files = || {
        vec![
            file("notes.md", NOTES, Some(kept)),
            file("data.bin", DATA, Some(lonely)),
        ]
    };
    let info = publish(&server, &ada, &copy_of(task(1), "Hello", files()));
    let other = publish(&server, &ada, &copy_of(task(1), "Hello", files()));

    server
        .run(server.client().unpublish(&ada, &info.id))
        .unwrap();
    for path in ["", "/document", "/files/0"] {
        let answer = server.web_get(&format!("/p/{}{path}", info.id), None);
        assert_eq!(answer.status, 404, "{path}");
    }
    assert!(
        on_disk(&server, &kept) && on_disk(&server, &lonely),
        "the other copy names both"
    );
    assert_eq!(
        server.web_get(&format!("/p/{}", other.id), None).status,
        200
    );

    server
        .run(server.client().unpublish(&ada, &other.id))
        .unwrap();
    assert!(on_disk(&server, &kept), "a Scratch event still names it");
    assert!(!on_disk(&server, &lonely), "nothing names it any more");
    let again = server
        .run(server.client().unpublish(&ada, &other.id))
        .unwrap_err();
    assert_eq!(again.kind(), Some(ErrorKind::NotFound));
}

#[test]
fn copies_are_listed_newest_first_and_only_their_account_unpublishes_them() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let first = publish(&server, &ada, &copy_of(task(1), "Hello", Vec::new()));
    server.clock.advance(Duration::from_secs(60));
    let second = publish(&server, &ada, &copy_of(task(1), "Hello", Vec::new()));

    let listed = server
        .run(server.client().published_copies(&ada, task(1)))
        .unwrap();
    let ids: Vec<_> = listed.copies.iter().map(|copy| copy.id.as_str()).collect();
    assert_eq!(ids, [second.id.as_str(), first.id.as_str()]);
    assert!(listed.copies[0].published > listed.copies[1].published);
    let others = server
        .run(server.client().published_copies(&bob, task(1)))
        .unwrap();
    assert_eq!(others.copies, []);
    let refused = server
        .run(server.client().unpublish(&bob, &first.id))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::NotFound));
    assert_eq!(
        server.web_get(&format!("/p/{}", first.id), None).status,
        200
    );
}

#[test]
fn a_server_without_an_address_answers_the_id_alone() {
    let server = TestServer::start_with(|config| config.address = None);
    let ada = server.machine_token(ADA, machine(1));
    let info = publish(&server, &ada, &copy_of(task(1), "Hi", Vec::new()));
    assert_eq!(info.url, None);
}

#[test]
fn a_taken_or_malformed_id_a_bad_page_or_a_missing_blob_is_refused() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let refuse = |copy: &ensemblr_sync::wire::PublishedUpload, says: &str| {
        let refused = server.run(server.client().publish(&ada, copy)).unwrap_err();
        assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest), "{says}");
        assert!(refused.to_string().contains(says), "{refused}");
    };
    let made = copy_of(task(1), "Hi", Vec::new());
    publish(&server, &ada, &made);

    refuse(&made, "already has this id");
    for id in ["short", &"+".repeat(43), &"A".repeat(44)] {
        let mut odd = copy_of(task(1), "Hi", Vec::new());
        odd.id = id.to_owned();
        refuse(&odd, "32 random bytes");
    }
    let mut garbled = copy_of(task(1), "Hi", Vec::new());
    garbled.document = "not base64!".to_owned();
    refuse(&garbled, "isn't base64");
    let mut tiny = copy_of(task(1), "Hi", Vec::new());
    tiny.document = STANDARD.encode(b"too short");
    refuse(&tiny, "an encrypted page holds");
    let mut ghost = copy_of(task(1), "Hi", Vec::new());
    ghost.files.push(PublishedUploadFile {
        number: 4,
        blob: BlobHash::of(b"never uploaded"),
    });
    refuse(&ghost, "file 4 names a blob");
    let mine = upload(&server, &ada, NOTES);
    let mut twice = copy_of(task(1), "Hi", Vec::new());
    for _ in 0..2 {
        twice.files.push(PublishedUploadFile {
            number: 0,
            blob: mine,
        });
    }
    refuse(&twice, "lists file 0 twice");
    // Another Account's blob isn't this Account's to publish.
    let bob = server.machine_token(BOB, machine(2));
    let theirs = upload(&server, &bob, DATA);
    refuse(
        &copy_of(task(1), "Hi", vec![file("n.md", DATA, Some(theirs))]),
        "file 0 names a blob",
    );
}

#[test]
fn a_document_counts_against_the_accounts_limit() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::bytes(1200));
    let ada = server.machine_token(ADA, machine(1));
    let long = "word ".repeat(200);
    let refused = server
        .run(
            server
                .client()
                .publish(&ada, &copy_of(task(1), &long, Vec::new())),
        )
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::AccountFull), "{refused}");
    publish(&server, &ada, &copy_of(task(1), "short", Vec::new()));
}

#[test]
fn with_nobody_allowed_publishing_is_refused_and_nothing_of_a_copy_is_served() {
    let mut server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let info = publish(
        &server,
        &ada,
        &copy_of(task(1), "Hi", vec![file("n.md", NOTES, Some(notes))]),
    );
    server.restart_with(|config| config.published.open_to = PublishedAudience::Nobody);

    let refused = server
        .run(
            server
                .client()
                .publish(&ada, &copy_of(task(1), "Hi", Vec::new())),
        )
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::NotAllowed));
    assert!(refused.to_string().contains("turned off"), "{refused}");
    for path in ["", "/document", "/files/0"] {
        let answer = server.web_get(&format!("/p/{}{path}", info.id), None);
        assert_eq!(answer.status, 404, "{path}");
    }
}

#[test]
fn with_accounts_only_a_visitor_signs_in_on_the_copys_own_address() {
    let server = TestServer::start_with(|config| {
        config.published.open_to = PublishedAudience::Accounts;
    });
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let info = publish(
        &server,
        &ada,
        &copy_of(
            task(1),
            "Plan my trip",
            vec![file("notes.md", NOTES, Some(notes))],
        ),
    );
    let page_path = format!("/p/{}", info.id);

    let asked = server.web_get(&page_path, None);
    assert_eq!(asked.status, 200);
    assert!(asked.text().contains("Sign in"), "{}", asked.text());
    assert!(!asked.text().contains("<script"));
    assert!(!asked.text().contains("action="), "the form keeps the #key");
    for path in ["/document", "/files/0"] {
        let answer = server.web_get(&format!("{page_path}{path}"), None);
        assert_eq!(answer.status, 403, "{path}");
    }

    // Nobody signs up here: a stranger gets no code.
    let stranger = server.web_post(&page_path, "email=eve%40example.com");
    assert_eq!(stranger.status, 200);
    assert!(stranger.text().contains("Only people with an Account"));
    assert!(
        server
            .mailer
            .last_code(&crate::support::address("eve@example.com"))
            .is_none()
    );
    let asked_for = server.web_post(&page_path, "email=ada%40example.com");
    assert_eq!(asked_for.status, 200);
    assert!(asked_for.text().contains("Enter the code"));
    let code = server.code_for(ADA);

    let other = if code == "000000" { "000001" } else { "000000" };
    let wrong = server.web_post(&page_path, &format!("email=ada%40example.com&code={other}"));
    assert_eq!(wrong.status, 200);
    assert_eq!(wrong.header("set-cookie"), None);
    let form = format!("email=ada%40example.com&code={code}");
    let signed_in = server.web_post(&page_path, &form);
    assert_eq!(signed_in.status, 303);
    assert_eq!(signed_in.header("location"), Some(page_path.as_str()));
    let cookie = signed_in.header("set-cookie").unwrap().to_owned();
    for part in [
        "concierge_session=",
        "Path=/p",
        "HttpOnly",
        "SameSite=Lax",
        "Max-Age=2592000",
        "Secure",
    ] {
        assert!(cookie.contains(part), "{part} in {cookie}");
    }
    let token = cookie.split(';').next().unwrap().to_owned();

    let opened = server.web_get(&page_path, Some(&token));
    assert_eq!(opened.status, 200);
    assert!(opened.text().contains("<script>"), "the reader's shell");
    let document = server.web_get(&format!("{page_path}/document"), Some(&token));
    assert_eq!(document.body, sealed_page("Plan my trip"));
    let file = server.web_get(&format!("{page_path}/files/0"), Some(&token));
    assert_eq!(file.body, NOTES);
    let burned = server.web_post(&page_path, &form);
    assert_eq!(burned.header("set-cookie"), None, "a code works once");

    server.clock.advance(Duration::from_hours(31 * 24));
    let later = server.web_get(&format!("{page_path}/document"), Some(&token));
    assert_eq!(later.status, 403);
}

#[test]
fn the_sign_in_form_answers_nothing_when_the_server_isnt_asking_for_one() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let info = publish(&server, &ada, &copy_of(task(1), "Hi", Vec::new()));

    let answer = server.web_post(&format!("/p/{}", info.id), "email=ada%40example.com");

    assert_eq!(answer.status, 404);
    assert_eq!(server.web_get("/p/no-such-copy", None).status, 404);
    assert_eq!(
        server.web_get(&format!("/p/{}", new_id()), None).status,
        404
    );
}

#[test]
fn the_cli_lists_copies_without_titles_and_unpublishes_one_with_its_files() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let info = publish(
        &server,
        &ada,
        &copy_of(task(1), "Hi", vec![file("notes.md", NOTES, Some(notes))]),
    );

    let listed = server.cli(&["published", "list"]);
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let table = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(table.starts_with("COPY"), "{table}");
    assert!(table.contains(&info.id) && table.contains(ADA), "{table}");
    assert!(!table.to_lowercase().contains("title"), "{table}");

    let output = server.cli(&["unpublish", &info.id]);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 404);
    assert!(!on_disk(&server, &notes));
    let empty = server.cli(&["published", "list"]);
    assert_eq!(
        String::from_utf8_lossy(&empty.stdout).trim(),
        "No Published copies."
    );
}

#[test]
fn a_client_asking_for_pages_without_end_is_slowed_down() {
    let server = TestServer::start();
    for _ in 0..300 {
        assert_eq!(server.web_get("/p/nothing-here", None).status, 404);
    }
    let slowed = server.web_get("/p/nothing-here", None);
    assert_eq!(slowed.status, 429);
    assert_eq!(slowed.header("retry-after"), Some("60"));
    assert_eq!(
        server.web_get("/p/nothing-here/document", None).status,
        429,
        "the window is one for the page, its ciphertext and its sign-in"
    );
    server.clock.advance(Duration::from_mins(1));
    assert_eq!(server.web_get("/p/nothing-here", None).status, 404);
}
