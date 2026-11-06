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

#[test]
fn every_command_and_menu_item_is_title_case() {
    use super::create_from as project_menu;
    let labels = crate::command::all()
        .map(|command| super::commands::label(command.id))
        .chain([
            project_menu::NEW_WORKSPACE,
            project_menu::CREATE_FROM,
            project_menu::WORKSPACE_ARCHIVE,
            project_menu::REPOSITORY_SETTINGS,
            project_menu::DELETE_REPOSITORY,
            super::chat::timeline::BRANCH,
            super::agent::files::RESTORE_ITEM,
            super::open_in::COPY_PATH,
            super::open_in::REFRESH,
        ]);
    let broken: Vec<String> = labels
        .filter_map(|label| {
            let words = breaks(label);
            (!words.is_empty()).then(|| format!("{label:?}: {words:?}"))
        })
        .collect();
    assert!(broken.is_empty(), "not Title Case:\n{}", broken.join("\n"));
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
