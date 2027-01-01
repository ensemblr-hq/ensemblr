//! What a new Task starts with when its request names nothing: the Access
//! level, Approval mode, Grants, model and thinking level the user set in
//! Settings, or the Access level and Approval mode they last switched a
//! Task to (ADR 0032, ADR 0040).
//!
//! They are a preference, not history, so they live in the store's meta
//! table rather than the log, and never sync to another Machine. While
//! following the last choice is on, which it is unless the user turned it
//! off, a client's request to change a Task sets the level and mode; a Task
//! started with explicit values, an Automation's Run and the daemon's own
//! changes leave them alone. Grants, the model and the thinking level never
//! follow a Task: they change only when the user sets the defaults.

use concierge_core::{AccessLevel, AccountChoice, ApprovalMode, Grant, Harness};
use concierge_protocol::{
    AgentSettings, Failure, FailureKind, MuseContributorMode, NewTaskDefaults,
};

use crate::grants;
use crate::options;
use crate::registry::{Shared, internal};
use crate::store::StoreHandle;

pub(crate) mod account;
pub(crate) mod model;
pub(crate) mod starred;

/// The meta key of the default Access level.
const ACCESS_KEY: &str = "new_task_access";
/// The meta key of the default Approval mode.
const APPROVAL_MODE_KEY: &str = "new_task_approval_mode";
/// The meta key of the default Grants: their words, comma-separated, and an
/// empty value for none.
const GRANTS_KEY: &str = "new_task_grants";
/// The meta key of whether switching a Task's level or mode sets the
/// default too: `true` or `false`.
const FOLLOW_LAST_KEY: &str = "new_task_follow_last";

/// The meta key of the default Harness: its word, empty for Claude Code.
const HARNESS_KEY: &str = "new_task_harness";

/// The meta key of what Muse Code Tasks do about Contributor mode.
const MUSE_CONTRIBUTOR_KEY: &str = "new_task_muse_contributor_mode";
/// How the agents in Tasks start other agents, as JSON (ADR 0325).
const AGENTS_KEY: &str = "agent_settings";

/// The Access level a new Task starts with when none is stored.
const DEFAULT_ACCESS: AccessLevel = AccessLevel::FullAccess;
/// The Approval mode a new Task starts with when none is stored: Ask, so
/// nothing is written without the user seeing it first.
const DEFAULT_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;
/// Whether the defaults follow the last choice when nothing is stored.
const DEFAULT_FOLLOW_LAST: bool = true;

/// A change the user made to one Task that the next new Task starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The Task's Access level.
    Access(AccessLevel),
    /// The Task's Approval mode.
    ApprovalMode(ApprovalMode),
}

impl Choice {
    /// The meta pairs that remember it. An Access level takes with it the
    /// Grants it can't hold: a Grant stored for a higher level would come
    /// back when a later Task raised the level again, which the user never
    /// confirmed.
    async fn meta(self, store: &StoreHandle) -> Result<Vec<(String, String)>, Failure> {
        Ok(match self {
            Self::Access(level) => {
                let grants = permitted(stored_grants(store).await?, level);
                vec![
                    (ACCESS_KEY.to_owned(), level_word(level).to_owned()),
                    (GRANTS_KEY.to_owned(), grants_words(&grants)),
                ]
            }
            Self::ApprovalMode(mode) => {
                vec![(APPROVAL_MODE_KEY.to_owned(), mode_word(mode).to_owned())]
            }
        })
    }
}

