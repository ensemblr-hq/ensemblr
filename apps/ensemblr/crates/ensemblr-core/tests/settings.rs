//! `.ensemblr/settings.toml` files with problems, and what the writers do
//! with files the real fixtures don't cover.

use ensemblr_core::automation::AutomationName;
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::settings::{
    self, EditRefused, Infisical, RunIcon, RunMode, RunScript, SCHEMA_LINE, Scripts,
    edit_infisical, edit_scripts,
};
use ensemblr_core::{Diagnostic, DiagnosticCode, Severity, ValueKind};

/// Each diagnostic as `(path, code)`.
fn found(text: &str) -> Vec<(String, DiagnosticCode)> {
    settings::parse(text)
        .diagnostics
        .into_iter()
        .map(|diagnostic| (diagnostic.path, diagnostic.code))
        .collect()
}

fn at(path: &str, code: DiagnosticCode) -> (String, DiagnosticCode) {
    (path.to_owned(), code)
}

fn wrong(path: &str, expected: ValueKind) -> (String, DiagnosticCode) {
    at(path, DiagnosticCode::WrongType { expected })
}

fn script(name: &str, command: &str) -> RunScript {
    RunScript {
        name: name.to_owned(),
        command: command.to_owned(),
        icon: RunIcon::Play,
        default: false,
        available_in: None,
    }
}

#[test]
fn an_unknown_key_is_diagnosed_where_the_schema_closes_the_block() {
    let text = r#"
colour = "blue"
spotlight_testing = { anything = 1 }

[git]
branch_prefx = "x/"

[infisical]
project_id = "p"
environment = "dev"
team = "kept"

[linear]
team = ["THE"]

[prompts]
reviews = "x"

[scripts]
build = "x"

[scripts.run.dev]
command = "bun dev"
colour = "red"
"#;

    assert_eq!(
        found(text),
        [
            at("$.colour", DiagnosticCode::UnknownKey),
            at("$.git.branch_prefx", DiagnosticCode::UnknownKey),
            at("$.linear.team", DiagnosticCode::UnknownKey),
            at("$.prompts.reviews", DiagnosticCode::UnknownKey),
            at("$.scripts.build", DiagnosticCode::UnknownKey),
            at("$.scripts.run.dev.colour", DiagnosticCode::UnknownKey),
        ]
    );
}

#[test]
fn a_bad_value_skips_its_key_only() {
    let text = r#"
file_include_globs = [".env", 1]
claude_executable_path = false

[environment_variables]
NODE_ENV = "test"
"not a name" = "x"
PORT = 3000

[git]
branch_prefix = 3
branch_from = "develop"

[scripts]
run_mode = "non-concurrent"
auto_run_after_setup = "yes"

[scripts.run.dev]
command = "bun dev"
icon = "rocket-ship"
default = "yes"
available_in = "local"
"#;

    let parsed = settings::parse(text);

    assert_eq!(
        found(text),
        [
            wrong("$.file_include_globs[1]", ValueKind::String),
            wrong("$.claude_executable_path", ValueKind::String),
            at(
                "$.environment_variables[\"not a name\"]",
                DiagnosticCode::InvalidValue
            ),
            wrong("$.environment_variables.PORT", ValueKind::String),
            wrong("$.git.branch_prefix", ValueKind::String),
            at("$.scripts.run_mode", DiagnosticCode::InvalidValue),
            wrong("$.scripts.auto_run_after_setup", ValueKind::Boolean),
            at("$.scripts.run.dev.icon", DiagnosticCode::InvalidValue),
            wrong("$.scripts.run.dev.default", ValueKind::Boolean),
            wrong("$.scripts.run.dev.available_in", ValueKind::Array),
        ]
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity == Severity::Warning)
    );
    let settings = parsed.settings;
    assert_eq!(settings.file_include_globs, None);
    assert_eq!(
        settings.environment_variables,
        Some([("NODE_ENV".to_owned(), "test".to_owned())].into())
    );
    assert_eq!(settings.git.branch_prefix, None);
    assert_eq!(settings.git.branch_from.as_deref(), Some("develop"));
    assert_eq!(settings.scripts.run_mode, None);
    assert_eq!(settings.scripts.run, [script("dev", "bun dev")]);
}

#[test]
fn a_block_of_the_wrong_type_is_skipped() {
    assert_eq!(
        found("git = \"main\"\nscripts = 1\n"),
        [
            wrong("$.git", ValueKind::Table),
            wrong("$.scripts", ValueKind::Table)
        ]
    );
}

