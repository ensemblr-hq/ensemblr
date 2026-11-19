//! Code in answers, highlighted off the UI thread, for both apps (Ensemblr
//! phase 8; ADR 0108's plan §3.4; Concierge's climb ledger 42.2): a
//! `Global` LRU of highlights by language, code and theme, filled by a
//! worker on the background executor with gpui-component's tree-sitter
//! highlighter, behind `TextViewDefaults::with_code_block_highlighter`,
//! which answers from the cache and queues a miss. [`theme::init_with`]
//! installs it, and it installs itself again after every theme change.
//! Which languages colour is the `code-grammars` feature's; without it only
//! Markdown and JSON do. With it, [`HighlightCache::install`] also registers
//! the grammars gpui-component doesn't bundle (Nix, Vue, Haskell and the
//! rest), mends the queries it leaves short (TSX, C++, Swift) and registers
//! the other names a language goes by (`jsx`, `golang`), for every
//! highlighter in the process: answers' code blocks and Ensemblr's diffs and
//! previews. A code block's language is looked up in lower case, so
//! ```` ```Dockerfile ```` colours too.
//!
//! Every colour comes from the theme's code highlight, lifted where it
//! must be to 4.5:1 on the code block's surface ([`readable`]): in Ensemblr
//! the code theme's own editor background, then the theme's `muted`, which
//! tool details stay on; in Concierge `muted` alone. A code theme drawn for
//! its own editor background may be too faint on the answer's.
//!
//! A code block keeps the highlights it got while the installed highlighter
//! is the same `Arc` (gpui-base's `CodeBlock::highlighted_styles`), so a
//! miss shows the block plain until a fill, and every fill installs the
//! highlighter again, as a new `Arc`, for the blocks on screen to ask again
//! and find theirs. Installing it also tells this global's observers, so a
//! cached view showing code draws again. The first time a block shows it
//! is plain for a frame; tree-sitter never runs on the UI thread.
//!
//! [`theme::init_with`]: crate::theme::init_with

#[cfg(feature = "code-grammars")]
mod grammars;
mod readable;

pub use readable::readable;

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gpui::base::TextViewDefaults;
use gpui::base::text::CodeBlock;
use gpui::{
    App, AppContext as _, BorrowAppContext as _, Global, HighlightStyle, Hsla, SharedString,
    Subscription, Task,
};
use gpui_component::Rope;
use gpui_component::Theme;
use gpui_component::highlighter::{HighlightTheme, SyntaxHighlighter};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

/// The most highlighted blocks kept.
pub const CAPACITY: usize = 512;

/// One block's highlights.
type Styles = Arc<[(Range<usize>, HighlightStyle)]>;

/// A block to highlight.
struct Job {
    key: u64,
    lang: SharedString,
    code: SharedString,
    theme: Arc<HighlightTheme>,
    /// What every colour must read on: the code surface (the theme's `muted`
    /// where Appearance set none), then the theme's `muted`, which tool
    /// details stay on.
    surfaces: [Hsla; 2],
}

/// What the highlighter, the worker and the app share.
struct Shared {
    /// By [`key`]: the highlights and when they were last asked for.
    styles: Mutex<HashMap<u64, (Styles, u64)>>,
    /// Blocks queued and not yet filled.
    queued: Mutex<HashSet<u64>>,
    jobs: UnboundedSender<Job>,
    clock: AtomicU64,
    /// Bumped at each theme change: highlights depend on the theme.
    theme: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
    /// Blocks the worker highlighted.
    highlighted: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// The highlights of `key`, if they were filled.
    fn hit(&self, key: u64) -> Option<Styles> {
        let tick = self.clock.fetch_add(1, Ordering::Relaxed);
        let mut styles = lock(&self.styles);
        let (found, used) = styles.get_mut(&key)?;
        *used = tick;
        Some(Arc::clone(found))
    }

    /// Queues `job`, unless it is queued.
    fn queue(&self, job: Job) {
        if lock(&self.queued).insert(job.key) {
            let _gone = self.jobs.send(job);
        }
    }

