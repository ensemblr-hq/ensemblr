//! What a Pi Task reaches, and what every other Task reaches of Pi's
//! (ADR 0089).

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::Fixture;
use crate::config::Config;
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::Places;
use crate::reach::hosts::PI_HOSTS;
use crate::reach::{Reach, Show};

const PI_FILES: [&str; 17] = [
    ".pi/agent/auth.json",
    ".pi/agent/settings.json",
    ".pi/agent/models.json",
    ".pi/agent/mcp.json",
    ".pi/agent/models-store.json",
    ".pi/agent/mcp-cache.json",
    ".pi/agent/trust.json",
    ".pi/agent/AGENTS.md",
    ".pi/agent/extensions/guard.ts",
    ".pi/agent/skills/review/SKILL.md",
    ".pi/agent/npm/node_modules/pi-x/index.js",
    ".pi/agent/sessions/--home-ada--/2026_other.jsonl",
    ".pi/agent/sessions/concierge-me/2026_me.jsonl",
    ".pi/web-search-cache/x.json",
    ".claude/settings.json",
    ".claude.json",
    "Documents/x",
];

impl Fixture {
    /// The places of a Pi Task whose session is `concierge-me` in Pi's
    /// default home.
    fn pi_places(&self) -> Places {
        Places {
            harness: Harness::Pi,
            muse_config: None,
            muse_user_data: None,
            muse_data: None,
            pi_session: Some(self.home.join(".pi/agent/sessions/concierge-me")),
            ..self.places(None, vec![self.folder.clone()])
        }
    }

    fn reach_in(level: AccessLevel, places: &Places) -> Reach {
        Reach::new(level, places, &Config::default()).unwrap()
    }
}

#[test]
fn a_pi_task_reads_pis_home_and_its_login_and_writes_only_its_session() {
    let home = Fixture::new(&PI_FILES);
    for level in [AccessLevel::Sandboxed, AccessLevel::HomeAccess] {
        let reach = Fixture::reach_in(level, &home.pi_places());
        let cases = [
            // What the next Pi loads, outside the sandbox too.
            (".pi/agent", Show::Read),
            (".pi/agent/settings.json", Show::Read),
            (".pi/agent/models.json", Show::Read),
            (".pi/agent/mcp.json", Show::Read),
            (".pi/agent/trust.json", Show::Read),
            (".pi/agent/AGENTS.md", Show::Read),
            (".pi/agent/extensions/guard.ts", Show::Read),
            (".pi/agent/skills/review/SKILL.md", Show::Read),
            (".pi/agent/npm/node_modules/pi-x/index.js", Show::Read),
            // Caches Pi rewrites.
            (".pi/agent/models-store.json", Show::Read),
            (".pi/agent/mcp-cache.json", Show::Read),
            // Its login, where a key can be a command the next Pi runs.
            (".pi/agent/auth.json", Show::Read),
            // The locks Pi takes to read its login and settings.
            (".pi/agent/auth.json.lock", Show::Write),
            (".pi/agent/settings.json.lock", Show::Write),
            // Its own session, and no other.
            (".pi/agent/sessions/concierge-me", Show::Write),
            (".pi/agent/sessions/concierge-me/2026_me.jsonl", Show::Write),
            (".pi/agent/sessions", Show::Omit),
            (
                ".pi/agent/sessions/--home-ada--/2026_other.jsonl",
                Show::Omit,
            ),
            // The rest of Pi's directory, and Claude Code's state.
            (".pi/web-search-cache/x.json", Show::Omit),
            (".claude/settings.json", Show::Omit),
            (".claude.json", Show::Omit),
        ];
        for (path, show) in cases {
            assert_eq!(home.shown(&reach, path), show, "{path} at {level}");
        }
        for path in [
            ".pi/agent/settings.json.lock",
            ".pi/agent/sessions/concierge-me",
        ] {
            assert!(!reach.editable().get(&home.home.join(path)), "{path}");
        }
    }
}

#[test]
fn a_pi_task_without_a_session_or_a_login_yet_can_make_only_pis_locks() {
    let home = Fixture::new(&[".pi/agent/settings.json"]);
    let reach = Fixture::reach_in(
        AccessLevel::Sandboxed,
        &Places {
            muse_config: None,
            muse_user_data: None,
            muse_data: None,
            pi_session: None,
            ..home.pi_places()
        },
    );

    assert_eq!(home.shown(&reach, ".pi/agent/auth.json"), Show::Read);
    assert_eq!(home.shown(&reach, ".pi/agent/auth.json.lock"), Show::Write);
    assert_eq!(home.shown(&reach, ".pi/agent/settings.json"), Show::Read);
    assert_eq!(
        home.shown(&reach, ".pi/agent/settings.json.lock"),
        Show::Write
    );
    assert_eq!(home.shown(&reach, ".pi/agent/sessions"), Show::Omit);
}

