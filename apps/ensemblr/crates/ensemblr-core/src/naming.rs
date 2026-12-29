//! How Workspaces and their branches get their names (Ensemblr 0.2
//! ADR 0043 §7-8, ADR 0050; the guide's "Branch naming").
//!
//! A cut Workspace starts on a generated placeholder, which also names its
//! folder and never moves. Its first prompt may give it a provisional name,
//! an agent may name it once, and a user rename makes the name the user's.

use std::collections::BTreeSet;

use ensemblr_base::capitalised;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::workspace::{Ownership, WORKSPACE_NAME_MAX, Workspace, WorkspaceName};

/// The longest slug, in characters, cut back to a word boundary.
pub const SLUG_MAX: usize = 40;

/// The most characters a Session's tab name from text keeps.
pub const TAB_TITLE_MAX: usize = 40;

/// A Session's tab name from `text`: its first line with something on
/// it, cut to [`TAB_TITLE_MAX`] characters at a word where it can be. A
/// word that ends exactly at the limit is kept. `None` for text with
/// nothing on it.
#[must_use]
pub fn tab_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let Some((end, _)) = line.char_indices().nth(TAB_TITLE_MAX) else {
        return Some(line.to_owned());
    };
    let (cut, rest) = line.split_at_checked(end).unwrap_or((line, ""));
    let at_word = cut
        .rfind(char::is_whitespace)
        .filter(|space| *space > 0 && !rest.starts_with(char::is_whitespace))
        .map_or(cut, |space| cut.get(..space).unwrap_or(cut));
    Some(at_word.trim_end().to_owned())
}

/// `text` as a branch slug: kebab-case, lower case, at most [`SLUG_MAX`]
/// characters cut at a word boundary, no stop words dropped. "Add a dark
/// mode toggle to the settings page" is `add-a-dark-mode-toggle-to-the-settings`.
/// `None` when nothing usable is left, and the placeholder stays.
///
/// Words are runs of ASCII letters and digits once accents are folded away,
/// so Dvořák is `dvorak` (ADR 0233); apostrophes vanish, so "don't" is
/// `dont`. A first word longer than [`SLUG_MAX`] is cut.
#[must_use]
pub fn slug(text: &str) -> Option<String> {
    let words: Vec<String> = words(text)
        .into_iter()
        .map(|mut word| {
            word.make_ascii_lowercase();
            word
        })
        .collect();
    let slug = fit(&words, usize::MAX, SLUG_MAX).join("-");
    (!slug.is_empty()).then_some(slug)
}

/// The most words an automatic Workspace name keeps (ADR 0152).
pub const BRIEF_WORDS: usize = 4;

/// The longest automatic branch slug, in characters (ADR 0152).
pub const BRIEF_MAX: usize = 24;

/// Words that say little in a name, dropped from an automatic one unless
/// nothing else is left.
const FILLER: &[&str] = &[
    "a", "about", "all", "also", "am", "an", "and", "any", "are", "as", "at", "be", "been", "but",
    "by", "can", "could", "do", "does", "for", "from", "get", "has", "have", "here", "i", "im",
    "in", "into", "is", "it", "its", "just", "lets", "me", "my", "need", "of", "on", "or", "our",
    "please", "really", "so", "some", "that", "the", "them", "there", "these", "this", "those",
    "to", "very", "want", "was", "we", "were", "with", "would", "you", "your",
];

/// A Workspace's automatic name and the slug of its branch, made of the
/// same words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    /// The display name: the words as written, joined by spaces.
    pub name: WorkspaceName,
    /// The words in lower case, joined by `-`.
    pub slug: String,
}

/// A short automatic name from `text`, a first message or its generated
/// title (ADR 0152): the first line with something on it, its filler
/// words dropped, then at most [`BRIEF_WORDS`] words whose slug fits in
/// [`BRIEF_MAX`] characters. "Add a dark mode toggle to the settings
/// page" is "Add dark mode toggle", `add-dark-mode-toggle`. `None` when
/// nothing usable is left.
#[must_use]
pub fn brief(text: &str) -> Option<Brief> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let all = words(line);
    let telling: Vec<String> = all
        .iter()
        .filter(|word| !FILLER.contains(&word.to_ascii_lowercase().as_str()))
        .cloned()
        .collect();
    let kept = fit(
        if telling.is_empty() { &all } else { &telling },
        BRIEF_WORDS,
        BRIEF_MAX,
    );
    let name = WorkspaceName::new(kept.join(" ")).ok()?;
    let slug = kept.join("-").to_ascii_lowercase();
    Some(Brief { name, slug })
}

