//! The real `.ensemblr/settings.toml` files: this repository's and Ensemblr
//! 0.2's own, copied as they are.

use ensemblr_core::settings::{
    self, Infisical, RunIcon, RunScript, Scripts, edit_infisical, edit_scripts,
};

const CONCIERGE: &str = include_str!("fixtures/concierge.settings.toml");
const ENSEMBLR: &str = include_str!("fixtures/ensemblr-0.2.settings.toml");

const REAL: [(&str, &str); 2] = [("concierge", CONCIERGE), ("ensemblr-0.2", ENSEMBLR)];

/// Where Concierge's file stops being `[scripts]`: the comment above
/// `[infisical]`, which belongs to it.
const INFISICAL: &str = "# The Apple signing";

fn names(scripts: &Scripts) -> Vec<&str> {
    scripts
        .run
        .iter()
        .map(|script| script.name.as_str())
        .collect()
}

#[test]
fn a_real_file_survives_toml_edit_byte_for_byte() {
    for (name, text) in REAL {
        let document: toml_edit::DocumentMut = text.parse().unwrap();

        assert_eq!(document.to_string(), text, "{name}");
    }
}

#[test]
fn a_real_file_loads_without_a_diagnostic() {
    for (name, text) in REAL {
        assert_eq!(settings::parse(text).diagnostics, [], "{name}");
    }
}

#[test]
fn concierge_s_file_reads_as_it_says() {
    let parsed = settings::parse(CONCIERGE).settings;

    assert_eq!(
        parsed.scripts.setup.as_deref(),
        Some("nix develop -c just setup")
    );
    assert_eq!(
        names(&parsed.scripts),
        [
            "check",
            "test",
            "signoff",
            "app",
            "mac-check",
            "mac-signoff",
            "release-check",
            "release"
        ]
    );
    let check = parsed.scripts.default_script().unwrap();
    assert_eq!(check.name, "check");
    assert_eq!(check.icon, RunIcon::ShieldCheck);
    assert_eq!(
        parsed.infisical,
        Some(Infisical {
            project_id: "a79a0de4-2054-4c44-8814-742f5ae80894".to_owned(),
            environment: "dev".to_owned(),
            path: Some("/".to_owned()),
            recursive: None,
            site_url: Some("https://infisical.theswisscheese.com".to_owned()),
            project_name: Some("Apple Developer Secrets".to_owned()),
        })
    );
}

#[test]
fn ensemblr_s_file_reads_as_it_says() {
    let parsed = settings::parse(ENSEMBLR).settings;

    assert_eq!(
        parsed.scripts.setup.as_deref(),
        Some("nix develop -c bun ci")
    );
    assert_eq!(parsed.scripts.run.len(), 7);
    assert_eq!(parsed.scripts.default_script().unwrap().name, "dev");
    assert!(
        parsed
            .scripts
            .run
            .iter()
            .all(|script| script.available_in.as_deref() == Some(&["local".to_owned()][..]))
    );
    assert_eq!(parsed.infisical, None);
}

#[test]
fn writing_back_what_was_read_changes_no_byte() {
    for (name, text) in REAL {
        let parsed = settings::parse(text).settings;

        assert_eq!(
            edit_scripts(Some(text), &parsed.scripts).unwrap(),
            text,
            "{name}"
        );
        assert_eq!(
            edit_infisical(Some(text), parsed.infisical.as_ref()).unwrap(),
            text,
            "{name}"
        );
    }
}

#[test]
fn rewriting_scripts_keeps_every_byte_outside_them() {
    let before = settings::parse(CONCIERGE).settings.scripts;
    let mut run: Vec<RunScript> = before
        .run
        .iter()
        .filter(|script| script.name != "app")
        .cloned()
        .map(|script| match script.name.as_str() {
            "check" => RunScript {
                default: false,
                ..script
            },
            "test" => RunScript {
                default: true,
                icon: RunIcon::FlaskConical,
                ..script
            },
            _ => script,
        })
        .collect();
    run.push(RunScript {
        name: "bench".to_owned(),
        command: "nix develop -c just bench".to_owned(),
        icon: RunIcon::Gauge,
        default: false,
        available_in: None,
    });
    let after = Scripts {
        setup: Some("nix develop -c just setup --quick".to_owned()),
        run,
        ..before
    };

    let written = edit_scripts(Some(CONCIERGE), &after).unwrap();

    let first_scripts = CONCIERGE.find("[scripts").unwrap();
    assert_eq!(written[..first_scripts], CONCIERGE[..first_scripts]);
    let tail = CONCIERGE.find(INFISICAL).unwrap();
    assert!(written.ends_with(&CONCIERGE[tail..]), "{written}");
    assert!(
        written.starts_with("#:schema https://www.ensemblr.dev/schemas/settings.schema.json\n")
    );
    for comment in [
        "# Builds the dev shell, allows .envrc and fetches crates.",
        "# Runs `just check` on the pushed HEAD and posts it to the pull request.",
        "# Linux only: runs `just check` on the Mac over SSH (CONCIERGE_MAC_HOST).",
    ] {
        assert!(written.contains(comment), "{comment}");
    }
    assert!(
        !written.contains("# The GPUI app"),
        "the dropped script's comment went with it"
    );
    let reread = settings::parse(&written);
    assert_eq!(reread.diagnostics, []);
    assert_eq!(reread.settings.scripts, after);
    let bench = written.find("[scripts.run.bench]").unwrap();
    assert!(written.find("[scripts.run.release]").unwrap() < bench);
    assert!(bench < written.find("[infisical]").unwrap());
    assert!(written.contains(
        "[scripts.run.bench]\ncommand = \"nix develop -c just bench\"\nicon = \"gauge\"\n"
    ));
}

#[test]
fn rewriting_infisical_keeps_every_byte_before_it() {
    let mut infisical = settings::parse(CONCIERGE).settings.infisical.unwrap();
    infisical.environment = "prod".to_owned();
    infisical.recursive = Some(true);

    let written = edit_infisical(Some(CONCIERGE), Some(&infisical)).unwrap();

    let header = CONCIERGE.find("[infisical]").unwrap();
    assert_eq!(written[..header], CONCIERGE[..header]);
    assert!(written.contains("environment = \"prod\"\n"));
    assert_eq!(
        settings::parse(&written).settings.infisical,
        Some(infisical)
    );
}

#[test]
fn removing_infisical_keeps_scripts_as_they_were() {
    let written = edit_infisical(Some(CONCIERGE), None).unwrap();
    let tail = CONCIERGE.find(INFISICAL).unwrap();

    assert_eq!(
        written,
        CONCIERGE[..tail].trim_end_matches('\n').to_owned() + "\n"
    );
}