/// Checks that Pi can lock its trust store for reading without editing it.
#[test]
fn a_pi_task_can_lock_its_read_only_trust_store() {
    let home = Fixture::new(&PI_FILES);
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        let reach = Fixture::reach_in(level, &home.pi_places());
        for path in [".pi/agent", ".pi/agent/trust.json", ".pi/agent/models.json"] {
            assert_eq!(home.shown(&reach, path), Show::Read, "{path} at {level}");
            assert!(!reach.editable().get(&home.home.join(path)));
        }
        let lock = ".pi/agent/trust.json.lock";
        assert_eq!(home.shown(&reach, lock), Show::Write, "{level}");
        assert!(!reach.editable().get(&home.home.join(lock)));
    }
}

#[test]
fn a_pi_session_that_is_a_link_or_outside_pis_sessions_is_ignored() {
    let home = Fixture::new(&PI_FILES);
    let link = home.home.join(".pi/agent/sessions/concierge-link");
    symlink(home.home.join("Documents"), &link).unwrap();
    for session in [
        link,
        home.home.join("Documents"),
        home.home.join(".pi/agent/sessions"),
    ] {
        let places = Places {
            muse_config: None,
            muse_user_data: None,
            muse_data: None,
            pi_session: Some(session.clone()),
            ..home.pi_places()
        };
        let reach = Fixture::reach_in(AccessLevel::Sandboxed, &places);
        let documents = home.shown(&reach, "Documents/x");
        let others = home.shown(&reach, ".pi/agent/sessions/--home-ada--/2026_other.jsonl");
        let own = home.shown(&reach, ".pi/agent/sessions/concierge-me");

        assert_eq!(documents, Show::Omit, "{session:?}");
        assert_eq!(own, Show::Omit, "{session:?}");
        assert_eq!(others, Show::Omit, "{session:?}");
    }
}

/// Checks that Pi's lock allowance leaves a symlink target outside the sandbox.
#[test]
fn a_link_where_pis_lock_would_be_is_left_out() {
    for name in ["auth.json.lock", "trust.json.lock"] {
        let home = Fixture::new(&PI_FILES);
        symlink(
            home.home.join("Documents"),
            home.home.join(".pi/agent").join(name),
        )
        .unwrap();
        let reach = Fixture::reach_in(AccessLevel::Sandboxed, &home.pi_places());
        assert_eq!(home.shown(&reach, "Documents/x"), Show::Omit);
        assert_eq!(home.shown(&reach, "Documents"), Show::Omit);
    }
}

#[test]
fn pis_home_follows_pi_coding_agent_dir_when_it_is_a_directory_apart() {
    let home = Fixture::new(&[
        "pi-home/auth.json",
        "pi-home/settings.json",
        "pi-home/sessions/concierge-me/s.jsonl",
        ".pi/agent/auth.json",
    ]);
    let places = Places {
        pi_home: Some(home.home.join("pi-home")),
        muse_config: None,
        muse_user_data: None,
        muse_data: None,
        pi_session: Some(home.home.join("pi-home/sessions/concierge-me")),
        ..home.pi_places()
    };
    let reach = Fixture::reach_in(AccessLevel::Sandboxed, &places);

    assert_eq!(home.shown(&reach, "pi-home/auth.json"), Show::Read);
    assert_eq!(home.shown(&reach, "pi-home/settings.json"), Show::Read);
    assert_eq!(
        home.shown(&reach, "pi-home/settings.json.lock"),
        Show::Write
    );
    assert_eq!(
        home.shown(&reach, "pi-home/sessions/concierge-me/s.jsonl"),
        Show::Write
    );
    assert_eq!(home.shown(&reach, ".pi/agent/auth.json"), Show::Omit);
}

#[test]
fn a_pi_home_that_holds_the_home_directory_or_is_relative_is_ignored() {
    let home = Fixture::new(&PI_FILES);
    let parent = home.home.parent().unwrap().to_owned();
    for pi_home in [home.home.clone(), parent, PathBuf::from("pi-home")] {
        let places = Places {
            pi_home: Some(pi_home.clone()),
            ..home.pi_places()
        };
        let reach = Fixture::reach_in(AccessLevel::Sandboxed, &places);

        assert_eq!(
            home.shown(&reach, ".pi/agent/settings.json"),
            Show::Read,
            "{pi_home:?}"
        );
        for path in ["Documents/x", ".claude.json"] {
            assert_eq!(home.shown(&reach, path), Show::Omit, "{path} {pi_home:?}");
        }
    }
}

#[test]
fn no_other_task_reaches_pis_home_wherever_it_is() {
    let home = Fixture::new(&[PI_FILES.as_slice(), &["pi-home/auth.json"]].concat());
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Muse] {
        for pi_home in [None, Some(home.home.join("pi-home"))] {
            for level in [
                AccessLevel::Sandboxed,
                AccessLevel::FolderAccess,
                AccessLevel::HomeAccess,
            ] {
                let places = Places {
                    harness,
                    pi_home: pi_home.clone(),
                    ..home.pi_places()
                };
                let reach = Fixture::reach_in(level, &places);
                for path in [
                    ".pi",
                    ".pi/agent/auth.json",
                    ".pi/agent/settings.json",
                    ".pi/agent/sessions/concierge-me",
                    "pi-home/auth.json",
                ] {
                    let shown = home.shown(&reach, path);
                    if path.starts_with("pi-home") && pi_home.is_none() {
                        // Not Pi's home then, so only the level decides it.
                        continue;
                    }
                    assert_eq!(shown, Show::Omit, "{path} at {level} on {harness}");
                }
            }
        }
    }
}