    /// Keeps `styles` for `key`; the block asked for longest ago goes past
    /// [`CAPACITY`].
    fn fill(&self, key: u64, styles: Styles) {
        let tick = self.clock.fetch_add(1, Ordering::Relaxed);
        let mut kept = lock(&self.styles);
        kept.insert(key, (styles, tick));
        if kept.len() > CAPACITY
            && let Some(oldest) = kept
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(key, _)| *key)
        {
            kept.remove(&oldest);
        }
        drop(kept);
        lock(&self.queued).remove(&key);
    }
}

/// The highlight cache and its worker.
pub struct HighlightCache {
    shared: Arc<Shared>,
    _worker: Task<()>,
    _filled: Task<()>,
    _theme: Subscription,
}

impl Global for HighlightCache {}

impl std::fmt::Debug for HighlightCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HighlightCache").finish_non_exhaustive()
    }
}

/// What the cache counted, for the tests.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Counts {
    /// Blocks found highlighted.
    hits: u64,
    /// Blocks shown plain and queued.
    misses: u64,
    /// Blocks the worker highlighted.
    highlighted: u64,
}

impl HighlightCache {
    /// Installs the cache, its worker and its highlighter, once.
    pub fn install(cx: &mut App) {
        if cx.has_global::<Self>() {
            return;
        }
        let (jobs, queue) = mpsc::unbounded_channel();
        let (filled_tx, filled) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            styles: Mutex::default(),
            queued: Mutex::default(),
            jobs,
            clock: AtomicU64::new(0),
            theme: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            highlighted: AtomicU64::new(0),
        });
        let worker = cx.background_spawn(work(Arc::clone(&shared), queue, filled_tx));
        let filled = cx.spawn(async move |cx| refill(filled, cx).await);
        let theme = cx.observe_global::<Theme>(Self::theme_changed);
        cx.set_global(Self {
            shared,
            _worker: worker,
            _filled: filled,
            _theme: theme,
        });
        register_grammars();
        Self::reinstall(cx);
    }

    /// What it counted.
    #[cfg(test)]
    fn counts(cx: &App) -> Counts {
        let shared = &cx.global::<Self>().shared;
        Counts {
            hits: shared.hits.load(Ordering::Relaxed),
            misses: shared.misses.load(Ordering::Relaxed),
            highlighted: shared.highlighted.load(Ordering::Relaxed),
        }
    }

    /// Forgets every highlight, for a bench's cold opens.
    pub fn forget(cx: &mut App) {
        if let Some(cache) = cx.try_global::<Self>() {
            lock(&cache.shared.styles).clear();
        }
    }

    /// The theme changed, which installed gpui-component's highlighter:
    /// highlights are made again in its colours, by this one.
    fn theme_changed(cx: &mut App) {
        if let Some(cache) = cx.try_global::<Self>() {
            cache.shared.theme.fetch_add(1, Ordering::Relaxed);
            Self::reinstall(cx);
        }
    }

    /// Installs a new highlighter over the current defaults, so every code
    /// block asks again, and tells the observers.
    fn reinstall(cx: &mut App) {
        let Some(shared) = cx
            .try_global::<Self>()
            .map(|cache| Arc::clone(&cache.shared))
        else {
            return;
        };
        let (theme, muted) = cx.try_global::<Theme>().map_or_else(
            || (HighlightTheme::default_light(), gpui::white()),
            |theme| (Arc::clone(&theme.highlight_theme), theme.muted),
        );
        // Written here, on every theme edit, for the Markdown styles to read.
        let surface = crate::theme::code_surface(cx);
        crate::theme::set_code_surface(surface);
        let surfaces = [surface.map_or(muted, |(background, _)| background), muted];
        let generation = shared.theme.load(Ordering::Relaxed);
        TextViewDefaults::global(cx)
            .with_code_block_highlighter(move |block: &CodeBlock| {
                highlights(&shared, (&theme, surfaces), generation, block)
            })
            .install(cx);
        cx.update_global::<Self, _>(|_, _| {});
    }
}

/// Registers the grammars gpui-component doesn't bundle, the queries it
/// leaves short and the other names languages go by with its language
/// registry (`grammars`), once per process. [`HighlightCache::install`]
/// calls it; a test that highlights without the cache calls it itself.
#[cfg(feature = "code-grammars")]
pub fn register_grammars() {
    grammars::register();
}