/// Remembers `choice` for the next new Task, while the defaults follow the
/// last choice. The change it records has already happened, so a store that
/// can't keep it is logged, not reported to the client that asked for the
/// change. It holds [`Shared::defaults`] from the reads to the write, so a
/// change from Settings in between isn't overwritten.
pub(crate) async fn remember(shared: &Shared, choice: Choice) {
    let store = &shared.store;
    let _writing = shared.defaults.lock().await;
    let pairs = match follows_last_choice(store).await {
        Ok(true) => choice.meta(store).await,
        Ok(false) => return,
        Err(failure) => Err(failure),
    };
    let pairs = match pairs {
        Ok(pairs) => pairs,
        Err(failure) => {
            tracing::warn!(error = %failure.message, ?choice, "couldn't tell what to remember for the next new Task");
            return;
        }
    };
    if let Err(error) = store.append_with_meta(Vec::new(), pairs).await {
        tracing::warn!(%error, ?choice, "couldn't remember a choice for the next new Task");
    }
}

/// What a new Task starts with: the Access level, the Approval mode and the
/// Grants to switch on. [`for_new_task`] says where each comes from.
pub(crate) type Starting = (AccessLevel, ApprovalMode, Vec<Grant>);

/// What a new Task starts with. `access` and `approval_mode` are used where
/// given, the stored default where not, and Full access and Ask where
/// nothing is stored either. `grants` are used as given, even none; left
/// `None` they are the stored default Grants that the resulting level
/// permits, never more, and never an error.
pub(crate) async fn for_new_task(
    store: &StoreHandle,
    access: Option<AccessLevel>,
    approval_mode: Option<ApprovalMode>,
    grants: Option<Vec<Grant>>,
) -> Result<Starting, Failure> {
    let (access, approval_mode) = access_and_mode(store, access, approval_mode).await?;
    let grants = match grants {
        Some(grants) => grants,
        None => permitted(stored_grants(store).await?, access),
    };
    Ok((access, approval_mode, grants))
}

/// The Harness a new Task runs on: `requested` where given, else
/// [`default_harness`]. One the request names that this Machine lacks is
/// refused.
///
/// # Errors
///
/// [`concierge_protocol::FailureKind::InvalidRequest`] for a requested
/// Harness that isn't installed.
pub(crate) async fn harness_for_new_task(
    shared: &Shared,
    requested: Option<Harness>,
) -> Result<Harness, Failure> {
    match requested {
        Some(harness) if shared.installed_harnesses().contains(&harness) => Ok(harness),
        Some(harness) => Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("{harness} isn't installed on this computer."),
        )),
        None => default_harness(shared).await,
    }
}

/// The Harness a Task that names none starts on, for a new Task from the
/// CLI or the Ensemblr Bridge and for an Automation's Run (ADR 0200): the
/// default from Settings when it is ready, else the first ready one.
/// Where none is ready, the default or the first installed one, so a new
/// Task is never born read-only on a Machine that has any Harness.
pub(crate) async fn default_harness(shared: &Shared) -> Result<Harness, Failure> {
    let stored = stored_harness(&shared.store).await?;
    let installed = shared.installed_harnesses();
    let ready = Box::pin(crate::diagnostics::ready_harnesses(shared)).await;
    Ok(pick_harness(stored, &installed, &ready))
}

/// `stored` when it is ready, else the first of `ready`, else `stored` when
/// it is installed, else the first of `installed`, else Claude Code, in
/// [`Harness::ALL`] order.
fn pick_harness(stored: Option<Harness>, installed: &[Harness], ready: &[Harness]) -> Harness {
    let first = |among: &[Harness]| Harness::ALL.into_iter().find(|h| among.contains(h));
    stored
        .filter(|harness| ready.contains(harness))
        .or_else(|| first(ready))
        .or_else(|| stored.filter(|harness| installed.contains(harness)))
        .or_else(|| first(installed))
        .unwrap_or_default()
}

/// The Access level and Approval mode a new Task starts with: `access` and
/// `approval_mode` where given, the stored defaults where not, and Full
/// access and Ask where nothing is stored either.
pub(crate) async fn access_and_mode(
    store: &StoreHandle,
    access: Option<AccessLevel>,
    approval_mode: Option<ApprovalMode>,
) -> Result<(AccessLevel, ApprovalMode), Failure> {
    let access = match access {
        Some(level) => level,
        None => stored_level(store).await?,
    };
    let approval_mode = match approval_mode {
        Some(mode) => mode,
        None => stored_mode(store).await?,
    };
    Ok((access, approval_mode))
}