/// The text whose [`brief`] name is `label` and then all of `slug`: the
/// label is cut to the words and characters the slug leaves it, so what
/// makes the name unique is never what the limits drop (ADR 0290).
/// "nightly-issue-triage" beside `bach` is "nightly issue bach".
#[must_use]
pub fn beside(label: &str, slug: &str) -> String {
    let slug = words(slug);
    let room = BRIEF_MAX.saturating_sub(slug.join("-").len() + 1);
    let mut name = fit(&words(label), BRIEF_WORDS.saturating_sub(slug.len()), room);
    name.extend(slug);
    name.join(" ")
}

/// The runs of ASCII letters and digits in `text` with its accents folded
/// away, as written, with apostrophes dropped: "don't" is `dont` and
/// "Dvořák" is `Dvorak` (ADR 0233). A letter with no ASCII base, such as
/// `ł` or any letter of a non-Latin script, splits words as before.
fn words(text: &str) -> Vec<String> {
    let folded: String = text.nfd().filter(|&c| !is_combining_mark(c)).collect();
    folded
        .split(|c: char| !(c.is_ascii_alphanumeric() || is_apostrophe(c)))
        .map(|word| word.replace(is_apostrophe, ""))
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether `c` is an apostrophe, typed (`'`) or typographic (`’`).
const fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// The first of `words`, at most `count` of them, that fit in `max`
/// characters joined by one separator each; a first word longer than
/// `max` is cut to it. The words are ASCII, so bytes are characters.
fn fit(words: &[String], count: usize, max: usize) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut length = 0;
    for word in words.iter().take(count) {
        let longer = length + usize::from(!kept.is_empty()) + word.len();
        if longer > max {
            if kept.is_empty() {
                kept.push(word.chars().take(max).collect());
            }
            break;
        }
        length = longer;
        kept.push(word.clone());
    }
    kept
}

/// Renders a Workspace's `label` as words, keeping the letters and marks of
/// any script and apostrophes (ADR 0233). Prose keeps allowed punctuation.
/// A label without whitespace expands separators and capitalises its
/// start. Cuts at a word within the name limit and returns `None` if no
/// valid name remains.
#[must_use]
pub fn display_name(label: &str) -> Option<WorkspaceName> {
    let composed: String = label.nfc().collect();
    let prose = composed.contains(char::is_whitespace);
    let label = if prose {
        composed.as_str()
    } else {
        composed.trim_start_matches('.')
    };
    let allowed = |c: char| {
        c.is_alphanumeric()
            || is_combining_mark(c)
            || is_apostrophe(c)
            || c == '.'
            || (prose && matches!(c, '_' | '-'))
    };
    let words: Vec<&str> = label
        .split(|c: char| !allowed(c))
        .filter(|word| !word.is_empty())
        .collect();
    let name = if prose {
        words.join(" ")
    } else {
        slug_words(label, &words)
    };
    WorkspaceName::new(cut_at_word(
        name.trim_start_matches(['.', ' ']),
        WORKSPACE_NAME_MAX,
    ))
    .ok()
}

/// Common branch words kept separate from following numbers so they don't
/// look like tracker keys, including conventional-commit types.
const NON_KEY_WORDS: &[&str] = &[
    "add", "build", "bump", "chore", "ci", "docs", "feat", "fix", "http", "https", "issue", "node",
    "perf", "phase", "refactor", "revert", "rust", "step", "style", "test",
];