#[test]
fn a_pi_task_reads_concierges_extension_in_the_private_directory_and_never_writes_it() {
    let home = Fixture::new(&["data/pi/concierge.ts", "data/secret", ".pi/agent/auth.json"]);
    let pi = Places {
        pi_extension: Some(home.home.join("data/pi/concierge.ts")),
        private: vec![home.home.join("data")],
        ..home.pi_places()
    };
    let reach = Fixture::reach_in(AccessLevel::Sandboxed, &pi);

    assert_eq!(home.shown(&reach, "data/pi/concierge.ts"), Show::Read);
    assert!(
        !reach
            .editable()
            .get(&home.home.join("data/pi/concierge.ts"))
    );
    assert_eq!(home.shown(&reach, "data/secret"), Show::Omit);
    assert_eq!(home.shown(&reach, "data/pi"), Show::Omit);

    let claude = Places {
        harness: Harness::ClaudeCode,
        ..pi
    };
    let reach = Fixture::reach_in(AccessLevel::Sandboxed, &claude);
    assert_eq!(home.shown(&reach, "data/pi/concierge.ts"), Show::Omit);
}

#[test]
fn a_pi_task_reaches_its_providers_hosts_in_place_of_anthropics() {
    let home = Fixture::new(&[]);
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        let pi = Fixture::reach_in(level, &home.pi_places());
        for host in [
            "api.mistral.ai",
            "generativelanguage.googleapis.com",
            "openrouter.ai",
            "chatgpt.com",
            "auth.openai.com",
            "api.groq.com",
        ] {
            assert!(pi.network().allows(host), "{host} at {level}");
        }
        for host in [
            "api.anthropic.com",
            "claude.ai",
            "bedrock-runtime.us-east-1.amazonaws.com",
            "us-central1-aiplatform.googleapis.com",
            "api.cloudflare.com",
            "evil.mistral.ai",
            "example.com",
        ] {
            assert!(!pi.network().allows(host), "{host} at {level}");
        }
    }
    let folder = Fixture::reach_in(AccessLevel::FolderAccess, &home.pi_places());
    assert!(folder.network().allows("github.com"));
    let open = Fixture::reach_in(AccessLevel::HomeAccess, &home.pi_places());
    assert_eq!(open.network(), &NetworkPolicy::Open);
}

#[test]
fn pis_hosts_are_exact_hosts_and_none_of_anthropics() {
    for host in PI_HOSTS {
        assert!(!host.contains('*'), "{host}");
        assert!(host.parse::<HostPattern>().is_ok(), "{host}");
        assert!(
            !host.contains("anthropic") && !host.contains("claude"),
            "{host}"
        );
    }
}

#[test]
fn a_pi_task_cannot_gain_project_configuration_either() {
    let home = Fixture::new(&[
        "project/.pi/settings.json",
        "folder/.pi/extensions/x.ts",
        "scratch/.pi/settings.json",
    ]);
    let pi = Fixture::reach_in(AccessLevel::FolderAccess, &home.pi_places());

    assert!(pi.protected().contains(&home.project.join(".pi")));
    assert!(pi.protected().contains(&home.folder.join(".pi")));
    assert!(pi.protected().contains(&home.home.join("scratch/.pi")));

    // A Claude Code Task can't plant what a later Pi Task loads either.
    let claude = home.reach(AccessLevel::FolderAccess, None);
    assert!(claude.protected().contains(&home.project.join(".pi")));
    assert!(claude.protected().contains(&home.folder.join(".pi")));
    assert!(claude.protected().contains(&home.home.join("scratch/.pi")));
}

/// Existing locks are omitted on Linux and writable by name on Seatbelt.
#[test]
fn existing_pi_locks_follow_the_platform_lock_policy() {
    let home = Fixture::new(&PI_FILES);
    for name in ["auth.json.lock", "settings.json.lock", "trust.json.lock"] {
        std::fs::create_dir(home.home.join(".pi/agent").join(name)).unwrap();
    }
    let reach = Fixture::reach_in(AccessLevel::Sandboxed, &home.pi_places());
    for name in ["auth.json.lock", "settings.json.lock", "trust.json.lock"] {
        assert_eq!(
            home.shown(&reach, &format!(".pi/agent/{name}")),
            if cfg!(target_os = "linux") {
                Show::Omit
            } else {
                Show::Write
            }
        );
    }
    assert_eq!(home.shown(&reach, ".pi/agent/trust.json"), Show::Read);
}
