//! What the app says about automations on its own: one that can't run, starts
//! to fail or is ready to turn on. Each is said once per change, never per run
//! (ADR 0317). Plain data; no GPUI, no I/O.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::{PickupNotice, RunOutcome};
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use serde::{Deserialize, Serialize};

use super::overview::{Repository, Standing, Watched};
use super::status::{Away, Cause, Hold};

/// How long "can't run" has to hold before it is said.
const CANT_RUN_HELD_MS: i64 = 5 * 60_000;

/// The told kind of a failure.
const FAILING: &str = "failing";

/// The told kind of two runs in a row that failed since Git couldn't fetch.
const FETCH_FAILED: &str = "fetch-failed";

/// What the id of a run that couldn't fetch follows in what is remembered. One
/// alone isn't said: a Machine that wakes has no network yet.
const FETCH_FAILED_ONCE: &str = "fetch-failed-once:";

/// A Project one Environment has said what it declares of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heard {
    pub(crate) env: EnvironmentId,
    pub(crate) project: ProjectId,
    /// Its `origin`, normalised, which names its repository; `None` for a
    /// clone with none.
    pub(crate) key: Option<String>,
    /// The automations it declares; `None` when its list wasn't or couldn't be
    /// read, which says nothing of what it declares.
    pub(crate) names: Option<Vec<AutomationName>>,
}

impl Heard {
    /// What names this clone in what is remembered.
    fn clone_key(&self) -> String {
        key(self.env, self.project)
    }

    /// What names its repository: its `origin`, else the clone.
    fn repository(&self) -> String {
        self.key.clone().unwrap_or_else(|| self.clone_key())
    }
}

/// What one notice says of an automation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    CantRun(Cause),
    /// Git couldn't fetch, so nothing of the repository runs.
    FetchFailed,
    Failing,
    Ready,
}

/// One thing to say, and the page it opens.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Notice {
    /// The Environment and Project whose page it opens; `None` for You →
    /// Automations, when it is of more than one repository.
    pub(crate) at: Option<(EnvironmentId, ProjectId)>,
    /// The first automation it is of.
    pub(crate) name: AutomationName,
    /// How many automations it is of.
    pub(crate) count: usize,
    /// The first one's repository.
    pub(crate) repository: String,
    /// The Environment that would run it.
    pub(crate) runner: EnvironmentId,
    pub(crate) kind: Kind,
}

/// Whose the cause of a notice is, which is what the notice is said once for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Machine,
    Repository,
    Automation,
}

impl Kind {
    /// Whose its cause is:
    ///
    /// * **the Machine's**: no Machine chosen, one that is away or outdated, a
    ///   sign-in, a missing tool, a Machine it isn't let in by and work whose
    ///   issues can't be told;
    /// * **the repository's**: no issues linked, links that take nothing, a
    ///   remote that can't be read or fetched, no clone there, issues shared
    ///   with another repository, a run that failed and a merged automation;
    /// * **the automation's**, with a fix for each: what it runs or takes
    ///   changed since it was turned on, or its status isn't there.
    const fn owner(&self) -> Owner {
        match self {
            Self::CantRun(
                Cause::Changed { .. }
                | Cause::LinksChanged
                | Cause::RepositoryChanged(_)
                | Cause::UnknownMarker { .. },
            ) => Owner::Automation,
            Self::CantRun(
                Cause::NoSource
                | Cause::Links(_)
                | Cause::Away {
                    why: Away::NotCloned,
                    ..
                }
                | Cause::Held(Hold::RepositoryUnreadable { .. } | Hold::SharedIssues { .. }),
            )
            | Self::FetchFailed
            | Self::Failing
            | Self::Ready => Owner::Repository,
            Self::CantRun(_) => Owner::Machine,
        }
    }
}

impl Notice {
    /// Whether `other` says the same of the same owner, so one notice does for
    /// both.
    fn joins(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.runner == other.runner
            && match self.kind.owner() {
                Owner::Machine => true,
                Owner::Repository => self.at == other.at,
                Owner::Automation => false,
            }
    }
}

/// What is remembered across restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Saved {
    /// By repository, then clone: the names the clone declares that can no
    /// longer be announced as ready.
    known: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    /// By clone, then name: the kinds of notice it has had since it last
    /// worked.
    told: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
}

