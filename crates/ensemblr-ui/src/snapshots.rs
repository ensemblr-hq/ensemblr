//! Offscreen rendering for snapshot tests, so every app renders its
//! snapshots the same way. Behind the `test-support` feature: GPUI's
//! headless app is test-support only.
//!
//! [`headless`] is the plain app Concierge's scenes open. [`shoot`] is the
//! deterministic runner Ensemblr's scenes go through (phase 7 §4.2): the
//! clock frozen at [`FROZEN_AT`], motion reduced, the simulated executor
//! alone running tasks, the window opened at its final size, and every
//! scene rendered twice, the two PNGs byte for byte the same, before it is
//! written and its sha256 recorded in the directory's `manifest.json`.

use std::path::Path;
use std::sync::Arc;

use gpui::{App, Entity, HeadlessAppContext, Pixels, Render, Size, Window};
use gpui_component::ThemeMode;

use crate::assets::Assets;
use crate::theme::{self, Look};
use crate::title_bar::Chrome;

/// The instant the clock is frozen at in [`shoot`]: a fixed moment of
/// 2026, so relative times read the same in every run.
pub const FROZEN_AT: u64 = 1_792_000_000_000;

/// The window sizes every view is rendered at (ADR 0116): the minimum,
/// 1280×800, 1440×900, 1920×1080 and 2560×1440, by the name a file takes.
pub const SIZES: [(&str, f32, f32); 5] = [
    ("min", 960., 600.),
    ("1280x800", 1280., 800.),
    ("1440x900", 1440., 900.),
    ("1920x1080", 1920., 1080.),
    ("2560x1440", 2560., 1440.),
];

/// One snapshot to take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot<'a> {
    /// The file's name, without `.png`: `<scene>-<size>-<mode>-<chrome>`.
    pub name: &'a str,
    /// The window's size.
    pub size: Size<Pixels>,
    /// Light or dark.
    pub mode: ThemeMode,
    /// Which platform's title band it draws; scenes take it from here,
    /// never from the headless window, which is always server-decorated.
    pub chrome: Chrome,
}

/// Renders `build`'s view as `shot` says, twice, each time in a fresh
/// deterministic app in `look`, and panics unless the two PNGs are byte
/// for byte the same. Then writes `<dir>/<name>.png`, records its sha256
/// in `<dir>/manifest.json`, and answers the hash, in hex.
///
/// # Panics
///
/// When the two renders differ, or the file can't be written: a snapshot
/// test fails then.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder A implements")]
pub fn shoot<V: Render + 'static>(
    dir: &Path,
    shot: &Shot<'_>,
    look: Look,
    build: impl Fn(&mut Window, &mut App) -> Entity<V>,
) -> String {
    let _ = (dir, shot, look, build);
    unimplemented!("phase 7, Builder A")
}

/// A headless app that draws as the app does: with the platform's text
/// system, the shared icons, and the fonts and themes [`theme::init`] sets
/// up. Its windows render on the GPU, offscreen.
#[must_use]
pub fn headless() -> HeadlessAppContext {
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(theme::init);
    cx
}
