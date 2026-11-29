//! How a `just ui-snapshots` process runs: which shots are its own, whether
//! each renders once or twice, and what failed, so one broken scene doesn't
//! stop the rest. Both apps' runners and [`super::shoot_with`] read it.
//!
//! - [`ONCE`] skips the second render that checks a shot is deterministic.
//! - [`JOBS`] makes [`fan_out`] run the whole run as that many processes of
//!   the same binary at once, each with its [`SHARD`], and merge them.
//! - [`ONLY`] renders only the shots (and Concierge's renderers) it names:
//!   the line a run with failures prints.
//! - [`LANGUAGE`] renders every shot in one language, into a folder of its
//!   own (ADR 0212).
//!
//! A panic in a shot is caught, logged with the shot's name and recorded;
//! [`finish`] lists the failures and panics, so the process exits non-zero.
//! Catching is safe here because every shot renders in a fresh headless app
//! that the unwind drops; a panic that escapes anyway (one while unwinding
//! aborts) kills only its shard, which [`fan_out`] reports by number.

use std::any::Any;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{env, fs, mem, thread};

/// `1` renders each shot once, without the determinism check's second
/// render.
pub const ONCE: &str = "UI_SNAPSHOTS_ONCE";

/// `i/n`: this process renders every n-th shot, starting at the i-th,
/// counted from 0, in the order the run reaches them. [`fan_out`] sets it.
pub const SHARD: &str = "UI_SNAPSHOTS_SHARD";

/// How many processes [`fan_out`] runs: a number, or `auto` for half the
/// cores.
pub const JOBS: &str = "UI_SNAPSHOTS_JOBS";

/// Comma-separated names: only these shots, and Concierge's renderers by
/// these names, render.
pub const ONLY: &str = "UI_SNAPSHOTS_ONLY";

/// A language's code (`de`, `zh-Hans`): every shot renders in it, into a
/// folder of its own. English when unset or unknown.
pub const LANGUAGE: &str = "UI_SNAPSHOTS_LANGUAGE";

/// The directory a shard writes what it did to, for [`fan_out`] to merge.
const RESULTS: &str = "UI_SNAPSHOTS_RESULTS";

/// One process's share of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shard {
    /// Which share, from 0.
    pub index: usize,
    /// How many shares.
    pub count: usize,
}

impl Shard {
    /// Reads `i/n`, with `i` below `n`.
    ///
    /// # Errors
    ///
    /// When `text` isn't that.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (index, count) = text
            .split_once('/')
            .ok_or_else(|| format!("{SHARD}={text}: expected i/n, as 0/4"))?;
        let number = |part: &str| {
            part.trim()
                .parse::<usize>()
                .map_err(|error| format!("{SHARD}={text}: {error}"))
        };
        let shard = Self {
            index: number(index)?,
            count: number(count)?,
        };
        if shard.index >= shard.count {
            return Err(format!("{SHARD}={text}: i must be below n"));
        }
        Ok(shard)
    }

    /// Whether the item at `position` in the run is this share's.
    #[must_use]
    pub fn takes(self, position: usize) -> bool {
        position % self.count == self.index
    }
}

/// What a shard hands [`fan_out`]: each directory's new files and hashes,
/// and the shots that failed, with why.
type Outcome = (
    BTreeMap<PathBuf, BTreeMap<String, String>>,
    Vec<(String, String)>,
);

/// What this process has done so far.
struct Record {
    /// How many shots the run has reached.
    next: usize,
    /// Each directory's manifest before this process wrote to it.
    before: BTreeMap<PathBuf, BTreeMap<String, String>>,
    /// The files written in each directory, with their hashes.
    shots: BTreeMap<PathBuf, BTreeMap<String, String>>,
    /// The shots that failed, with why.
    failed: Vec<(String, String)>,
}

static RECORD: Mutex<Record> = Mutex::new(Record {
    next: 0,
    before: BTreeMap::new(),
    shots: BTreeMap::new(),
    failed: Vec::new(),
});

fn record() -> MutexGuard<'static, Record> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether each shot renders once, without the determinism check.
#[must_use]
pub fn once() -> bool {
    env::var(ONCE).is_ok_and(|value| !value.is_empty() && value != "0")
}

/// This process's share, when it is one.
///
/// # Panics
///
/// When [`SHARD`] is set but isn't `i/n`.
#[must_use]
pub fn shard() -> Option<Shard> {
    let text = env::var(SHARD).ok().filter(|text| !text.is_empty())?;
    Some(Shard::parse(&text).unwrap_or_else(|error| panic!("{error}")))
}