impl Saved {
    /// Forgets the clones an Environment of `heard` no longer lists under their
    /// repository.
    fn forget_gone(&mut self, heard: &[Heard]) {
        let listed: BTreeMap<String, String> = heard
            .iter()
            .map(|one| (one.clone_key(), one.repository()))
            .collect();
        let answered: BTreeSet<String> = heard.iter().map(|one| one.env.to_string()).collect();
        let silent = |clone: &str| {
            clone
                .split_once('/')
                .is_none_or(|(env, _)| !answered.contains(env))
        };
        self.known.retain(|repository, clones| {
            clones.retain(|clone, _| silent(clone) || listed.get(clone) == Some(repository));
            !clones.is_empty()
        });
        self.told
            .retain(|clone, _| silent(clone) || listed.contains_key(clone));
    }

    /// Records each clone in `heard` that is new with all it declares, and
    /// forgets the clones that are gone and the names a list no longer declares
    /// and none of `repositories` shows for the clone.
    fn hear(&mut self, heard: &[Heard], repositories: &[Repository]) {
        self.forget_gone(heard);
        for one in heard {
            let Some(names) = &one.names else {
                continue;
            };
            let names: BTreeSet<String> = names.iter().map(ToString::to_string).collect();
            let clone = one.clone_key();
            let clones = self.known.entry(one.repository()).or_default();
            let Some(known) = clones.get_mut(&clone) else {
                clones.insert(clone, names);
                continue;
            };
            known.retain(|name| names.contains(name));
            let shown: BTreeSet<String> = repositories
                .iter()
                .filter(|line| (line.env, line.project) == (one.env, one.project))
                .flat_map(|line| &line.automations)
                .map(|watched| watched.name.to_string())
                .collect();
            if let Some(told) = self.told.get_mut(&clone) {
                told.retain(|name, _| names.contains(name) || shown.contains(name));
            }
        }
    }

    /// Whether `kind` was said of `name` on `clone`.
    fn was_told(&self, clone: &str, name: &str, kind: &str) -> bool {
        self.told
            .get(clone)
            .and_then(|names| names.get(name))
            .is_some_and(|told| told.contains(kind))
    }

    /// The notices that were said of some automation of `repositories` and
    /// still hold: of what one can't run for, and of fetches that failed. A
    /// failed run is another one's alone.
    fn standing(&self, repositories: &[Repository]) -> Vec<Notice> {
        repositories
            .iter()
            .flat_map(|line| line.automations.iter().map(move |watched| (line, watched)))
            .filter_map(|(line, watched)| {
                let (clone, name) = (key(line.env, line.project), watched.name.to_string());
                let kind = kind_of(watched).filter(|kind| *kind != Kind::Failing)?;
                self.was_told(&clone, &name, &told_as(&kind))
                    .then(|| notice(line, watched, kind))
            })
            .collect()
    }

    /// Takes in how `watched` of `clone` stands at `now`, having been unable to
    /// run since `since`. Returns what to say of it, and since when it waits to
    /// be said to be unable to run. With `elsewhere`, a notice that does for
    /// this one too was said of another automation, and it is only noted.
    fn take_in(
        &mut self,
        clone: &str,
        watched: &Watched,
        elsewhere: bool,
        since: Option<i64>,
        now: i64,
    ) -> (Option<Kind>, Option<i64>) {
        let name = watched.name.to_string();
        match watched.standing {
            Standing::Working => {
                if let Some(told) = self.told.get_mut(clone) {
                    told.remove(&name);
                }
                (None, None)
            }
            Standing::Failing | Standing::CantRun => {
                let Some(kind) = kind_of(watched) else {
                    return (None, None);
                };
                let (told, since) = (told_as(&kind), since.unwrap_or(now));
                let again = self.failed_again(clone, &name, watched);
                if !again || self.was_told(clone, &name, &told) {
                    return (None, None);
                }
                if matches!(kind, Kind::CantRun(_)) && now - since < CANT_RUN_HELD_MS {
                    return (None, Some(since));
                }
                self.tell(clone, &name, &told);
                ((!elsewhere).then_some(kind), None)
            }
            Standing::Off | Standing::Unheard => (None, None),
        }
    }