#[test]
fn a_file_without_scripts_has_none() {
    let parsed = settings::parse("[git]\nbranch_from = \"develop\"\n");

    assert_eq!(parsed.diagnostics, []);
    assert_eq!(parsed.settings.scripts, Scripts::default());
    assert_eq!(parsed.settings.scripts.default_script(), None);
}

#[test]
fn the_legacy_run_string_is_one_default_script_named_run() {
    let parsed = settings::parse("[scripts]\nrun = \"bun run dev\"\n");

    assert_eq!(parsed.diagnostics, []);
    assert_eq!(
        parsed.settings.scripts.run,
        [RunScript {
            default: true,
            ..script("run", "bun run dev")
        }]
    );
}

#[test]
fn a_second_default_is_refused_and_the_first_one_stays() {
    let text = "[scripts.run.a]\ncommand = \"a\"\ndefault = true\n\n[scripts.run.b]\ncommand = \"b\"\ndefault = true\n";
    let parsed = settings::parse(text);

    assert_eq!(
        found(text),
        [at("$.scripts.run.b.default", DiagnosticCode::SecondDefault)]
    );
    assert_eq!(
        parsed.settings.scripts.run,
        [
            RunScript {
                default: true,
                ..script("a", "a")
            },
            script("b", "b"),
        ]
    );
}

#[test]
fn without_a_default_the_first_script_is_it() {
    let parsed =
        settings::parse("[scripts.run.a]\ncommand = \"a\"\n\n[scripts.run.b]\ncommand = \"b\"\n");

    assert_eq!(parsed.settings.scripts.default_script().unwrap().name, "a");
}

#[test]
fn a_script_without_a_command_is_dropped() {
    let text = r#"
[scripts.run.missing]
icon = "play"

[scripts.run.empty]
command = ""

[scripts.run.number]
command = 1

[scripts.run.kept]
command = "bun dev"
"#;

    assert_eq!(
        found(text),
        [
            at(
                "$.scripts.run.missing",
                DiagnosticCode::RunScriptWithoutCommand
            ),
            at(
                "$.scripts.run.empty",
                DiagnosticCode::RunScriptWithoutCommand
            ),
            wrong("$.scripts.run.number.command", ValueKind::String),
        ]
    );
    assert_eq!(
        settings::parse(text).settings.scripts.run,
        [script("kept", "bun dev")]
    );
}

#[test]
fn aliases_resolve_without_a_word() {
    let text = r#"
open_code_executable_path = "/bin/opencode"

[git]
branchPrefix = "feat/"

[prompts]
review = "Check the migrations."
createPr = "Add a test plan."
fixCheckErrors = "Fix them."
resolveConflicts = "Keep ours."
branch_naming = "Short names."
"#;
    let parsed = settings::parse(text);
    let prompts = parsed.settings.prompts;

    assert_eq!(parsed.diagnostics, []);
    assert_eq!(parsed.settings.git.branch_prefix.as_deref(), Some("feat/"));
    assert_eq!(
        prompts.code_review.as_deref(),
        Some("Check the migrations.")
    );
    assert_eq!(prompts.create_pr.as_deref(), Some("Add a test plan."));
    assert_eq!(prompts.fix_errors.as_deref(), Some("Fix them."));
    assert_eq!(prompts.resolve_conflicts.as_deref(), Some("Keep ours."));
    assert_eq!(prompts.branch_rename.as_deref(), Some("Short names."));
}

#[test]
fn infisical_without_a_required_key_is_ignored_with_an_error() {
    let parsed = settings::parse("[infisical]\nproject_id = \"p\"\npath = \"/app\"\n");

    assert_eq!(parsed.settings.infisical, None);
    assert_eq!(
        parsed.diagnostics,
        [Diagnostic {
            severity: Severity::Error,
            path: "$.infisical".to_owned(),
            code: DiagnosticCode::MissingRequired {
                key: "environment".to_owned()
            },
        }]
    );
}

#[test]
fn an_empty_required_key_ignores_infisical_too() {
    let parsed = settings::parse("[infisical]\nproject_id = \"\"\nenvironment = \"dev\"\n");

    assert_eq!(parsed.settings.infisical, None);
    assert_eq!(
        found("[infisical]\nproject_id = \"\"\nenvironment = \"dev\"\n"),
        [at("$.infisical.project_id", DiagnosticCode::EmptyValue)]
    );
    assert_eq!(parsed.diagnostics[0].severity, Severity::Error);
}

