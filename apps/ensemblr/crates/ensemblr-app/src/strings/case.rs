//! Ensemblr's casing, held by tests. Menus and commands use Title Case,
//! the macOS menu bar's: Apple's rule capitalises every word but articles,
//! coordinating conjunctions and prepositions of four letters or fewer,
//! which may rise in a phrasal verb such as Sign In; so the command names,
//! the menu bar and the context menus read alike. Every other label,
//! button, heading and the choices of a picker are sentence case. And in
//! every string, a product term keeps the glossary's capitals: Workspace,
//! Project, Board, Session.

use std::path::{Path, PathBuf};

/// Words that stay lower case inside a Title Case label.
const MINOR: [&str; 16] = [
    "a", "an", "the", "and", "but", "or", "nor", "for", "to", "of", "in", "on", "at", "by", "from",
    "with",
];

/// The words of `label` that break Title Case.
fn breaks(label: &str) -> Vec<String> {
    label
        .split_whitespace()
        .enumerate()
        .filter(|(at, word)| {
            let word = word.trim_matches(|ch: char| !ch.is_alphanumeric());
            // A file's name keeps its own case.
            if word.contains('.') {
                return false;
            }
            let first = word.chars().next();
            let lower = first.is_some_and(char::is_lowercase);
            let minor = *at > 0 && MINOR.contains(&word.to_lowercase().as_str());
            // A short word may rise in a phrasal verb ("Sign In"); any other
            // word in lower case is sentence case.
            lower && !minor
        })
        .map(|(_, word)| word.to_owned())
        .collect()
}

/// A label of either kind of word, as text.
fn text(label: impl Into<String>) -> String {
    label.into()
}

/// Every label a popup menu shows that comes from Ensemblr's own words:
/// the command table's, then the menu-only constants. A user's names
/// (Projects, scripts, branches, models) keep their own case and aren't
/// here.
fn menu_labels() -> Vec<String> {
    use super::create_from as project_menu;
    use super::integrations::trackers;
    use super::review::surface;
    use crate::model::trackers::Sort;
    let commands = crate::command::all().map(|command| text(super::commands::label(command.id)));
    let workspace = crate::command::all()
        .filter_map(|command| super::commands::in_workspace_submenu(command.id))
        .map(text);
    commands
        .chain(workspace)
        .chain([
            text(project_menu::NEW_WORKSPACE),
            text(project_menu::CREATE_FROM),
            text(project_menu::WORKSPACE_ARCHIVE),
            text(project_menu::REPOSITORY_SETTINGS),
            text(project_menu::DELETE_REPOSITORY),
            text(super::chat::timeline::BRANCH),
            text(super::chat::timeline::COPY),
            text(super::chat::timeline::SELECT_ALL),
            text(super::chat::file_menu::OPEN_IN_TAB),
            text(super::chat::file_menu::OPEN_DIFF_IN_TAB),
            text(super::chat::file_menu::OPEN_IN_IMAGE_VIEWER),
            text(super::chat::file_menu::SHOW_IN_FOLDER),
            text(super::chat::tabs::RENAME),
            text(super::settings::INTEGRATIONS_MENU),
            text(super::child_worktrees::ROW_MERGE),
            text(super::child_worktrees::ROW_DISCARD),
            text(super::child_worktrees::ROW_TERMINAL),
            text(super::child_worktrees::ROW_REVEAL),
            text(super::agent::files::RESTORE_ITEM),
            text(super::pickup::REMOVE),
            text(super::pickup::KEEP),
            text(super::automations_page::ADD_PICKUP),
            text(super::automations_page::ADD_COMMAND),
            text(super::automations_page::ADD_FACTORY),
            text(super::automations_page::CHANGE_DEFAULT),
            text(super::automations_page::RUNS),
            text(super::agent::modes::SAME_MODEL),
            text(super::open_in::COPY_PATH),
            text(super::open_in::REFRESH),
            text(super::commands::pin(true)),
            text(super::commands::pin(false)),
            text(super::commands::STATUS_SUBMENU),
            text(super::commands::COPY_SUBMENU),
            text(super::commands::REPOSITORY_SUBMENU),
            text(super::commands::UNDO),
            text(super::commands::REDO),
            text(super::commands::CUT),
            text(super::commands::COPY),
            text(super::commands::PASTE),
            text(super::commands::SELECT_ALL),
            text(super::sidebar::OPEN_PROJECT_ITEM),
            text(super::sidebar::OPEN_HOSTED_PROJECT),
            text(super::sidebar::QUICK_START),
            text(super::terminals::CONFIGURE),
            text(super::review::MARK_NOT_VIEWED),
            text(surface::REOPEN),
            text(surface::COMMENT_HERE),
            text(surface::COPY_LINE),
            text(surface::COPY_HUNK),
            text(trackers::OPEN_IN_LINEAR),
            text(trackers::open_in_forge(
                ensemblr_core::integrations::IssueSource::Github,
            )),
            text(trackers::open_in_forge(
                ensemblr_core::integrations::IssueSource::Gitlab,
            )),
            text(trackers::CREATE_WORKSPACE),
            text(trackers::DISMISS),
            text(trackers::ANYONE),
            text(trackers::ME),
            text(trackers::UNASSIGNED),
            text(trackers::sort(Sort::Priority)),
            text(super::review::MENU_PULL_REQUEST),
            text(super::review::KEEP_OPEN),
            text(super::review::checks::short_update_pr(None)),
            text(super::review::checks::menu_row(
                crate::model::review::checks::Extra::Run(
                    crate::command::review::ReviewCommand::CreateDraftPr,
                ),
                None,
            )),
            text(super::review::checks::menu_row(
                crate::model::review::checks::Extra::Run(
                    crate::command::review::ReviewCommand::CreateDraftPr,
                ),
                Some(ensemblr_core::forge::Forge::Gitlab),
            )),
            // An Environment's ⋯ menu in Settings.
            text(super::environments::SHOW_LOG),
            text(super::environments::HIDE_LOG),
            text(super::environments::EDIT),
            text(super::environments::REMOVE),
            // An app's submenu under Open in…, built per target.
            text("Open In"),
        ])
        .collect()
}