/// The defaults as Settings shows them. The Grants are the stored ones the
/// stored level permits: a level lowered by following the last choice leaves
/// Grants it can't hold, and they aren't offered.
pub(crate) async fn read(shared: &Shared) -> Result<NewTaskDefaults, Failure> {
    let store = &shared.store;
    let access = stored_level(store).await?;
    Ok(NewTaskDefaults {
        access,
        approval_mode: stored_mode(store).await?,
        grants: permitted(stored_grants(store).await?, access),
        follow_last_choice: follows_last_choice(store).await?,
        model: model::stored_model(store)
            .await?
            .map(|model| model.as_str().to_owned()),
        thinking_level: model::stored_level(store).await?,
        harness: stored_harness(store).await?,
        account: Some(account::default_account(shared).await?),
        muse_contributor_mode: muse_contributor_mode(store).await?,
        agents: shared.agents.settings(),
    })
}

/// Replaces the defaults with `defaults` and answers with what was stored:
/// the Grants without repeats, in the order of [`Grant::ALL`], and Claude
/// Code's `default` model as none, and the Default Account in force, which
/// stays as it was when `defaults` leaves it out (ADR 0097). It is checked
/// like starting a Task with them, so the user finds out now rather than at
/// their next Chat. The model needn't be offered: the list may not be known
/// yet. An Account this Machine isn't signed in to is refused.
///
/// # Errors
///
/// [`concierge_protocol::FailureKind::GrantNeedsHigherAccess`] for a Grant
/// the Access level doesn't permit,
/// [`concierge_protocol::FailureKind::SandboxUnavailable`] for a level that
/// needs a sandbox this machine can't run,
/// [`concierge_protocol::FailureKind::InvalidRequest`] for a name that
/// can't be a model, and the store's failure otherwise.
pub(crate) async fn set(
    shared: &Shared,
    defaults: NewTaskDefaults,
) -> Result<NewTaskDefaults, Failure> {
    let grants = in_order(&defaults.grants);
    grants::access_with(defaults.access, &grants)?;
    shared.require_sandbox(defaults.access)?;
    let chosen = options::chosen_model(defaults.model.clone())?;
    let stored = NewTaskDefaults {
        grants,
        model: chosen.as_ref().map(|model| model.as_str().to_owned()),
        ..defaults
    };
    let account = match stored.account {
        Some(choice) => account::set(shared, choice).await?,
        None => Vec::new(),
    };
    let pairs = meta(&stored)
        .into_iter()
        .chain(model::meta(chosen.as_ref(), stored.thinking_level))
        .chain(account)
        .collect();
    // Held with the write, so a choice being remembered doesn't land after
    // it from a read made before it.
    let _writing = shared.defaults.lock().await;
    shared
        .store
        .append_with_meta(Vec::new(), pairs)
        .await
        .map_err(|error| internal(&error))?;
    shared.agents.set_settings(stored.agents);
    Ok(NewTaskDefaults {
        account: Some(account::default_account(shared).await?),
        ..stored
    })
}

/// Makes `choice` the Default Account of the daemon whose state is `shared` and
/// leaves every other default as it is stored, so a change another client made
/// meanwhile stays. Answers the defaults as they are stored afterwards.
///
/// # Errors
///
/// When `choice` names an Account this Machine isn't signed in to, or the store
/// fails.
pub(crate) async fn set_default_account(
    shared: &Shared,
    choice: AccountChoice,
) -> Result<NewTaskDefaults, Failure> {
    let pairs = account::set(shared, choice).await?;
    let _writing = shared.defaults.lock().await;
    shared
        .store
        .append_with_meta(Vec::new(), pairs)
        .await
        .map_err(|error| internal(&error))?;
    read(shared).await
}

