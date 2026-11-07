//! One label case for menus and commands: Title Case, the macOS menu
//! bar's. Apple's rule capitalises every word but articles, coordinating
//! conjunctions and prepositions of four letters or fewer, which may rise
//! in a phrasal verb such as Sign In; so the command names, the menu bar
//! and the context menus read alike.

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

/// Every label a popup menu shows that comes from Ensemblr's own words:
/// the command table's, then the menu-only constants. A user's names
/// (Projects, scripts, branches, models) keep their own case and aren't
/// here.
fn menu_labels() -> Vec<&'static str> {
    use super::create_from as project_menu;
    use super::integrations::trackers;
    use super::review::{panel, surface};
    use crate::model::trackers::{Sort, SourceFacet};
    let commands = crate::command::all().map(|command| super::commands::label(command.id));
    let workspace = crate::command::all()
        .filter_map(|command| super::commands::in_workspace_submenu(command.id));
    commands
        .chain(workspace)
        .chain([
            project_menu::NEW_WORKSPACE,
            project_menu::CREATE_FROM,
            project_menu::WORKSPACE_ARCHIVE,
            project_menu::REPOSITORY_SETTINGS,
            project_menu::DELETE_REPOSITORY,
            super::chat::timeline::BRANCH,
            super::chat::timeline::COPY,
            super::chat::timeline::SELECT_ALL,
            super::chat::tabs::RENAME,
            super::agent::files::RESTORE_ITEM,
            super::agent::modes::SAME_MODEL,
            super::open_in::COPY_PATH,
            super::open_in::REFRESH,
            super::commands::pin(true),
            super::commands::pin(false),
            super::commands::MOVE_TO,
            super::commands::COPY_SUBMENU,
            super::commands::REPOSITORY_SUBMENU,
            super::commands::SYNC_SUBMENU,
            super::commands::UNDO,
            super::commands::REDO,
            super::commands::CUT,
            super::commands::COPY,
            super::commands::PASTE,
            super::commands::SELECT_ALL,
            super::sidebar::OPEN_PROJECT_ITEM,
            super::sidebar::OPEN_GITHUB_PROJECT,
            super::sidebar::QUICK_START,
            super::terminals::CONFIGURE,
            super::review::MARK_NOT_VIEWED,
            surface::REOPEN,
            surface::COMMENT_HERE,
            surface::COPY_LINE,
            surface::COPY_HUNK,
            panel::ALL_CHANGES,
            panel::UNCOMMITTED,
            trackers::OPEN_IN_LINEAR,
            trackers::OPEN_IN_GITHUB,
            trackers::CREATE_WORKSPACE,
            trackers::DISMISS,
            trackers::ANYONE,
            trackers::ME,
            trackers::UNASSIGNED,
            trackers::source(SourceFacet::All),
            trackers::sort(Sort::Priority),
            trackers::sort(Sort::Updated),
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
    let broken: Vec<&str> = menu_labels()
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