    /// Keeps the last failed run of `watched`, called `name` on `clone`, when it
    /// couldn't fetch, and forgets the one before. It runs for every failed run,
    /// one that isn't said too, so that the count in a row stays true. Returns
    /// `false` for the first run in a row that couldn't fetch.
    fn failed_again(&mut self, clone: &str, name: &str, watched: &Watched) -> bool {
        let Cause::Failed { run: Some(run), .. } = &watched.cause else {
            return true;
        };
        let this = format!("{FETCH_FAILED_ONCE}{}", run.0);
        let mut before = false;
        if let Some(told) = self.told.get_mut(clone).and_then(|told| told.get_mut(name)) {
            before = told
                .iter()
                .any(|kind| kind.starts_with(FETCH_FAILED_ONCE) && *kind != this);
            told.retain(|kind| !kind.starts_with(FETCH_FAILED_ONCE));
        }
        if run.1 != RunOutcome::FetchFailed {
            return true;
        }
        self.tell(clone, name, &this);
        before
    }

    /// Notes that `kind` was said of `name` on `clone`.
    fn tell(&mut self, clone: &str, name: &str, kind: &str) {
        self.told
            .entry(clone.to_owned())
            .or_default()
            .entry(name.to_owned())
            .or_default()
            .insert(kind.to_owned());
    }

    /// Whether `watched` of `repository`, declared by the `declaring` clones,
    /// is announced as ready: no clone had its name. Once announced, or seen
    /// running, failing or unable to, each of them has it.
    fn announces(&mut self, repository: &str, declaring: &[String], watched: &Watched) -> bool {
        let name = watched.name.to_string();
        let Some(clones) = self.known.get_mut(repository) else {
            return false;
        };
        let new = !clones.values().any(|names| names.contains(&name));
        let ready = watched.ready && new && !declaring.is_empty();
        if ready || !matches!(watched.standing, Standing::Off | Standing::Unheard) {
            for clone in declaring {
                if let Some(names) = clones.get_mut(clone) {
                    names.insert(name.clone());
                }
            }
        }
        ready
    }
}

/// What was said already, and the waits under way, which aren't kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct NoticeState {
    #[serde(flatten)]
    saved: Saved,
    /// Since when each automation couldn't run, by clone and name.
    #[serde(skip)]
    since: BTreeMap<(String, String), i64>,
}

impl NoticeState {
    /// The part that is kept across restarts.
    pub(crate) const fn saved(&self) -> &Saved {
        &self.saved
    }

    /// Takes in what is `heard` and how the `repositories` stand at `now`,
    /// milliseconds since the Unix epoch, and returns what to say now.
    ///
    /// A clone is recorded silently the first time it is heard, so what it
    /// already declares is never announced as ready.
    pub(crate) fn observe(
        &mut self,
        heard: &[Heard],
        repositories: &[Repository],
        now: i64,
    ) -> Vec<Notice> {
        self.saved.hear(heard, repositories);
        let standing = self.saved.standing(repositories);
        let mut waiting = BTreeMap::new();
        let mut said = Vec::new();
        for line in repositories {
            let clone = key(line.env, line.project);
            let repository = line.key.clone().unwrap_or_else(|| clone.clone());
            let known = self.saved.known.get(&repository);
            if !known.is_some_and(|clones| clones.contains_key(&clone)) {
                continue;
            }
            for watched in &line.automations {
                let wait = (clone.clone(), watched.name.to_string());
                let held = self.since.get(&wait).copied();
                let elsewhere = kind_of(watched).is_some_and(|kind| {
                    let new = notice(line, watched, kind);
                    standing.iter().any(|said| said.joins(&new))
                });
                let (kind, held) = self.saved.take_in(&clone, watched, elsewhere, held, now);
                if let Some(held) = held {
                    waiting.insert(wait, held);
                }
                let declaring = declaring(heard, &repository, watched.name);
                let ready = self.saved.announces(&repository, &declaring, watched);
                if let Some(kind) = ready.then_some(Kind::Ready).or(kind) {
                    said.push(notice(line, watched, kind));
                }
            }
        }
        self.since = waiting;
        joined(said)
    }

    /// When the earliest wait ends, milliseconds since the Unix epoch; `None`
    /// with nothing waiting.
    pub(crate) fn wakes_at(&self) -> Option<i64> {
        self.since
            .values()
            .min()
            .map(|since| since + CANT_RUN_HELD_MS)
    }
}