/// Joins the cleaned `words` of `label`, keeping a leading issue key intact.
fn slug_words(label: &str, words: &[&str]) -> String {
    let mut parts = label.split(['-', '_']);
    // shortcut: other words followed by digits can resemble keys, use tracker context if false positives matter.
    if let (Some(key), Some(number), [_, _, rest @ ..]) = (parts.next(), parts.next(), words)
        && (2..=5).contains(&key.len())
        && key.bytes().all(|byte| byte.is_ascii_alphabetic())
        && !NON_KEY_WORDS
            .iter()
            .any(|word| word.eq_ignore_ascii_case(key))
        && number.len() >= 2
        && number.bytes().all(|byte| byte.is_ascii_digit())
    {
        let key = format!("{}-{number}", key.to_ascii_uppercase());
        return if rest.is_empty() {
            key
        } else {
            format!("{key} {}", capitalised_words(rest))
        };
    }
    capitalised_words(words)
}

/// Joins `words` with spaces and capitalises the first character if it is
/// a letter, of any script: "über cool" is "Über cool".
pub(crate) fn capitalised_words(words: &[&str]) -> String {
    capitalised(&words.join(" "))
}

/// The longest start of `text` that is at most `max` characters and ends
/// at a word, or its first `max` characters when its first word is longer.
fn cut_at_word(text: &str, max: usize) -> String {
    let cut: String = text.chars().take(max).collect();
    let at_word = cut.len() == text.len() || text.chars().nth(max) == Some(' ');
    match cut.rsplit_once(' ') {
        Some((words, _)) if !at_word => words.trim_end().to_owned(),
        _ => cut,
    }
}

/// `slug` under the branch prefix, which is taken literally:
/// [`crate::layers::branch_prefix`] says what it is.
#[must_use]
pub fn with_prefix(prefix: &str, slug: &str) -> String {
    format!("{prefix}{slug}")
}

/// What a new name must not collide with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    /// Every local branch, and every branch a Workspace record of the Project
    /// holds, archived ones included, by its full name (`octocat/bach`). A
    /// slug is taken when any `/`-segment of one equals it.
    pub branches: BTreeSet<String>,
    /// Every folder under the Project's `workspaces/<project>/`, and every
    /// slug a Workspace record of the Project holds, archived ones
    /// included, since a restore puts a Workspace back where it was.
    pub slugs: BTreeSet<String>,
}

impl Taken {
    /// Whether `name` collides with anything, ignoring ASCII case, since a
    /// case-insensitive file system holds both refs and folders.
    fn has(&self, name: &str) -> bool {
        let same = |other: &str| other.eq_ignore_ascii_case(name);
        self.slugs.iter().any(|slug| same(slug))
            || self
                .branches
                .iter()
                .any(|branch| branch.split('/').any(same))
    }
}

/// `slug` if nothing has it, else `slug-2`, `slug-3` and so on. Only a cut
/// consults this; adopting never does (R6).
#[must_use]
pub fn allocate(slug: &str, taken: &Taken) -> String {
    std::iter::once(slug.to_owned())
        .chain((2..=u32::MAX).map(|n| format!("{slug}-{n}")))
        .find(|candidate| !taken.has(candidate))
        .unwrap_or_else(|| slug.to_owned())
}

/// Ensemblr 0.2's pool of composer surnames, each spelled the way the
/// composer spells it, in the order of their slugs (ADR 0232, 0233).
const COMPOSERS: &str = "Adams Andriessen Aperghis Arensky Bach Balakirev Balfe Barry Bartók \
     Beethoven Berg Berlioz Bernstein Bizet Boccherini Borodin Boulez Brahms Britell Britten \
     Brower Bruckner Cage Carpenter Carrer Cherubini Chopin Christodoulides Christou Clementi \
     Coker Copland Corelli Cui Debussy Denisov Derivière Desplat Dvořák Einaudi Elfman Elgar \
     Eno Faltermeyer Fauré Fox Gershwin Giacchino Ginastera Glass Glazunov Glière Glinka \
     Gluck Goldsmith Göransson Gordon Górecki Graves Greenwood Gregson-Williams Grieg \
     Gubaidulina Handel Hatzidakis Hatzis Haydn Herrmann Hindemith Hisaishi Holst Horner \
     Howard Ives Iwata Janáček Jarre Kabalevsky Kalinnikov Kalomiris Karageorgis Karaindrou \
     Kavallaris Khachaturian Kondo Korb Kyd Kyriakides Larkin Lavrangas Ligeti Liszt \
     Logothetis Loizos Lyadov Mahler Mamangakis Mancini Mantzaros Marianelli Markopoulos \
     McCreary Medtner Mendelssohn Messiaen Michaelides Mikroutsikos Milhaud Mitropoulos \
     Mitsuda Monteverdi Moroder Morricone Mozart Mussorgsky Newman Nyman O'Donnell Pachelbel \
     Papadimitriou Pärt Penderecki Poulenc Powell Prokofiev Puccini Purcell Rachmaninov Raine \
     Rameau Ravel Reich Reznor Richter Riley Rimsky-Korsakov Rosenfeld Rossini Saint-Saëns \
     Sakamoto Salieri Salvatori Samaras Satie Scarlatti Schnittke Schoenberg Schubert \
     Schumann Schyman Scriabin Shimomura Shore Shostakovich Sibelius Silvestri Skalkottas \
     Skordis Slavov Smetana Soken Soule Spanoudakis Spear Stockhausen Strauss Stravinsky \
     Stylianou Sugiyama Sviridov Taneyev Tangerine Tavener Tchaikovsky Telemann Theodorakis \
     Tin Tokas Uematsu Vangelis Velasco Verdi Vivaldi Vreeland Wagner Webern Williams Wintory \
     Xarhakos Xenakis Yamaoka Yiruma Yoshimatsu Zimmer Zur";