/// The meta pairs that store the defaults that aren't about the model: the
/// Access level, Approval mode, Grants, the follow switch and the Harness.
fn meta(defaults: &NewTaskDefaults) -> Vec<(String, String)> {
    vec![
        (
            ACCESS_KEY.to_owned(),
            level_word(defaults.access).to_owned(),
        ),
        (
            APPROVAL_MODE_KEY.to_owned(),
            mode_word(defaults.approval_mode).to_owned(),
        ),
        (GRANTS_KEY.to_owned(), grants_words(&defaults.grants)),
        (
            FOLLOW_LAST_KEY.to_owned(),
            defaults.follow_last_choice.to_string(),
        ),
        (
            MUSE_CONTRIBUTOR_KEY.to_owned(),
            contributor_word(defaults.muse_contributor_mode).to_owned(),
        ),
        (
            AGENTS_KEY.to_owned(),
            serde_json::to_string(&defaults.agents).unwrap_or_default(),
        ),
        (
            HARNESS_KEY.to_owned(),
            defaults
                .harness
                .map(Harness::word)
                .unwrap_or_default()
                .to_owned(),
        ),
    ]
}

/// `grants` once each, in the order of [`Grant::ALL`].
fn in_order(grants: &[Grant]) -> Vec<Grant> {
    Grant::ALL
        .into_iter()
        .filter(|grant| grants.contains(grant))
        .collect()
}

/// The Grants of `grants` that `level` permits.
fn permitted(grants: Vec<Grant>, level: AccessLevel) -> Vec<Grant> {
    grants
        .into_iter()
        .filter(|grant| level.permits(*grant))
        .collect()
}

async fn stored_level(store: &StoreHandle) -> Result<AccessLevel, Failure> {
    Ok(recall(store, ACCESS_KEY, parse_level)
        .await?
        .unwrap_or(DEFAULT_ACCESS))
}

async fn stored_mode(store: &StoreHandle) -> Result<ApprovalMode, Failure> {
    Ok(recall(store, APPROVAL_MODE_KEY, parse_mode)
        .await?
        .unwrap_or(DEFAULT_APPROVAL_MODE))
}

async fn stored_grants(store: &StoreHandle) -> Result<Vec<Grant>, Failure> {
    Ok(recall(store, GRANTS_KEY, parse_grants)
        .await?
        .unwrap_or_default())
}

/// The stored default Harness, `None` for Claude Code or a word this
/// version doesn't know.
async fn stored_harness(store: &StoreHandle) -> Result<Option<Harness>, Failure> {
    Ok(recall(store, HARNESS_KEY, parse_harness)
        .await?
        .and_then(|Chosen(harness)| harness))
}

/// What a Muse Code Task started now does about Contributor mode. A stored
/// word this version can't read counts as off, so nothing is shared by
/// mistake.
///
/// # Errors
///
/// The store's failure.
pub(crate) async fn muse_contributor_mode(
    store: &StoreHandle,
) -> Result<MuseContributorMode, Failure> {
    let word = store
        .meta(MUSE_CONTRIBUTOR_KEY)
        .await
        .map_err(|error| internal(&error))?;
    Ok(match word.as_deref() {
        None | Some("as_in_muse") => MuseContributorMode::AsInMuse,
        Some(_) => MuseContributorMode::Off,
    })
}

/// How the agents in Tasks start other agents, as `store` has it: the
/// defaults when nothing was stored, or what was can't be read, which is
/// logged.
pub(crate) fn agent_settings(store: &StoreHandle) -> AgentSettings {
    let stored = match store.meta_now(AGENTS_KEY) {
        Ok(stored) => stored,
        Err(error) => {
            tracing::warn!(%error, "couldn't read how Tasks start agents; using the defaults");
            None
        }
    };
    stored
        .filter(|stored| !stored.is_empty())
        .and_then(|stored| {
            serde_json::from_str(&stored)
                .inspect_err(|error| {
                    tracing::warn!(%error, "how Tasks start agents was stored in a way this version can't read; using the defaults");
                })
                .ok()
        })
        .unwrap_or_default()
}

