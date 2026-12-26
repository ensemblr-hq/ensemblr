use std::path::{Path, PathBuf};

use concierge_client::{NetworkSettings, ServerException, ServerHosts};

use super::{
    Entry, Hint, HostList, check, editable, request, shown_path, unreached, with_host, without_host,
};

fn settings() -> NetworkSettings {
    NetworkSettings {
        file: Some(PathBuf::from("/home/ada/.config/concierge/sandbox.json")),
        link: None,
        read_only: None,
        problem: None,
        claude_hosts: vec!["anthropic.com".to_owned(), "*.anthropic.com".to_owned()],
        folder_access_hosts: vec!["github.com".to_owned(), "*.github.com".to_owned()],
        allow: vec!["mcp.linear.app".to_owned(), "*.example.com".to_owned()],
        servers: vec![ServerException {
            name: "notes".to_owned(),
            read: vec![PathBuf::from("/home/ada/Notes")],
            write: Vec::new(),
            hosts: vec!["api.notes.app".to_owned()],
        }],
    }
}

fn notes() -> HostList {
    HostList::Server("notes".to_owned())
}

fn refusal(entry: Entry) -> String {
    match entry {
        Entry::Refused(why) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn nothing_typed_is_blank_and_says_nothing() {
    assert_eq!(check(&settings(), &HostList::Allow, "  "), Entry::Blank);
}

#[test]
fn a_new_host_is_ready_normalised_with_no_hints() {
    assert_eq!(
        check(&settings(), &HostList::Allow, " API.Paperless.Lan. "),
        Entry::Ready {
            host: "api.paperless.lan".to_owned(),
            hints: Vec::new(),
        }
    );
}

#[test]
fn a_host_already_in_the_list_or_under_its_wildcard_is_refused() {
    assert_eq!(
        refusal(check(&settings(), &HostList::Allow, "MCP.linear.app")),
        "`mcp.linear.app` is already in this list."
    );
    assert_eq!(
        refusal(check(&settings(), &HostList::Allow, "docs.example.com")),
        "`*.example.com` in this list already covers `docs.example.com`."
    );
}

#[test]
fn a_built_in_host_is_refused_naming_who_reaches_it() {
    assert_eq!(
        refusal(check(&settings(), &HostList::Allow, "github.com")),
        "Folder access reaches `github.com` already."
    );
    assert_eq!(
        refusal(check(&settings(), &HostList::Allow, "api.github.com")),
        "Folder access reaches `api.github.com` already, through `*.github.com`."
    );
    assert_eq!(
        refusal(check(&settings(), &notes(), "anthropic.com")),
        "Every level reaches `anthropic.com` already."
    );
}

#[test]
fn a_server_may_list_folder_access_and_user_hosts_since_sandboxed_lacks_them() {
    for host in ["github.com", "mcp.linear.app"] {
        assert!(matches!(
            check(&settings(), &notes(), host),
            Entry::Ready { .. }
        ));
    }
}

#[test]
fn a_wildcard_says_its_apex_needs_its_own_entry_unless_it_is_reached() {
    let Entry::Ready { hints, .. } = check(&settings(), &HostList::Allow, "*.paperless.lan") else {
        panic!("a new wildcard is ready");
    };
    assert_eq!(hints.len(), 1);
    assert!(!hints[0].warning);
    assert!(hints[0].text.contains("not paperless.lan itself"));

    let reached = NetworkSettings {
        allow: vec!["paperless.lan".to_owned()],
        ..settings()
    };
    assert_eq!(
        check(&reached, &HostList::Allow, "*.paperless.lan"),
        Entry::Ready {
            host: "*.paperless.lan".to_owned(),
            hints: Vec::new(),
        }
    );
}

#[test]
fn a_wildcard_over_a_shared_cdn_or_a_top_level_domain_warns_without_blocking() {
    let Entry::Ready { hints, .. } = check(&settings(), &HostList::Allow, "*.cloudfront.net")
    else {
        panic!("a CDN wildcard can still be added");
    };
    assert!(hints[0].warning);
    assert!(
        hints[0]
            .text
            .contains("cloudfront.net hosts sites for anyone")
    );

    let Entry::Ready { hints, .. } = check(&settings(), &HostList::Allow, "*.com") else {
        panic!("a top-level wildcard can still be added");
    };
    assert_eq!(
        hints,
        [Hint {
            text: "*.com covers every site under .com. List the hosts you need instead.".to_owned(),
            warning: true,
        }]
    );
}

#[test]
fn refused_hosts_that_folder_access_reaches_or_repeat_are_left_out() {
    let refused = [
        "mcp.linear.app",
        "Paperless.lan",
        "api.github.com",
        "paperless.lan",
        "not a host",
        "sentry.io",
    ]
    .map(str::to_owned);

    assert_eq!(
        unreached(&settings(), &refused),
        ["paperless.lan", "sentry.io"]
    );
}

#[test]
fn adding_and_removing_change_only_the_named_list() {
    let added = with_host(&settings(), &notes(), "api.notes.io");
    assert_eq!(notes().hosts(&added), ["api.notes.app", "api.notes.io"]);
    assert_eq!(added.allow, settings().allow);

    let removed = without_host(&settings(), &HostList::Allow, "*.example.com");
    assert_eq!(removed.allow, ["mcp.linear.app"]);
    assert_eq!(removed.servers, settings().servers);
    assert_eq!(HostList::Server("gone".to_owned()).hosts(&removed).len(), 0);
}

#[test]
fn a_save_sends_every_user_host_and_only_the_servers_that_changed() {
    let stored = settings();
    let unchanged = request(&stored, &with_host(&stored, &HostList::Allow, "sentry.io"));
    assert_eq!(
        unchanged.0,
        ["mcp.linear.app", "*.example.com", "sentry.io"]
    );
    assert_eq!(unchanged.1.len(), 0);

    let (allow, servers) = request(&stored, &without_host(&stored, &notes(), "api.notes.app"));
    assert_eq!(allow, stored.allow);
    assert_eq!(
        servers,
        [ServerHosts {
            name: "notes".to_owned(),
            hosts: Vec::new(),
        }]
    );
}

#[test]
fn only_a_readable_writable_file_can_be_edited() {
    assert!(editable(&settings()));
    for locked in [
        NetworkSettings {
            file: None,
            ..settings()
        },
        NetworkSettings {
            read_only: Some("It links into the Nix store.".to_owned()),
            ..settings()
        },
        NetworkSettings {
            problem: Some("It isn't valid JSON.".to_owned()),
            ..settings()
        },
    ] {
        assert!(!editable(&locked));
    }
}

#[test]
fn a_path_under_home_is_shown_from_the_tilde() {
    let home = Some(Path::new("/home/ada"));
    assert_eq!(
        shown_path(Path::new("/home/ada/.config/concierge/sandbox.json"), home),
        "~/.config/concierge/sandbox.json"
    );
    assert_eq!(shown_path(Path::new("/home/ada"), home), "~");
    assert_eq!(shown_path(Path::new("/home/adam/x"), home), "/home/adam/x");
    assert_eq!(
        shown_path(Path::new("/nix/store/abc"), None),
        "/nix/store/abc"
    );
}

#[test]
fn a_refused_host_and_a_hint_are_said_in_the_apps_language() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);

    let why = refusal(check(&settings(), &HostList::Allow, "not a host"));
    assert!(why.contains("Hostname"), "{why}");
    let Entry::Ready { hints, .. } = check(&settings(), &HostList::Allow, "*.com") else {
        panic!("a top-level wildcard can still be added");
    };
    assert!(hints[0].text.contains("jede Website"), "{}", hints[0].text);
}