/// The notice of `kind` about `watched` of `line` alone.
fn notice(line: &Repository, watched: &Watched, kind: Kind) -> Notice {
    Notice {
        at: Some((line.env, line.project)),
        name: watched.name,
        count: 1,
        repository: line.name.clone(),
        runner: line.runner,
        kind,
    }
}

/// What a notice of how `watched` stands would say; `None` while nothing is
/// wrong with it, and while a run after a failed one hasn't ended.
fn kind_of(watched: &Watched) -> Option<Kind> {
    match (watched.standing, &watched.cause) {
        (Standing::CantRun, cause) => Some(Kind::CantRun(cause.clone())),
        (Standing::Failing, Cause::Failed { run, .. }) => match run.map(|(_, outcome)| outcome)? {
            RunOutcome::FetchFailed => Some(Kind::FetchFailed),
            RunOutcome::Failed | RunOutcome::TimedOut => Some(Kind::Failing),
            _ => None,
        },
        (Standing::Failing, _) => Some(Kind::Failing),
        (Standing::Working | Standing::Off | Standing::Unheard, _) => None,
    }
}

/// What names `kind` in what is remembered.
fn told_as(kind: &Kind) -> String {
    match kind {
        Kind::CantRun(cause) => cause_id(cause),
        Kind::FetchFailed => FETCH_FAILED.to_owned(),
        Kind::Failing => FAILING.to_owned(),
        Kind::Ready => "ready".to_owned(),
    }
}

/// The clones in `heard` of `repository` that declare `name`.
fn declaring(heard: &[Heard], repository: &str, name: AutomationName) -> Vec<String> {
    heard
        .iter()
        .filter(|one| one.repository() == repository)
        .filter(|one| {
            one.names
                .as_ref()
                .is_some_and(|names| names.contains(&name))
        })
        .map(Heard::clone_key)
        .collect()
}

/// `said` with those that say the same made into one notice each, which opens
/// a repository's page only while all of them are on that page.
fn joined(said: Vec<Notice>) -> Vec<Notice> {
    let mut joined: Vec<Notice> = Vec::new();
    for one in said {
        match joined.iter_mut().find(|held| held.joins(&one)) {
            Some(held) => {
                held.count += 1;
                held.at = held.at.filter(|at| Some(*at) == one.at);
            }
            None => joined.push(one),
        }
    }
    joined
}

/// The key of `project` on `env` in what is remembered.
fn key(env: EnvironmentId, project: ProjectId) -> String {
    format!("{env}/{project}")
}

/// What names `cause` in what is remembered, with its tracker or the kind of
/// its hold. It stays the same between releases, so a remembered "can't run"
/// still matches. Only the causes that stop an automation have one of their
/// own. A missing clone has one apart from a Machine that is away: it is the
/// repository's cause, so having been told of the one says nothing of the
/// other.
fn cause_id(cause: &Cause) -> String {
    let word = match cause {
        Cause::SignedOut { tracker, .. } => return format!("signed-out:{}", tracker.name()),
        Cause::CliMissing { tracker, .. } => return format!("cli-missing:{}", tracker.name()),
        Cause::Changed { .. } => "changed",
        Cause::LinksChanged => "links-changed",
        Cause::RepositoryChanged(_) => "repository-changed",
        Cause::Away {
            why: Away::NotCloned,
            ..
        } => "not-cloned",
        Cause::Away { .. } => "away",
        Cause::Held(Hold::RepositoryUnreadable { .. }) => "repository-unreadable",
        Cause::Held(Hold::UnknownWork { .. }) => "unknown-work",
        Cause::Held(Hold::TurnedAway { .. }) => "turned-away",
        Cause::Held(Hold::SharedIssues { .. }) => "shared-issues",
        Cause::NoSource => "no-source",
        Cause::Links(
            PickupNotice::LinksUnreadable { tracker }
            | PickupNotice::Ambiguous { tracker, .. }
            | PickupNotice::UnknownLink { tracker, .. },
        ) => return format!("links:{}", tracker.name()),
        Cause::UnknownMarker { .. } => "unknown-marker",
        _ => "other",
    };
    word.to_owned()
}

#[cfg(test)]
mod tests;