/// The word `mode` is stored as.
const fn contributor_word(mode: MuseContributorMode) -> &'static str {
    match mode {
        MuseContributorMode::AsInMuse => "as_in_muse",
        MuseContributorMode::Off => "off",
    }
}

async fn follows_last_choice(store: &StoreHandle) -> Result<bool, Failure> {
    Ok(recall(store, FOLLOW_LAST_KEY, parse_flag)
        .await?
        .unwrap_or(DEFAULT_FOLLOW_LAST))
}

/// The value stored under `key`, or `None` when there is none or it isn't
/// one this version can read.
async fn recall<T>(
    store: &StoreHandle,
    key: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<Option<T>, Failure> {
    let Some(word) = store.meta(key).await.map_err(|error| internal(&error))? else {
        return Ok(None);
    };
    let value = parse(&word);
    if value.is_none() {
        tracing::warn!(key, %word, "ignored a stored default this version can't read");
    }
    Ok(value)
}

const fn level_word(level: AccessLevel) -> &'static str {
    match level {
        AccessLevel::Sandboxed => "sandboxed",
        AccessLevel::FolderAccess => "folder_access",
        AccessLevel::HomeAccess => "home_access",
        AccessLevel::FullAccess => "full_access",
    }
}

fn parse_level(word: &str) -> Option<AccessLevel> {
    match word {
        "sandboxed" => Some(AccessLevel::Sandboxed),
        "folder_access" => Some(AccessLevel::FolderAccess),
        "home_access" => Some(AccessLevel::HomeAccess),
        "full_access" => Some(AccessLevel::FullAccess),
        _ => None,
    }
}

const fn mode_word(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => "ask",
        ApprovalMode::Auto => "auto",
        ApprovalMode::NeverAsk => "never_ask",
    }
}

fn parse_mode(word: &str) -> Option<ApprovalMode> {
    match word {
        "ask" => Some(ApprovalMode::Ask),
        "auto" => Some(ApprovalMode::Auto),
        "never_ask" => Some(ApprovalMode::NeverAsk),
        _ => None,
    }
}

const fn grant_word(grant: Grant) -> &'static str {
    match grant {
        Grant::BrowserControl => "browser_control",
        Grant::ComputerUse => "computer_use",
    }
}

fn parse_grant(word: &str) -> Option<Grant> {
    Grant::ALL
        .into_iter()
        .find(|grant| grant_word(*grant) == word)
}

fn grants_words(grants: &[Grant]) -> String {
    grants
        .iter()
        .map(|grant| grant_word(*grant))
        .collect::<Vec<_>>()
        .join(",")
}

/// The Grants a stored value names, `None` when any word is one this
/// version doesn't know. An empty value is no Grants.
fn parse_grants(words: &str) -> Option<Vec<Grant>> {
    let grants = words
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(parse_grant)
        .collect::<Option<Vec<_>>>()?;
    Some(in_order(&grants))
}

/// A stored choice that is readable: `None` inside for the one an empty
/// value stores.
#[derive(Debug, PartialEq, Eq)]
struct Chosen<T>(Option<T>);

/// The Harness `word` stores, an empty one Claude Code, or `None` for a
/// word this version doesn't know.
fn parse_harness(word: &str) -> Option<Chosen<Harness>> {
    if word.is_empty() {
        return Some(Chosen(None));
    }
    Harness::from_word(word).map(|harness| Chosen(Some(harness)))
}