#[test]
fn a_file_that_doesnt_parse_gives_defaults_and_one_error() {
    let parsed = settings::parse("[scripts]\nsetup = \n");

    assert_eq!(parsed.settings, settings::RepoSettings::default());
    assert_eq!(parsed.diagnostics.len(), 1);
    let diagnostic = &parsed.diagnostics[0];
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_eq!(diagnostic.path, "$");
    assert!(
        matches!(diagnostic.code, DiagnosticCode::Unparseable { line: 2, .. }),
        "{diagnostic:?}"
    );
}

#[test]
fn the_writers_refuse_a_file_that_doesnt_parse() {
    let broken = "[scripts]\nsetup = \n";

    assert!(matches!(
        edit_scripts(Some(broken), &Scripts::default()),
        Err(EditRefused::Unparseable { line: 2, .. })
    ));
    assert!(matches!(
        edit_infisical(Some(broken), None),
        Err(EditRefused::Unparseable { line: 2, .. })
    ));
}

#[test]
fn a_new_file_starts_with_the_schema_line_and_only_non_defaults() {
    let scripts = Scripts {
        setup: Some("bun ci".to_owned()),
        run: vec![
            RunScript {
                default: true,
                ..script("dev", "bun dev")
            },
            RunScript {
                icon: RunIcon::TestTube,
                available_in: Some(vec!["local".to_owned()]),
                ..script("test", "bun test")
            },
        ],
        run_mode: Some(RunMode::Nonconcurrent),
        ..Scripts::default()
    };

    let written = edit_scripts(None, &scripts).unwrap();

    assert_eq!(
        written,
        format!(
            "{SCHEMA_LINE}\n\n[scripts]\nsetup = \"bun ci\"\nrun_mode = \"nonconcurrent\"\n\n\
             [scripts.run.dev]\ncommand = \"bun dev\"\ndefault = true\n\n\
             [scripts.run.test]\ncommand = \"bun test\"\nicon = \"test-tube\"\navailable_in = [\"local\"]\n"
        )
    );
    assert_eq!(settings::parse(&written).settings.scripts, scripts);
}

#[test]
fn a_cleared_setup_command_removes_its_key() {
    let written = edit_scripts(
        Some("[scripts]\n# Installs.\nsetup = \"bun ci\"\narchive = \"x\"\n"),
        &Scripts {
            setup: None,
            archive: Some("x".to_owned()),
            ..Scripts::default()
        },
    )
    .unwrap();

    assert_eq!(written, "[scripts]\narchive = \"x\"\n");
}

#[test]
fn a_changed_value_keeps_its_comment() {
    let written = edit_scripts(
        Some("[scripts]\n# Installs.\nsetup = \"bun ci\" # fast\n"),
        &Scripts {
            setup: Some("bun install".to_owned()),
            ..Scripts::default()
        },
    )
    .unwrap();

    assert_eq!(
        written,
        "[scripts]\n# Installs.\nsetup = \"bun install\" # fast\n"
    );
}

#[test]
fn the_legacy_string_stays_a_string_while_it_can() {
    let legacy = "[scripts]\nrun = \"bun dev\"\n";
    let changed = Scripts {
        run: vec![RunScript {
            default: true,
            ..script("run", "bun run dev")
        }],
        ..Scripts::default()
    };
    let two = Scripts {
        run: vec![script("dev", "bun dev"), script("test", "bun test")],
        ..Scripts::default()
    };

    assert_eq!(
        edit_scripts(Some(legacy), &changed).unwrap(),
        "[scripts]\nrun = \"bun run dev\"\n"
    );
    let upgraded = edit_scripts(Some(legacy), &two).unwrap();
    assert_eq!(settings::parse(&upgraded).settings.scripts, two);
    assert!(!upgraded.contains("run = "), "{upgraded}");
}

#[test]
fn scripts_written_into_a_file_without_them_go_before_what_follows_scripts() {
    let original =
        "[scripts]\nsetup = \"x\"\n\n[infisical]\nproject_id = \"p\"\nenvironment = \"dev\"\n";
    let scripts = Scripts {
        setup: Some("x".to_owned()),
        run: vec![script("dev", "bun dev")],
        ..Scripts::default()
    };

    assert_eq!(
        edit_scripts(Some(original), &scripts).unwrap(),
        "[scripts]\nsetup = \"x\"\n\n[scripts.run.dev]\ncommand = \"bun dev\"\n\n[infisical]\nproject_id = \"p\"\nenvironment = \"dev\"\n"
    );
}