#[test]
fn every_command_and_menu_item_is_title_case() {
    // A file's name keeps its own case: `config.json`.
    let named = |label: &str| {
        label
            .split_whitespace()
            .filter(|word| !word.contains('.'))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let broken: Vec<String> = menu_labels()
        .into_iter()
        .filter(|label| {
            !ensemblr_ui::menu::is_title_case(&named(label)) || !breaks(label).is_empty()
        })
        .collect();
    assert!(
        broken.is_empty(),
        "menu labels not in Title Case:\n{}",
        broken.join("\n")
    );
}

#[test]
fn title_case_lets_short_words_rise_and_catches_sentence_case() {
    assert_eq!(breaks("Jump to Needs You"), Vec::<String>::new());
    assert_eq!(breaks("Branch from here"), ["here"]);
    assert_eq!(
        breaks("Sign In to Sync…"),
        Vec::<String>::new(),
        "a phrasal verb"
    );
    assert_eq!(breaks("Delete repository…"), ["repository…"]);
}

/// The glossary's product terms whose capitals every string keeps, as
/// `apps/ensemblr/GLOSSARY.md` writes them.
const TERMS: [&str; 12] = [
    "Workspace",
    "Project",
    "Board",
    "Session",
    "Chat tab",
    "Review comment",
    "Harness",
    "Dock",
    "Plan Mode",
    "Compute queue",
    "Setup script",
    "Run script",
];

/// Phrases where one of [`TERMS`] names another product's thing and stays
/// lower case.
const OTHERS: [&str; 8] = [
    "Infisical project",
    "Linear project",
    "Linear teams and projects",
    "Linear teams or projects",
    "Kaneo project",
    "Unknown project",
    "team or project",
    "login session",
];

/// Every `.rs` file under `dir`, but tests, snapshot scenes, fixtures, this
/// module and the keyboard walk's own test module.
fn sources(dir: &Path) -> Vec<PathBuf> {
    ensemblr_ui::source_scan::rust_files(
        dir,
        &["snapshots", "tests"],
        &["tests.rs", "fixtures.rs", "case.rs", "tab_order.rs"],
    )
    .unwrap()
}

/// A variable `{ $name }` in a catalogue message, written the way the
/// source's `format!` wrote it: `{}`.
fn without_variables(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{ $") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start..].find(" }") {
            out.push_str("{}");
            rest = &rest[start + end + 2..];
        } else {
            rest = &rest[start..];
            break;
        }
    }
    out.push_str(rest);
    out
}

/// The words of every English catalogue file, as [`literals`] gives the
/// source's: `(file:line, text)`.
fn catalogue_words() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales/en");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "ftl"))
        .collect();
    files.sort();
    files
        .into_iter()
        .flat_map(|file| {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&file).unwrap();
            source
                .lines()
                .enumerate()
                .filter_map(|(at, line)| {
                    ensemblr_ui::source_scan::catalogue_value(line).map(|text| {
                        (
                            format!("locales/en/{name}:{}", at + 1),
                            without_variables(text),
                        )
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The string literals of the user-facing code under `src/<dirs>`, before
/// each file's tests: `(path:line, text)`.
fn literals(dirs: &[&str]) -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|dir| sources(&src.join(dir)))
        .collect();
    let catalogue = if dirs.contains(&"strings") {
        catalogue_words()
    } else {
        Vec::new()
    };
    files
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let code = ensemblr_ui::source_scan::code_of(&source);
            let name = file
                .strip_prefix(&src)
                .unwrap_or(&file)
                .display()
                .to_string();
            ensemblr_ui::source_scan::string_literals(code)
                .into_iter()
                .map(move |(line, text)| (format!("{name}:{line}"), text))
                .collect::<Vec<_>>()
        })
        .chain(catalogue)
        .collect()
}

#[test]
fn a_label_after_a_gated_item_is_read_and_one_in_a_files_tests_is_not() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("words.rs"),
        "#[cfg(test)]\nconst SEEN: u8 = 0;\nconst SHOWN: &str = \"Open workspace\";\n\
         #[cfg(test)]\nmod tests {\n    const HIDDEN: &str = \"Close workspace\";\n}\n",
    )
    .unwrap();

    let read: Vec<String> = literals(&[dir.path().to_str().unwrap()])
        .into_iter()
        .map(|(_, text)| text)
        .collect();

    assert_eq!(read, ["Open workspace"]);
}