/// Without `code-grammars` there is nothing to register.
#[cfg(not(feature = "code-grammars"))]
pub fn register_grammars() {}

/// What the installed highlighter answers for `block`: its highlights when
/// the cache has them; otherwise nothing, and the block is queued.
fn highlights(
    shared: &Shared,
    (theme, surfaces): (&Arc<HighlightTheme>, [Hsla; 2]),
    generation: u64,
    block: &CodeBlock,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let Some(lang) = block.lang() else {
        return Vec::new();
    };
    // Every registered name is lower case.
    let lang: SharedString = lang.to_ascii_lowercase().into();
    let code = block.code();
    let key = key(&lang, &code, generation);
    if let Some(styles) = shared.hit(key) {
        shared.hits.fetch_add(1, Ordering::Relaxed);
        return styles.to_vec();
    }
    shared.misses.fetch_add(1, Ordering::Relaxed);
    shared.queue(Job {
        key,
        lang,
        code,
        theme: Arc::clone(theme),
        surfaces,
    });
    Vec::new()
}

/// The key a block's highlights are kept by.
fn key(lang: &str, code: &str, generation: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (lang, code, generation).hash(&mut hasher);
    hasher.finish()
}

/// The worker: highlights each queued block and says it did.
async fn work(shared: Arc<Shared>, mut queue: UnboundedReceiver<Job>, filled: UnboundedSender<()>) {
    while let Some(first) = queue.recv().await {
        let mut jobs = vec![first];
        while let Ok(job) = queue.try_recv() {
            jobs.push(job);
        }
        for job in latest(jobs, &shared) {
            let mut highlighter = SyntaxHighlighter::new(&job.lang);
            let rope = Rope::from_str(&job.code);
            highlighter.update(None, &rope, None);
            let styles: Styles = highlighter
                .styles(&(0..job.code.len()), job.theme.as_ref())
                .into_iter()
                .map(|(range, style)| (range, lifted(style, job.surfaces)))
                .collect();
            shared.fill(job.key, styles);
            shared.highlighted.fetch_add(1, Ordering::Relaxed);
            if filled.send(()).is_err() {
                return;
            }
        }
    }
}

/// `style` lifted to read on each of `surfaces` in turn.
fn lifted(style: HighlightStyle, [first, second]: [Hsla; 2]) -> HighlightStyle {
    readable::on(readable::on(style, first), second)
}

/// The queued jobs worth running, in order. A streaming block asks again
/// with longer code at every delta, so a job whose code a later job in the
/// same language goes on from is a version already gone: it is skipped and
/// leaves `queued`, and a block still showing it queues it again.
fn latest(jobs: Vec<Job>, shared: &Shared) -> Vec<Job> {
    let mut kept: Vec<Job> = Vec::with_capacity(jobs.len());
    for job in jobs {
        let (stale, live): (Vec<Job>, Vec<Job>) = kept.into_iter().partition(|earlier| {
            earlier.lang == job.lang && job.code.starts_with(earlier.code.as_str())
        });
        let mut queued = lock(&shared.queued);
        for earlier in &stale {
            queued.remove(&earlier.key);
        }
        drop(queued);
        kept = live;
        kept.push(job);
    }
    kept
}

/// Installs the highlighter again after fills, once for all those that
/// landed together.
async fn refill(mut filled: UnboundedReceiver<()>, cx: &mut gpui::AsyncApp) {
    while filled.recv().await.is_some() {
        while filled.try_recv().is_ok() {}
        cx.update(|cx| {
            HighlightCache::reinstall(cx);
            wake_windows(cx);
        });
    }
}

/// Asks every window for a frame by notifying its root view, which draws
/// again only the views that read the reinstalled highlighter. Never
/// `refresh_windows`: under gpui-fast that rebuilds every view of every
/// window, cached or not, for a single fill.
fn wake_windows(cx: &mut App) {
    for window in cx.windows() {
        let _closed = window.update(cx, |root, _, cx| cx.notify(root.entity_id()));
    }
}

#[cfg(test)]
mod tests;
