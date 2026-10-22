//! Published copies: published, opened in a browser, listed and
//! unpublished (ADR 0095).

use std::time::Duration;

use concierge_event::BlobHash;
use concierge_server::{ByteSize, PublishedAudience};
use concierge_sync::wire::{ErrorKind, PublishedEntryKind};

use crate::copy_support::{
    ADA, BOB, copy_of, file, on_disk, publish, push, scratch_stored, task, upload,
};
use crate::support::{TestServer, machine};

const NOTES: &[u8] = b"# Notes\nline two\n";
const DATA: &[u8] = &[0, 159, 146, 150, 1, 2];

#[test]
fn a_published_copy_opens_with_no_cookie_and_its_files_download() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let data = upload(&server, &ada, DATA);
    let copy = copy_of(
        task(1),
        "Plan my trip",
        vec![
            file("report/notes.md", NOTES, Some(notes)),
            file("data.bin", DATA, Some(data)),
            file("huge.bin", DATA, None),
        ],
    );

    let info = publish(&server, &ada, &copy);

    assert_eq!(info.id.len(), 43);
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
    assert!(page.header("content-security-policy").is_some());
    assert_eq!(page.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(page.header("referrer-policy"), Some("no-referrer"));
    assert_eq!(page.header("cache-control"), Some("no-store"));
    assert_eq!(page.header("x-robots-tag"), Some("noindex, nofollow"));
    assert!(page.text().contains("Plan my trip"), "{}", page.text());

    let text = server.web_get(&format!("/p/{}/files/0", info.id), None);
    assert_eq!(text.status, 200);
    assert_eq!(text.body, NOTES);
    assert_eq!(
        text.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(text.header("content-disposition"), None);
    assert_eq!(text.header("x-content-type-options"), Some("nosniff"));
    let saved = server.web_get(&format!("/p/{}/files/0?download", info.id), None);
    assert_eq!(saved.body, NOTES);
    assert_eq!(
        saved.header("content-disposition"),
        Some("attachment; filename*=UTF-8''notes.md")
    );
    let binary = server.web_get(&format!("/p/{}/files/1", info.id), None);
    assert_eq!(binary.body, DATA);
    assert_eq!(
        binary.header("content-type"),
        Some("application/octet-stream")
    );
    assert!(
        binary
            .header("content-disposition")
            .unwrap()
            .starts_with("attachment")
    );
    for missing in ["2", "9", "x"] {
        let answer = server.web_get(&format!("/p/{}/files/{missing}", info.id), None);
        assert_eq!(answer.status, 404, "file {missing}");
    }
}

#[test]
fn an_svg_is_sandboxed_and_a_picture_is_inline() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    let png = [137, 80, 78, 71];
    let copy = copy_of(
        task(1),
        "Draw",
        vec![
            file("logo.svg", svg, Some(upload(&server, &ada, svg))),
            file("dot.PNG", &png, Some(upload(&server, &ada, &png))),
        ],
    );
    let info = publish(&server, &ada, &copy);

    let drawn = server.web_get(&format!("/p/{}/files/0", info.id), None);
    assert_eq!(drawn.header("content-type"), Some("image/svg+xml"));
    assert!(
        drawn
            .header("content-security-policy")
            .unwrap()
            .starts_with("sandbox;")
    );
    let picture = server.web_get(&format!("/p/{}/files/1", info.id), None);
    assert_eq!(picture.header("content-type"), Some("image/png"));
    assert_eq!(picture.header("content-disposition"), None);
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
    let copy = copy_of(
        task(1),
        "Hello",
        vec![
            file("notes.md", NOTES, Some(kept)),
            file("data.bin", DATA, Some(lonely)),
        ],
    );
    let info = publish(&server, &ada, &copy);
    let other = publish(&server, &ada, &copy);

    server
        .run(server.client().unpublish(&ada, &info.id))
        .unwrap();
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 404);
    assert_eq!(
        server
            .web_get(&format!("/p/{}/files/0", info.id), None)
            .status,
        404
    );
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
    let copy = copy_of(task(1), "Hello", Vec::new());
    let first = publish(&server, &ada, &copy);
    server.clock.advance(Duration::from_secs(60));
    let second = publish(&server, &ada, &copy);

    let listed = server
        .run(server.client().published_copies(&ada, task(1)))
        .unwrap();
    let ids: Vec<_> = listed.copies.iter().map(|copy| copy.id.as_str()).collect();
    assert_eq!(ids, [second.id.as_str(), first.id.as_str()]);
    assert_ne!(first.id, second.id);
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
fn html_in_a_message_never_reaches_the_page_as_markup() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let copy = copy_of(task(1), "<script>alert(1)</script>", Vec::new());
    let info = publish(&server, &ada, &copy);

    let page = server.web_get(&format!("/p/{}", info.id), None).text();

    assert!(!page.contains("<script"), "{page}");
}