#[test]
fn every_string_keeps_the_glossarys_capitals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../GLOSSARY.md");
    let glossary = std::fs::read_to_string(root).unwrap();
    for term in TERMS {
        assert!(
            glossary.contains(&format!("**{term}**")),
            "{term} isn't a term of Ensemblr's glossary"
        );
    }
    let broken: Vec<String> = literals(&["strings", "ui", "model"])
        .into_iter()
        .filter(|(_, text)| text.contains(' '))
        .filter_map(|(at, text)| {
            let text = OTHERS
                .iter()
                .fold(text, |text, other| text.replace(other, ""));
            let terms = ensemblr_ui::source_scan::lowercased_terms(&text, &TERMS);
            (!terms.is_empty()).then(|| format!("{at}: {} in {text:?}", terms.join(", ")))
        })
        .collect();
    assert!(
        broken.is_empty(),
        "a product term keeps the glossary's capitals:\n{}",
        broken.join("\n")
    );
}

/// The words that end in "…" but are neither a menu item nor progress: a
/// field's placeholder, and the review panel's cut.
const ELLIPSIS_PLACEHOLDERS: [&str; 6] = [
    "…",
    "Choose…",
    "Something else…",
    "A note for {}…",
    "A note for the agent…",
    "Write a reply…",
];

#[test]
fn only_menu_items_and_progress_end_in_an_ellipsis() {
    let menus = menu_labels();
    let broken: Vec<String> = literals(&["strings"])
        .into_iter()
        .filter(|(_, text)| text.ends_with('…'))
        .filter(|(_, text)| {
            // Progress: "Loading…", "Asking GitHub…", "Moving to {machine}…".
            let first = text.split_whitespace().next().unwrap_or_default();
            !first.trim_end_matches('…').ends_with("ing")
                && !menus.iter().any(|menu| menu == text)
                && !ELLIPSIS_PLACEHOLDERS.contains(&text.as_str())
        })
        .map(|(at, text)| format!("{at}: {text}"))
        .collect();
    assert!(
        broken.is_empty(),
        "a button's label never ends in \"…\"; only a menu item, progress or a \
         placeholder does:\n{}",
        broken.join("\n")
    );
}

/// Names that keep their own capitals in a sentence-case label: themes,
/// other products and another product's feature.
const NAMED: [&str; 8] = [
    "One Dark Pro",
    "One Light",
    "Mocha and Latte",
    "Dark and Light",
    "Universal Auth",
    "Match System",
    "Vercel",
    "Netlify",
];

#[test]
fn every_other_short_label_is_sentence_case() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let mut proper: Vec<String> = ensemblr_ui::source_scan::PROPER
        .iter()
        .map(|word| (*word).to_owned())
        .collect();
    for glossary in ["apps/ensemblr/GLOSSARY.md", "GLOSSARY.md"] {
        proper.extend(ensemblr_ui::source_scan::glossary_words(&root.join(glossary)).unwrap());
    }
    // A term keeps its capital in its plural and possessive too, and the
    // Settings window, the History view and a byte count's unit are names.
    let proper: Vec<String> = proper
        .iter()
        .flat_map(|word| ["", "s", "es", "'s", "s'"].map(|end| format!("{word}{end}")))
        .chain(["Settings", "History", "B"].map(str::to_owned))
        .collect();
    let proper: Vec<&str> = proper.iter().map(String::as_str).collect();
    let menus = menu_labels();
    let broken: Vec<String> = literals(&["strings"])
        .into_iter()
        .filter(|(_, text)| {
            let words = text.split_whitespace().count();
            (2..=6).contains(&words)
                && !text.ends_with(['.', '?', '!', ':'])
                && !text.contains('\n')
                && !text.contains(": ")
                && !text.contains(" \u{b7} ")
                && !menus.iter().any(|menu| menu == text)
        })
        .filter(|(_, text)| {
            let text = NAMED
                .iter()
                .fold(text.clone(), |text, name| text.replace(name, "named"));
            // Each sentence starts with its own capital.
            !text
                .split(". ")
                .all(|sentence| ensemblr_ui::menu::is_sentence_case(sentence, &proper))
        })
        .map(|(at, text)| format!("{at}: {text}"))
        .collect();
    assert!(
        broken.is_empty(),
        "labels, buttons, headings and a picker's choices are sentence case; \
         a menu item or command name goes in menu_labels():\n{}",
        broken.join("\n")
    );
}