#[test]
fn a_new_scripts_block_goes_at_the_end() {
    let original = "file_include_globs = []\n\n[git]\nbranch_from = \"develop\"\n";
    let scripts = Scripts {
        setup: Some("x".to_owned()),
        ..Scripts::default()
    };

    assert_eq!(
        edit_scripts(Some(original), &scripts).unwrap(),
        format!("{original}\n[scripts]\nsetup = \"x\"\n")
    );
    assert_eq!(
        edit_scripts(Some(original), &Scripts::default()).unwrap(),
        original
    );
}

#[test]
fn infisical_keeps_the_keys_it_doesnt_model() {
    let original = "[infisical]\nproject_id = \"p\"\nenvironment = \"dev\"\nteam = \"kept\"\n";
    let infisical = Infisical {
        project_id: "q".to_owned(),
        environment: "dev".to_owned(),
        path: None,
        recursive: None,
        site_url: None,
        project_name: Some("Secrets".to_owned()),
    };

    assert_eq!(
        edit_infisical(Some(original), Some(&infisical)).unwrap(),
        "[infisical]\nproject_id = \"q\"\nenvironment = \"dev\"\nteam = \"kept\"\nproject_name = \"Secrets\"\n"
    );
    assert_eq!(
        edit_infisical(None, Some(&infisical)).unwrap(),
        format!(
            "{SCHEMA_LINE}\n\n[infisical]\nproject_id = \"q\"\nenvironment = \"dev\"\nproject_name = \"Secrets\"\n"
        )
    );
}

#[test]
fn a_blank_committed_setup_survives_an_unrelated_save() {
    let original = "[scripts]\nsetup = \"\"\n\n[scripts.run.dev]\ncommand = \"bun dev\"\n";
    let mut scripts = settings::parse(original).settings.scripts;
    assert_eq!(scripts.setup.as_deref(), Some(""));
    scripts.run[0].icon = RunIcon::Activity;

    let written = edit_scripts(Some(original), &scripts).unwrap();

    assert!(written.contains("setup = \"\""), "{written}");
    assert!(written.contains("icon = \"activity\""), "{written}");
}

const WITH_UNMODELLED_RUN: &str = "[scripts]\nsetup = \"a\"\n\n[scripts.run.dev]\ncommand = \"bun dev\"\n\n[scripts.run.preview]\nx_team_note = \"keep\"\n";
const PREVIEW: &str = "[scripts.run.preview]\nx_team_note = \"keep\"\n";

#[test]
fn a_run_table_the_reader_could_not_model_survives_an_unrelated_save() {
    let mut scripts = settings::parse(WITH_UNMODELLED_RUN).settings.scripts;
    assert_eq!(scripts.run.len(), 1);
    scripts.setup = Some("b".to_owned());

    let written = edit_scripts(Some(WITH_UNMODELLED_RUN), &scripts).unwrap();

    assert!(written.contains(PREVIEW), "{written}");
    assert!(written.contains("setup = \"b\""), "{written}");
}

#[test]
fn emptying_the_run_list_keeps_a_run_table_the_reader_could_not_model() {
    let mut scripts = settings::parse(WITH_UNMODELLED_RUN).settings.scripts;
    scripts.run.clear();

    let written = edit_scripts(Some(WITH_UNMODELLED_RUN), &scripts).unwrap();

    assert!(!written.contains("scripts.run.dev"), "{written}");
    assert!(written.contains(PREVIEW), "{written}");
}

const FACTORY: &str = "[automations.factory-dispatch]\nevery = \"15m\"\ncommand = \"node .ensemblr-factory/engine/cli.mjs dispatch --json\"\ntimeout = \"10m\"\n";

/// The automation `text` declares under `name`, if it survives.
fn automation(text: &str, name: &str) -> Option<Automation> {
    let name = AutomationName::new(name).ok()?;
    settings::parse(text).settings.automations.remove(&name)
}

#[test]
fn an_automation_block_is_read_whole() {
    let parsed = settings::parse(FACTORY);

    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let read = automation(FACTORY, "factory-dispatch").unwrap();
    assert_eq!(read.every, Span::parse("15m").unwrap());
    assert_eq!(
        read.action,
        Action::Command {
            command: "node .ensemblr-factory/engine/cli.mjs dispatch --json".to_owned(),
            timeout: Span::DEFAULT_TIMEOUT,
        }
    );
}