/// Renders `allocated`, a slug from [`placeholder`], as the Workspace's
/// name: the composer's surname as `COMPOSERS` spells it, and an
/// allocation suffix after a space (`saint-saens-2` is `Saint-Saëns 2`).
/// Returns `None` for a slug no composer has.
#[must_use]
pub fn placeholder_name(allocated: &str) -> Option<WorkspaceName> {
    let (surname, suffix) = match allocated.rsplit_once('-') {
        Some((surname, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (surname, Some(n))
        }
        _ => (allocated, None),
    };
    let title = COMPOSERS
        .split_whitespace()
        .find(|title| slug(title).as_deref() == Some(surname))?;
    let name = match suffix {
        Some(n) => format!("{title} {n}"),
        None => title.to_owned(),
    };
    WorkspaceName::new(name).ok()
}

/// Whether `name` is a composer's title from `COMPOSERS` with no suffix,
/// such as `Gregson-Williams`.
///
/// Such a title can have a dash and no space, so it reads like a legacy
/// slug; the start-up name repair asks this so it never undoes the hyphen.
#[must_use]
pub fn is_composer_title(name: &str) -> bool {
    COMPOSERS.split_whitespace().any(|title| title == name)
}

/// A placeholder slug for a new cut Workspace, from `COMPOSERS`, picked by
/// `seed` and allocated against `taken`: the next free composer after the
/// one `seed` picks, or that one with a suffix once every one is taken.
#[must_use]
pub fn placeholder(seed: u64, taken: &Taken) -> String {
    let slugs: Vec<String> = COMPOSERS.split_whitespace().filter_map(slug).collect();
    let count = slugs.len();
    let start = usize::try_from(seed % count as u64).unwrap_or_default();
    let mut from_seed = slugs.iter().cycle().skip(start).take(count);
    let first = from_seed.clone().next().cloned().unwrap_or_default();
    from_seed
        .find(|name| !taken.has(name))
        .map_or_else(|| allocate(&first, taken), String::clone)
}

/// Whether the first prompt may name `workspace` provisionally: it still
/// carries its placeholder, has no provisional or agent name yet, and cut
/// its branch (ADR 0050). The daemon asks again under the Workspace's lock.
#[must_use]
pub fn may_name_provisionally(workspace: &Workspace) -> bool {
    let naming = workspace.naming;
    naming.placeholder
        && !naming.provisional
        && !naming.named
        && workspace.ownership == Ownership::Cut
}

/// Whether an agent may still name `workspace`: nobody named it yet, and
/// it cut its branch. A user rename clears the placeholder, so it counts
/// as named; a provisional name doesn't.
#[must_use]
pub fn may_name(workspace: &Workspace) -> bool {
    let naming = workspace.naming;
    (naming.placeholder || naming.provisional)
        && !naming.named
        && workspace.ownership == Ownership::Cut
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        COMPOSERS, SLUG_MAX, Taken, allocate, display_name, may_name, may_name_provisionally,
        placeholder, placeholder_name, slug, with_prefix,
    };
    use crate::events::{NamedBy, WorkspaceEvent, fold_workspace};
    use crate::{BoardColumn, BranchName, NameState, Ownership, Source, Workspace, WorkspaceName};

    fn taken(branches: &[&str], slugs: &[&str]) -> Taken {
        Taken {
            branches: branches.iter().map(|b| (*b).to_owned()).collect(),
            slugs: slugs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn workspace(ownership: Ownership) -> Workspace {
        let event = WorkspaceEvent::Created {
            pickup: None,
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
            name: WorkspaceName::new("poulenc").unwrap(),
            naming: NameState {
                placeholder: ownership == Ownership::Cut,
                ..NameState::default()
            },
            branch: BranchName::new("octocat/poulenc").unwrap(),
            ownership,
            base: None,
            source: Source::DefaultBranch,
            column: BoardColumn::InProgress,
            issues: Vec::new(),
        };
        fold_workspace(
            None,
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
            &event,
        )
        .unwrap()
    }

    fn named(workspace: &Workspace, by: NamedBy) -> Workspace {
        let event = WorkspaceEvent::Named {
            name: Some(WorkspaceName::new("Dark mode").unwrap()),
            branch: None,
            by,
        };
        fold_workspace(Some(workspace.clone()), workspace.id, &event).unwrap()
    }

    // N2
    #[test]
    fn n2_a_sentence_becomes_a_slug_cut_at_a_word() {
        assert_eq!(
            slug("Add a dark mode toggle to the settings page").as_deref(),
            Some("add-a-dark-mode-toggle-to-the-settings")
        );
    }

    #[test]
    fn a_brief_name_keeps_a_few_telling_words_of_the_first_line() {
        let brief = |text| super::brief(text).map(|b| (b.name.as_str().to_owned(), b.slug));
        let pair = |name: &str, slug: &str| Some((name.to_owned(), slug.to_owned()));

        assert_eq!(
            brief("Add a dark mode toggle to the settings page"),
            pair("Add dark mode toggle", "add-dark-mode-toggle")
        );
        assert_eq!(
            brief("\n Fix the parser\nIt drops the last token."),
            pair("Fix parser", "fix-parser")
        );
        assert_eq!(
            brief("Noticed a lot of issues with dialogs in the settings window"),
            pair("Noticed lot issues", "noticed-lot-issues")
        );
        assert_eq!(
            brief("Don\u{2019}t crash"),
            pair("Dont crash", "dont-crash")
        );
    }

    #[test]
    fn a_brief_name_of_only_filler_keeps_the_filler() {
        assert_eq!(super::brief("do it").unwrap().slug, "do-it");
    }

    #[test]
    fn a_brief_name_never_passes_its_limits() {
        let long = super::brief(&format!("{} tail", "x".repeat(30))).unwrap();
        let many = super::brief("one two three four five six").unwrap();

        assert_eq!(long.slug, "x".repeat(super::BRIEF_MAX));
        assert_eq!(many.slug, "one-two-three-four");
        assert_eq!(super::brief("日本語 -- "), None);
    }

    #[test]
    fn a_label_beside_a_slug_is_cut_so_the_brief_name_keeps_the_slug() {
        let slug = |label, slug| super::brief(&super::beside(label, slug)).unwrap().slug;

        assert_eq!(slug("explore", "gliere"), "explore-gliere");
        assert_eq!(slug("nightly-issue-triage", "bach"), "nightly-issue-bach");
        assert_eq!(
            slug("explore", "gregson-williams-2"),
            "explo-gregson-williams-2"
        );
        assert_eq!(slug("one-two-three-four", "bach-2"), "one-two-bach-2");
    }

    #[test]
    fn a_slug_drops_punctuation_and_case() {
        assert_eq!(
            slug("  Fix: the CI's flaky_test!! ").as_deref(),
            Some("fix-the-cis-flaky-test")
        );
        assert_eq!(slug("Don\u{2019}t crash").as_deref(), Some("dont-crash"));
    }

    #[test]
    fn a_slug_of_nothing_usable_is_none() {
        assert_eq!(slug("日本語"), None);
        assert_eq!(slug(" -- "), None);
    }

    #[test]
    fn a_first_word_longer_than_the_limit_is_cut() {
        let long = "a".repeat(50);

        assert_eq!(slug(&format!("{long} b")), Some("a".repeat(SLUG_MAX)));
    }

    /// Checks slash-separated labels, issue keys, and case preservation.
    #[test]
    fn labels_become_readable_names() {
        for (label, expected) in [
            (
                "aa-290-connect-form-questions",
                "AA-290 Connect form questions",
            ),
            ("TSC-407", "TSC-407"),
            ("CI/CD", "CI CD"),
            ("fix-404-page", "Fix 404 page"),
            ("issue-42-fix-login", "Issue 42 fix login"),
            ("HTTP-500-errors", "HTTP 500 errors"),
            ("rust-2024-edition", "Rust 2024 edition"),
            ("node-20-upgrade", "Node 20 upgrade"),
            ("2fa-login", "2fa login"),
            ("README_v2", "README v2"),
            ("aa@290-fix-login", "Aa 290 fix login"),
            ("aa-2-fix-login", "Aa 2 fix login"),
            ("rodrigo", "Rodrigo"),
        ] {
            assert_eq!(display_name(label).unwrap().as_str(), expected);
        }
        assert_eq!(display_name("---___"), None);
    }

    /// Checks the existing cleanup for prose labels.
    #[test]
    fn w11_a_label_is_sanitised_into_a_display_name() {
        let name = |label| display_name(label).map(|name| name.as_str().to_owned());

        assert_eq!(
            name("Fix: crash ✨ on start").as_deref(),
            Some("Fix crash on start")
        );
        assert_eq!(
            name("...hidden/ path_v1.2").as_deref(),
            Some("hidden path_v1.2")
        );
        assert_eq!(name("✨✨"), None);
        assert_eq!(name("   "), None);
    }

    /// Checks the word boundary and the fallback for a single long word.
    #[test]
    fn w11_a_long_label_is_cut_back_to_its_last_whole_word() {
        let label = format!("{} tail", "word ".repeat(13));
        let name = display_name(&label).unwrap();

        assert!(name.as_str().len() <= 64);
        assert!(name.as_str().ends_with("word"));
        assert_eq!(
            display_name(&"x".repeat(70)).unwrap().as_str(),
            format!("X{}", "x".repeat(63))
        );
    }

    #[test]
    fn a_prefix_is_taken_literally() {
        assert_eq!(with_prefix("octocat/", "bach"), "octocat/bach");
        assert_eq!(with_prefix("", "bach"), "bach");
        assert_eq!(with_prefix("feat-", "bach"), "feat-bach");
    }

    // W10
    #[test]
    fn w10_a_slug_taken_by_any_segment_of_a_branch_gets_a_suffix() {
        assert_eq!(allocate("bach", &Taken::default()), "bach");
        assert_eq!(allocate("bach", &taken(&["octocat/bach"], &[])), "bach-2");
        assert_eq!(
            allocate("bach", &taken(&["bach", "Bach-2"], &["bach-3"])),
            "bach-4"
        );
        assert_eq!(allocate("bach", &taken(&["octocat/bachelor"], &[])), "bach");
    }

    #[test]
    fn every_composer_has_a_valid_title_and_its_own_branch_slug() {
        let titles: Vec<&str> = COMPOSERS.split_whitespace().collect();
        let slugs: Vec<String> = titles.iter().filter_map(|title| slug(title)).collect();
        let unique: BTreeSet<&str> = slugs.iter().map(String::as_str).collect();

        assert!(titles.len() >= 150, "{}", titles.len());
        assert_eq!(slugs.len(), titles.len());
        assert_eq!(unique.len(), slugs.len());
        for (title, slug) in titles.iter().zip(&slugs) {
            assert_eq!(WorkspaceName::new(*title).unwrap().as_str(), *title);
            assert!(BranchName::new(slug.as_str()).is_ok(), "{slug}");
        }
    }

    #[test]
    fn a_placeholder_name_is_the_composer_spelled_correctly() {
        for (allocated, expected) in [
            ("bach", "Bach"),
            ("bach-2", "Bach 2"),
            ("gregson-williams", "Gregson-Williams"),
            ("rimsky-korsakov-3", "Rimsky-Korsakov 3"),
            ("dvorak", "Dvořák"),
            ("saint-saens-2", "Saint-Saëns 2"),
            ("odonnell", "O'Donnell"),
            ("mccreary", "McCreary"),
        ] {
            assert_eq!(placeholder_name(allocated).unwrap().as_str(), expected);
        }
        assert_eq!(placeholder_name("nobody"), None);
    }

    #[test]
    fn a_name_takes_any_alphabet_and_apostrophes_and_its_slug_folds_accents() {
        for name in [
            "Dvořák",
            "O'Donnell",
            "O\u{2019}Donnell",
            "Чайковский",
            "नमस्ते",
            "ไม้",
        ] {
            assert_eq!(WorkspaceName::new(name).unwrap().as_str(), name);
        }
        assert_eq!(
            WorkspaceName::new("Dvor\u{030c}a\u{0301}k")
                .unwrap()
                .as_str(),
            "Dvořák"
        );
        assert!(WorkspaceName::new("a/b").is_err());
        assert_eq!(
            slug("Dvořák's Saint-Saëns").as_deref(),
            Some("dvoraks-saint-saens")
        );
        for (label, expected) in [
            ("saint-saëns", "Saint saëns"),
            ("über-cool", "Über cool"),
            ("o\u{2019}donnell-fix", "O\u{2019}donnell fix"),
            ("Fix O'Donnell", "Fix O'Donnell"),
        ] {
            assert_eq!(display_name(label).unwrap().as_str(), expected);
        }
    }

    #[test]
    fn a_placeholder_is_stable_and_skips_taken_names() {
        let first = placeholder(7, &Taken::default());

        assert_eq!(placeholder(7, &Taken::default()), first);
        assert_ne!(placeholder(7, &taken(&[], &[&first])), first);
    }

    #[test]
    fn once_every_composer_is_taken_a_placeholder_gets_a_suffix() {
        let all: Vec<String> = COMPOSERS.split_whitespace().filter_map(slug).collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let first = placeholder(0, &Taken::default());

        assert_eq!(placeholder(0, &taken(&[], &all)), format!("{first}-2"));
    }

    // N4
    #[test]
    fn n4_a_user_rename_stops_automatic_naming_for_good() {
        let renamed = named(&workspace(Ownership::Cut), NamedBy::User);

        assert!(!may_name(&renamed));
        assert!(!may_name_provisionally(&renamed));
    }

    #[test]
    fn n4_an_adopted_branch_is_never_named_automatically() {
        let adopted = workspace(Ownership::Adopted);

        assert!(!may_name(&adopted));
        assert!(!may_name_provisionally(&adopted));
    }

    // N5
    #[test]
    fn n5_the_first_prompt_names_a_cut_placeholder_once() {
        let fresh = workspace(Ownership::Cut);
        let guessed = named(&fresh, NamedBy::Provisional);

        assert!(may_name_provisionally(&fresh));
        assert!(!may_name_provisionally(&guessed));
        assert!(may_name(&guessed), "the agent's naming still counts");
    }

    #[test]
    fn an_agent_names_a_workspace_once() {
        let fresh = workspace(Ownership::Cut);

        assert!(may_name(&fresh));
        assert!(!may_name(&named(&fresh, NamedBy::Agent)));
    }

    #[test]
    fn a_tab_title_is_the_first_line_with_something_on_it() {
        assert_eq!(
            super::tab_title("\n  Fix the parser  \nthen the tests").as_deref(),
            Some("Fix the parser")
        );
        assert_eq!(super::tab_title(" \n\t\n"), None);
    }

    #[test]
    fn a_long_line_is_cut_at_a_word() {
        let long = "Rewrite the session manager so that every Harness resumes the same way";

        let cut = super::tab_title(long).unwrap();

        assert_eq!(cut, "Rewrite the session manager so that");
        assert!(cut.chars().count() <= 40);
        let unbroken = "x".repeat(60);
        assert_eq!(super::tab_title(&unbroken).unwrap().chars().count(), 40);
        let exact = format!("{} test more", "a".repeat(35));
        assert_eq!(
            super::tab_title(&exact),
            Some(format!("{} test", "a".repeat(35)))
        );
    }
}