#[test]
fn a_server_without_an_address_answers_the_id_alone() {
    let server = TestServer::start_with(|config| config.address = None);
    let ada = server.machine_token(ADA, machine(1));
    let info = publish(&server, &ada, &copy_of(task(1), "Hi", Vec::new()));
    assert_eq!(info.url, None);
}

#[test]
fn a_copy_that_names_a_missing_file_or_blob_is_refused() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ghost = BlobHash::of(b"never uploaded");
    let missing = copy_of(task(1), "Hi", vec![file("ghost.md", b"x", Some(ghost))]);
    let refused = server
        .run(server.client().publish(&ada, &missing))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest));
    assert!(refused.to_string().contains("ghost.md"), "{refused}");

    let mut stray = copy_of(task(1), "Hi", Vec::new());
    stray.entries.push(concierge_sync::wire::PublishedEntry {
        at: 2,
        subagent: None,
        kind: PublishedEntryKind::Output {
            file: 3,
            created: false,
        },
    });
    let refused = server
        .run(server.client().publish(&ada, &stray))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest));
    // Another Account's blob isn't this Account's to publish.
    let bob = server.machine_token(BOB, machine(2));
    let theirs = upload(&server, &bob, NOTES);
    let borrowed = copy_of(task(1), "Hi", vec![file("n.md", NOTES, Some(theirs))]);
    let refused = server
        .run(server.client().publish(&ada, &borrowed))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest));
}

#[test]
fn a_document_counts_against_the_accounts_limit() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::bytes(400));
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
fn with_nobody_allowed_publishing_is_refused_and_no_page_opens() {
    let mut server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let info = publish(&server, &ada, &copy_of(task(1), "Hi", Vec::new()));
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
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 404);
}

#[test]
fn with_accounts_only_a_visitor_signs_in_with_an_emailed_code() {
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
    assert!(!asked.text().contains("Plan my trip"));
    assert_eq!(
        server.web_get(&format!("{page_path}/files/0"), None).status,
        403
    );

    // Nobody signs up here: a stranger gets no code.
    let stranger = server.web_post(&format!("{page_path}/code"), "email=eve%40example.com");
    assert_eq!(stranger.status, 200);
    assert!(stranger.text().contains("Only people with an Account"));
    assert!(
        server
            .mailer
            .last_code(&crate::support::address("eve@example.com"))
            .is_none()
    );
    let asked_for = server.web_post(&format!("{page_path}/code"), "email=ada%40example.com");
    assert_eq!(asked_for.status, 200);
    let code = server.code_for(ADA);

    let wrong = server.web_post(
        &format!("{page_path}/sign-in"),
        "email=ada%40example.com&code=000000",
    );
    assert_eq!(wrong.status, 200);
    assert_eq!(wrong.header("set-cookie"), None);
    let form = format!("email=ada%40example.com&code={code}");
    let signed_in = server.web_post(&format!("{page_path}/sign-in"), &form);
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
    assert!(opened.text().contains("Plan my trip"), "{}", opened.text());
    let file = server.web_get(&format!("{page_path}/files/0"), Some(&token));
    assert_eq!(file.body, NOTES);
    let burned = server.web_post(&format!("{page_path}/sign-in"), &form);
    assert_eq!(burned.header("set-cookie"), None, "a code works once");

    server.clock.advance(Duration::from_hours(31 * 24));
    let later = server.web_get(&page_path, Some(&token));
    assert!(!later.text().contains("Plan my trip"));
}

#[test]
fn the_sign_in_forms_answer_nothing_when_the_server_isnt_asking_for_one() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let info = publish(&server, &ada, &copy_of(task(1), "Hi", Vec::new()));

    let answer = server.web_post(&format!("/p/{}/code", info.id), "email=ada%40example.com");

    assert_eq!(answer.status, 404);
    assert_eq!(server.web_get("/p/no-such-copy", None).status, 404);
}

#[test]
fn the_cli_unpublishes_a_copy_and_removes_its_files() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let notes = upload(&server, &ada, NOTES);
    let info = publish(
        &server,
        &ada,
        &copy_of(task(1), "Hi", vec![file("notes.md", NOTES, Some(notes))]),
    );

    let output = server.cli(&["unpublish", &info.id]);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 404);
    assert!(!on_disk(&server, &notes));
}