/// Whether this process renders the item named `name` at `position` in the
/// run: [`ONLY`] lets it, and it is this shard's.
#[must_use]
pub fn wanted(position: usize, name: &str) -> bool {
    let only = env::var(ONLY).unwrap_or_default();
    (only.is_empty() || only.split(',').any(|pick| pick == name))
        && shard().is_none_or(|shard| shard.takes(position))
}

/// Counts the next shot and answers whether this process renders it.
pub(super) fn take(name: &str) -> bool {
    let position = {
        let mut record = record();
        record.next += 1;
        record.next - 1
    };
    wanted(position, name)
}

/// Records `file`, written into `dir` with `hash`, remembering the
/// manifest `dir` had before this process first wrote to it.
pub(super) fn rendered(dir: &Path, file: &str, hash: &str) {
    let mut record = record();
    record
        .before
        .entry(dir.to_owned())
        .or_insert_with(|| super::read_manifest(dir));
    record
        .shots
        .entry(dir.to_owned())
        .or_default()
        .insert(file.to_owned(), hash.to_owned());
}

/// Runs `work` for `name`. A panic in it is logged and recorded as a
/// failure, and the run carries on: `None` then.
pub fn attempt<R>(name: &str, work: impl FnOnce() -> R) -> Option<R> {
    panic::catch_unwind(AssertUnwindSafe(work))
        .map_err(|payload| fail(name, message(payload.as_ref())))
        .ok()
}

/// Records that `name` failed because of `error`, once, and logs it.
pub fn fail(name: &str, error: String) {
    eprintln!("ui-snapshots: {name} failed: {error}");
    let mut record = record();
    if !record.failed.iter().any(|(failed, _)| failed == name) {
        record.failed.push((name.to_owned(), error));
    }
}

/// A panic's message.
fn message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

/// Ends this process's run. Prints how many snapshots each directory got
/// and how many changed since the last run, then lists the failed shots.
/// A shard [`fan_out`] started hands all that to it instead.
///
/// # Panics
///
/// When a shot failed, after listing them, so the process exits non-zero;
/// when a shard can't hand its results over.
pub fn finish() {
    let record = mem::replace(
        &mut *record(),
        Record {
            next: 0,
            before: BTreeMap::new(),
            shots: BTreeMap::new(),
            failed: Vec::new(),
        },
    );
    match (shard(), env::var_os(RESULTS)) {
        (Some(shard), Some(results)) => {
            let outcome: Outcome = (record.shots, record.failed);
            let file = Path::new(&results).join(format!("shard-{}.json", shard.index));
            let written = serde_json::to_string(&outcome)
                .map_err(|error| error.to_string())
                .and_then(|text| fs::write(&file, text).map_err(|error| error.to_string()));
            if let Err(error) = written {
                panic!("couldn't hand {} its results: {error}", file.display());
            }
        }
        (shard, _) => {
            for (dir, files) in &record.shots {
                summarize(dir, record.before.get(dir), files);
            }
            if shard.is_some() {
                println!("A shard alone doesn't update manifest.json: run shards through {JOBS}.");
            }
            report(&record.failed);
        }
    }
}

/// Prints how many snapshots `dir` got, and how many differ from `before`.
fn summarize(
    dir: &Path,
    before: Option<&BTreeMap<String, String>>,
    files: &BTreeMap<String, String>,
) {
    let changed = files
        .iter()
        .filter(|(file, hash)| before.and_then(|before| before.get(*file)) != Some(*hash))
        .count();
    println!(
        "{} snapshots in {}; {changed} changed since the last run",
        files.len(),
        dir.display()
    );
}

/// Lists the failed shots and how to render only them again.
///
/// # Panics
///
/// When there are any.
fn report(failed: &[(String, String)]) {
    if failed.is_empty() {
        return;
    }
    eprintln!("\n{} snapshots failed:", failed.len());
    for (name, error) in failed {
        eprintln!("  {name}: {error}");
    }
    let names: Vec<&str> = failed.iter().map(|(name, _)| name.as_str()).collect();
    eprintln!("Render only these again with {ONLY}={}", names.join(","));
    panic!("{} snapshots failed", failed.len());
}

/// How many processes [`JOBS`] asks for, if any.
fn jobs() -> Option<usize> {
    let text = env::var(JOBS).ok().filter(|text| !text.is_empty())?;
    if text == "auto" {
        let cores = thread::available_parallelism().map_or(2, usize::from);
        return Some((cores / 2).max(1));
    }
    Some(
        text.parse()
            .unwrap_or_else(|error| panic!("{JOBS}={text}: {error}")),
    )
}