fn parse_flag(word: &str) -> Option<bool> {
    match word {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode, Grant};

    use super::{
        Chosen, grants_words, level_word, mode_word, parse_flag, parse_grants, parse_harness,
        parse_level, parse_mode, permitted,
    };

    #[test]
    fn a_stored_harness_reads_back_and_the_empty_value_is_claude_code() {
        assert_eq!(
            parse_harness("codex"),
            Some(Chosen(Some(concierge_core::Harness::Codex)))
        );
        assert_eq!(
            parse_harness("pi"),
            Some(Chosen(Some(concierge_core::Harness::Pi)))
        );
        assert_eq!(parse_harness(""), Some(Chosen(None)));
        assert_eq!(parse_harness("vibe"), None);
    }

    #[test]
    fn a_ready_default_wins_over_any_other_harness() {
        use concierge_core::Harness::{ClaudeCode, Pi};
        assert_eq!(
            super::pick_harness(Some(Pi), &[ClaudeCode, Pi], &[ClaudeCode, Pi]),
            Pi
        );
    }

    #[test]
    fn a_default_that_isnt_ready_gives_way_to_the_first_ready_harness() {
        use concierge_core::Harness::{ClaudeCode, Codex, Pi};
        assert_eq!(
            super::pick_harness(Some(ClaudeCode), &[ClaudeCode, Codex], &[Codex]),
            Codex
        );
        assert_eq!(super::pick_harness(None, &[Codex, Pi], &[Pi, Codex]), Codex);
    }

    #[test]
    fn with_nothing_ready_the_default_or_the_first_installed_is_chosen() {
        use concierge_core::Harness::{ClaudeCode, Codex, Pi};
        assert_eq!(super::pick_harness(Some(Pi), &[Codex, Pi], &[]), Pi);
        assert_eq!(
            super::pick_harness(Some(ClaudeCode), &[Codex, Pi], &[]),
            Codex
        );
        assert_eq!(super::pick_harness(None, &[], &[]), ClaudeCode);
    }

    #[test]
    fn every_access_level_reads_back_as_written() {
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
            AccessLevel::FullAccess,
        ] {
            assert_eq!(parse_level(level_word(level)), Some(level));
        }
    }

    #[test]
    fn every_approval_mode_reads_back_as_written() {
        for mode in ApprovalMode::ALL {
            assert_eq!(parse_mode(mode_word(mode)), Some(mode));
        }
    }

    #[test]
    fn never_ask_is_stored_as_never_ask() {
        assert_eq!(mode_word(ApprovalMode::NeverAsk), "never_ask");
    }

    #[test]
    fn a_word_this_version_does_not_know_reads_as_nothing_stored() {
        assert_eq!(parse_level("everything"), None);
        assert_eq!(parse_mode("yolo"), None);
        assert_eq!(parse_flag("yes"), None);
    }

    #[test]
    fn grants_read_back_as_written() {
        for grants in [
            Vec::new(),
            vec![Grant::BrowserControl],
            vec![Grant::ComputerUse],
            vec![Grant::BrowserControl, Grant::ComputerUse],
        ] {
            assert_eq!(parse_grants(&grants_words(&grants)), Some(grants));
        }
    }

    #[test]
    fn grants_are_comma_separated_words_and_none_is_empty() {
        assert_eq!(
            grants_words(&[Grant::BrowserControl, Grant::ComputerUse]),
            "browser_control,computer_use"
        );
        assert_eq!(grants_words(&[]), "");
    }

    #[test]
    fn a_grant_word_this_version_does_not_know_spoils_the_whole_value() {
        assert_eq!(parse_grants("browser_control,teleport"), None);
    }

    #[test]
    fn stored_grants_are_read_once_each_in_order_and_tolerate_spaces() {
        assert_eq!(
            parse_grants("computer_use, browser_control,computer_use"),
            Some(vec![Grant::BrowserControl, Grant::ComputerUse])
        );
    }

    #[test]
    fn a_level_drops_the_grants_it_does_not_permit() {
        let both = vec![Grant::BrowserControl, Grant::ComputerUse];

        assert_eq!(permitted(both.clone(), AccessLevel::FullAccess), both);
        assert_eq!(
            permitted(both.clone(), AccessLevel::HomeAccess),
            [Grant::BrowserControl]
        );
        assert_eq!(permitted(both, AccessLevel::Sandboxed), Vec::<Grant>::new());
    }
}