#[test]
fn both_blocks_of_a_file_are_read() {
    let text = "[automations.zeta]\nevery = \"1h\"\ncommand = \"z\"\n\n[automations.alpha]\nevery = \"2m\"\ncommand = \"a\"\n";
    let mut names: Vec<String> = settings::parse(text)
        .settings
        .automations
        .keys()
        .map(ToString::to_string)
        .collect();
    names.sort();

    assert_eq!(names, ["alpha", "zeta"]);
}

#[test]
fn an_every_under_a_minute_or_in_a_bad_unit_drops_the_block() {
    for every in ["59s", "5d", "0m", "-5m", "5", "1.5h", " 5m", ""] {
        let text = format!("[automations.a]\nevery = \"{every}\"\ncommand = \"x\"\n");

        assert_eq!(
            found(&text),
            [at("$.automations.a.every", DiagnosticCode::InvalidValue)],
            "{every:?}"
        );
        assert!(automation(&text, "a").is_none(), "{every:?}");
    }
}

#[test]
fn an_every_that_is_not_a_string_drops_the_block() {
    let text = "[automations.a]\nevery = 15\ncommand = \"x\"\n";

    assert_eq!(
        found(text),
        [wrong("$.automations.a.every", ValueKind::String)]
    );
    assert!(automation(text, "a").is_none());
}

#[test]
fn a_missing_every_or_command_is_an_error_and_drops_the_block() {
    let no_command = "[automations.a]\nevery = \"5m\"\n";
    let no_every = "[automations.a]\ncommand = \"x\"\n";

    assert_eq!(
        found(no_command),
        [at(
            "$.automations.a",
            DiagnosticCode::MissingRequired {
                key: "command".to_owned()
            }
        )]
    );
    assert_eq!(
        found(no_every),
        [at(
            "$.automations.a",
            DiagnosticCode::MissingRequired {
                key: "every".to_owned()
            }
        )]
    );
    let parsed = settings::parse(no_every);
    assert_eq!(parsed.diagnostics[0].severity, Severity::Error);
    assert!(parsed.settings.automations.is_empty());
    assert!(automation(no_command, "a").is_none());
}

#[test]
fn an_empty_or_blank_command_is_an_error_and_drops_the_block() {
    for command in ["", "  \\t"] {
        let text = format!("[automations.a]\nevery = \"5m\"\ncommand = \"{command}\"\n");
        let parsed = settings::parse(&text);

        assert_eq!(
            found(&text),
            [at("$.automations.a.command", DiagnosticCode::EmptyValue)],
            "{command:?}"
        );
        assert_eq!(parsed.diagnostics[0].severity, Severity::Error);
        assert!(parsed.settings.automations.is_empty());
    }
}

#[test]
fn a_bad_name_drops_the_block_with_a_warning() {
    let text = "[automations.\"has space\"]\nevery = \"5m\"\ncommand = \"x\"\n";
    let parsed = settings::parse(text);

    assert_eq!(
        found(text),
        [at(
            r#"$.automations["has space"]"#,
            DiagnosticCode::InvalidValue
        )]
    );
    assert_eq!(parsed.diagnostics[0].severity, Severity::Warning);
    assert!(parsed.settings.automations.is_empty());
}

#[test]
fn a_bad_timeout_falls_back_and_the_block_stays() {
    let text = "[automations.a]\nevery = \"5m\"\ncommand = \"x\"\ntimeout = \"soon\"\n";
    let parsed = settings::parse(text);

    assert_eq!(
        found(text),
        [at("$.automations.a.timeout", DiagnosticCode::InvalidValue)]
    );
    assert_eq!(parsed.diagnostics[0].severity, Severity::Warning);
    assert!(matches!(
        automation(text, "a").unwrap().action,
        Action::Command { timeout, .. } if timeout == Span::DEFAULT_TIMEOUT
    ));
}

#[test]
fn an_unknown_key_in_an_automation_is_diagnosed_and_the_block_stays() {
    let text = "[automations.a]\nevery = \"5m\"\ncommand = \"x\"\nretries = 3\n";

    assert_eq!(
        found(text),
        [at("$.automations.a.retries", DiagnosticCode::UnknownKey)]
    );
    assert!(automation(text, "a").is_some());
}

/// A pickup block `a` of `every`, then `rest`.
fn pickup_block(rest: &str) -> String {
    format!("[automations.a]\nevery = \"5m\"\n{rest}")
}