/// Runs this process's snapshot run as [`JOBS`] shards of the same binary
/// with the same arguments, all at once. Each gets its own `TMPDIR`, so the
/// fixture files scenes write there don't race. Then merges their files
/// into each directory's `manifest.json`, prints how many changed, and
/// lists every failed shot and any shard that died.
///
/// Answers `false`, having done nothing, when this process should render
/// itself: no [`JOBS`], one job, or it is a shard already.
///
/// # Panics
///
/// When a shot failed or a shard died, after reporting; when the shards
/// can't be started.
#[must_use]
pub fn fan_out() -> bool {
    let Some(jobs) = jobs().filter(|&jobs| jobs > 1 && shard().is_none()) else {
        return false;
    };
    let results = env::temp_dir().join(format!("ui-snapshots-{}", std::process::id()));
    let _ = fs::remove_dir_all(&results);
    let exe =
        env::current_exe().unwrap_or_else(|error| panic!("couldn't find this binary: {error}"));
    let args: Vec<_> = env::args_os().skip(1).collect();
    let children: Vec<_> = (0..jobs)
        .map(|index| {
            let tmp = results.join(format!("tmp-{index}"));
            fs::create_dir_all(&tmp)
                .unwrap_or_else(|error| panic!("couldn't make {}: {error}", tmp.display()));
            Command::new(&exe)
                .args(&args)
                .env(SHARD, format!("{index}/{jobs}"))
                .env(RESULTS, &results)
                .env("TMPDIR", &tmp)
                .spawn()
                .unwrap_or_else(|error| panic!("couldn't start shard {index}/{jobs}: {error}"))
        })
        .collect();
    println!("Rendering in {jobs} shards of {}", exe.display());
    let mut shots: BTreeMap<PathBuf, BTreeMap<String, String>> = BTreeMap::new();
    let mut failed = Vec::new();
    let mut died = Vec::new();
    for (index, mut child) in children.into_iter().enumerate() {
        let status = child
            .wait()
            .map_or_else(|error| error.to_string(), |s| s.to_string());
        let file = results.join(format!("shard-{index}.json"));
        let outcome = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Outcome>(&text).ok());
        let Some((dirs, shard_failed)) = outcome else {
            died.push(format!("shard {index}/{jobs} ({status})"));
            continue;
        };
        for (dir, files) in dirs {
            shots.entry(dir).or_default().extend(files);
        }
        failed.extend(shard_failed);
    }
    let _ = fs::remove_dir_all(&results);
    for (dir, files) in &shots {
        let before = super::read_manifest(dir);
        summarize(dir, Some(&before), files);
        let mut manifest = before;
        manifest.extend(
            files
                .iter()
                .map(|(file, hash)| (file.clone(), hash.clone())),
        );
        if let Err(error) = super::write_manifest(dir, &manifest) {
            panic!("couldn't write {}'s manifest: {error}", dir.display());
        }
    }
    if !died.is_empty() {
        eprintln!(
            "\nThese shards died before they finished, so their shots are missing: {}. \
             Rerun one alone with {SHARD}=i/n.",
            died.join(", ")
        );
    }
    report(&failed);
    assert!(died.is_empty(), "{} shards died", died.len());
    true
}

/// Puts [`LANGUAGE`]'s language on screen for the whole run.
///
/// Returns it when it isn't English, so the app writes the run into a
/// folder of that language's own and leaves the English shots be.
#[must_use]
pub fn language() -> Option<ensemblr_lang::Language> {
    let language = env::var(LANGUAGE)
        .ok()
        .and_then(|code| ensemblr_lang::Language::from_code(&code))?;
    ensemblr_lang::set(language);
    (language != ensemblr_lang::Language::English).then_some(language)
}

#[cfg(test)]
mod tests {
    use super::Shard;

    #[test]
    fn a_shard_reads_i_of_n_and_takes_every_nth_item() {
        let shard = Shard::parse("1/3").unwrap();
        assert_eq!(shard, Shard { index: 1, count: 3 });
        let taken: Vec<usize> = (0..8).filter(|&position| shard.takes(position)).collect();
        assert_eq!(taken, [1, 4, 7]);
    }

    #[test]
    fn a_shard_outside_its_count_or_not_i_of_n_is_refused() {
        assert!(Shard::parse("3/3").is_err());
        assert!(Shard::parse("2").is_err());
        assert!(Shard::parse("a/2").is_err());
        assert!(Shard::parse("0/0").is_err());
    }

    #[test]
    fn every_position_belongs_to_exactly_one_shard() {
        for count in 1..6 {
            for position in 0..20 {
                let owners = (0..count)
                    .filter(|&index| Shard { index, count }.takes(position))
                    .count();
                assert_eq!(owners, 1);
            }
        }
    }
}