/// What [`found`] holds for the block `a` when it lacks `key`.
fn missing(key: &str) -> (String, DiagnosticCode) {
    at(
        "$.automations.a",
        DiagnosticCode::MissingRequired {
            key: key.to_owned(),
        },
    )
}

#[test]
fn a_pickup_block_is_read_with_its_marker_prompt_and_limit() {
    let text = pickup_block("issues = \" Ready for agent \"\nprompt = \"/maintain\\n\"\n");

    assert_eq!(found(&text), []);
    assert_eq!(
        automation(&text, "a").unwrap().action,
        Action::Pickup {
            issues: "Ready for agent".to_owned(),
            prompt: "/maintain".to_owned(),
            max_active: PickupLimit::DEFAULT,
        }
    );
}

#[test]
fn a_pickup_limit_is_from_one_to_ten_or_the_block_is_dropped() {
    let block = |max: &str| {
        pickup_block(&format!(
            "issues = \"r\"\nprompt = \"p\"\nmax_active = {max}\n"
        ))
    };
    for limit in [1, 10] {
        let text = block(&limit.to_string());
        assert!(matches!(
            automation(&text, "a").unwrap().action,
            Action::Pickup { max_active, .. } if max_active.get() == limit
        ));
    }
    for limit in ["0", "11", "-1", "300"] {
        let text = block(limit);
        assert_eq!(
            found(&text),
            [at(
                "$.automations.a.max_active",
                DiagnosticCode::OutOfRange {
                    min: 1.into(),
                    max: 10.into()
                }
            )],
            "{limit}"
        );
        assert!(automation(&text, "a").is_none(), "{limit}");
    }
    let text = block("\"2\"");
    assert_eq!(
        found(&text),
        [wrong("$.automations.a.max_active", ValueKind::Number)]
    );
    assert!(automation(&text, "a").is_none());
}

#[test]
fn a_block_of_both_kinds_is_an_error_and_is_dropped() {
    for rest in [
        "command = \"x\"\nissues = \"r\"\nprompt = \"p\"\n",
        "command = \"x\"\nmax_active = 2\n",
        "issues = \"r\"\nprompt = \"p\"\ntimeout = \"5m\"\n",
    ] {
        let text = pickup_block(rest);
        assert_eq!(
            found(&text),
            [at("$.automations.a", DiagnosticCode::InvalidValue)],
            "{rest}"
        );
        assert!(automation(&text, "a").is_none(), "{rest}");
    }
}

#[test]
fn a_pickup_needs_both_its_marker_and_its_prompt_and_neither_blank() {
    for (rest, expected) in [
        ("issues = \"r\"\n", missing("prompt")),
        ("prompt = \"p\"\n", missing("issues")),
        ("max_active = 2\n", missing("command")),
        (
            "issues = \"  \"\nprompt = \"p\"\n",
            at("$.automations.a.issues", DiagnosticCode::EmptyValue),
        ),
        (
            "issues = \"r\"\nprompt = \"\"\n",
            at("$.automations.a.prompt", DiagnosticCode::EmptyValue),
        ),
    ] {
        let text = pickup_block(rest);
        assert_eq!(found(&text), [expected], "{rest}");
        assert!(automation(&text, "a").is_none(), "{rest}");
    }
}

#[test]
fn linear_teams_and_projects_are_read_side_by_side() {
    let parsed = settings::parse("[linear]\nteams = [\"WEB\"]\nprojects = [\"Site\"]\n");

    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.settings.linear_teams, Some(vec!["WEB".to_owned()]));
    assert_eq!(
        parsed.settings.linear_projects,
        Some(vec!["Site".to_owned()])
    );
}

#[test]
fn the_writers_keep_an_automations_block_byte_for_byte() {
    let original = format!("{FACTORY}\n[scripts]\nsetup = \"x\"\n");
    let scripts = Scripts {
        setup: Some("y".to_owned()),
        ..Scripts::default()
    };

    let written = edit_scripts(Some(&original), &scripts).unwrap();
    assert!(written.starts_with(FACTORY), "{written}");
    assert!(written.contains("setup = \"y\""), "{written}");

    let infisical = Infisical {
        project_id: "p".to_owned(),
        environment: "dev".to_owned(),
        path: None,
        recursive: None,
        site_url: None,
        project_name: None,
    };
    let written = edit_infisical(Some(FACTORY), Some(&infisical)).unwrap();
    assert!(written.starts_with(FACTORY), "{written}");
}
