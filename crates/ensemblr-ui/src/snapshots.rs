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

pub mod states_sheet;
pub mod tables;

/// Skips the second render, splits a run across processes and keeps going
/// past a shot that fails.
pub mod runner;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use gpui::base::Root;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Entity, HeadlessAppContext, Pixels, PlatformTextSystem,
    Render, Size, Window,
};
use gpui_component::{Theme, ThemeMode};
use sha2::{Digest as _, Sha256};

use crate::assets::Assets;
use crate::clock;
use crate::theme::{self, Look};
use crate::title_bar::Chrome;

/// Where [`shoot`] records each file's sha256, in the snapshots'
/// directory.
pub const MANIFEST: &str = "manifest.json";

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
/// deterministic app in `look`, and fails the shot unless the two PNGs are
/// byte for byte the same. Then writes `<dir>/<name>.png`, records its
/// sha256 in `<dir>/manifest.json`, and answers the hash, in hex.
///
/// [`runner`] changes that: once only under its `ONCE`; nothing, and an
/// empty hash, for a shot another shard or its `ONLY` leaves out; in a
/// shard, the manifest left to the process that started it. A shot that
/// fails, here or in `build`, is recorded for [`runner::finish`] and
/// answers an empty hash.
pub fn shoot<V: Render + 'static>(
    dir: &Path,
    shot: &Shot<'_>,
    look: Look,
    build: impl Fn(&mut Window, &mut App) -> Entity<V>,
) -> String {
    shoot_with(dir, shot, look, build, |_, _| {})
}

/// [`shoot`], with `act` run on the window once it has drawn, before the
/// shot: to move the pointer onto what shows only under it.
pub fn shoot_with<V: Render + 'static>(
    dir: &Path,
    shot: &Shot<'_>,
    look: Look,
    build: impl Fn(&mut Window, &mut App) -> Entity<V>,
    act: impl Fn(&mut HeadlessAppContext, AnyWindowHandle),
) -> String {
    if !runner::take(shot.name) {
        return String::new();
    }
    runner::attempt(shot.name, || shoot_now(dir, shot, look, &build, &act)).unwrap_or_default()
}

/// [`shoot_with`]'s shot, which panics when it fails.
fn shoot_now<V: Render + 'static>(
    dir: &Path,
    shot: &Shot<'_>,
    look: Look,
    build: &impl Fn(&mut Window, &mut App) -> Entity<V>,
    act: &impl Fn(&mut HeadlessAppContext, AnyWindowHandle),
) -> String {
    let png = render(shot, look, build, act);
    if !runner::once() {
        let again = render(shot, look, build, act);
        assert!(
            png == again,
            "{}: two renders of the same scene differ, so something in it isn't fixed \
             (the clock, an animation, a task on a real runtime)",
            shot.name
        );
    }
    fs::create_dir_all(dir).unwrap_or_else(|error| fail(shot.name, "make the directory", &error));
    let file = format!("{}.png", shot.name);
    fs::write(dir.join(&file), &png)
        .unwrap_or_else(|error| fail(shot.name, "write the file", &error));
    note(dir, &file, &png).unwrap_or_else(|error| fail(shot.name, "write the manifest", &error))
}

/// Records a PNG an app's own renderer saved as `file` in `dir` the way
/// [`shoot`] records its shots: in this run's count of what changed and,
/// outside a shard, in `dir`'s manifest.
///
/// # Errors
///
/// When the file can't be read or the manifest written.
pub fn record(dir: &Path, file: &str) -> std::io::Result<()> {
    note(dir, file, &fs::read(dir.join(file))?).map(drop)
}

/// Records `png`, written as `file` in `dir`: its hash, which it answers.
fn note(dir: &Path, file: &str, png: &[u8]) -> std::io::Result<String> {
    let hash = Sha256::digest(png)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    runner::rendered(dir, file, &hash);
    if runner::shard().is_none() {
        let mut manifest = read_manifest(dir);
        manifest.insert(file.to_owned(), hash.clone());
        write_manifest(dir, &manifest)?;
    }
    Ok(hash)
}

/// Replaces `dir`'s manifest with `manifest`, whole or not at all.
fn write_manifest(dir: &Path, manifest: &BTreeMap<String, String>) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(manifest).map_err(std::io::Error::other)?;
    let partial = dir.join(format!("{MANIFEST}.partial"));
    fs::write(&partial, text + "\n")?;
    fs::rename(&partial, dir.join(MANIFEST))
}

/// Stops a snapshot test: `name` couldn't do `what`.
fn fail(name: &str, what: &str, error: &dyn std::fmt::Display) -> ! {
    panic!("{name}: couldn't {what}: {error}")
}

/// The sha256 of every file `dir`'s manifest records, by file name; none
/// when it has no manifest yet.
#[must_use]
pub fn read_manifest(dir: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(dir.join(MANIFEST))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// One render of `shot` in a fresh app: the clock frozen, motion reduced,
/// the theme in `shot.mode` before the window opens at its final size, and
/// only the simulated executor running tasks. The PNG's bytes.
fn render<V: Render + 'static>(
    shot: &Shot<'_>,
    look: Look,
    build: &impl Fn(&mut Window, &mut App) -> Entity<V>,
    act: &impl Fn(&mut HeadlessAppContext, AnyWindowHandle),
) -> Vec<u8> {
    let mut cx = headless_in(look);
    cx.update(|cx| {
        clock::freeze(FROZEN_AT, cx);
        cx.set_reduce_motion(true);
        cx.set_global(crate::keys::KeyStyle {
            mac: matches!(shot.chrome, Chrome::Mac { .. }),
        });
        Theme::change(shot.mode, None, cx);
    });
    let mut view = None;
    let window = cx
        .open_window(shot.size, |window, cx| {
            let scene = build(window, cx);
            view = Some(scene.clone());
            cx.new(|cx| Root::new(scene, window, cx))
        })
        .unwrap_or_else(|error| fail(shot.name, "open the window", &error));
    // A headless window draws again only when a view in it notifies.
    if let Some(view) = view {
        cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    }
    cx.run_until_parked();
    act(&mut cx, window.into());
    let image = cx
        .capture_screenshot(window.into())
        .unwrap_or_else(|error| fail(shot.name, "capture the window", &error));
    let mut png = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap_or_else(|error| fail(shot.name, "encode the PNG", &error));
    png
}

/// A headless app that draws as the app does: with the platform's text
/// system, the shared icons, and the fonts and themes [`theme::init`] sets
/// up. Its windows render on the GPU, offscreen.
#[must_use]
pub fn headless() -> HeadlessAppContext {
    headless_in(Look::Concierge)
}

/// [`headless`], in `look`.
fn headless_in(look: Look) -> HeadlessAppContext {
    let mut cx = HeadlessAppContext::with_platform(
        text_system(look),
        Arc::new(Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        theme::init_with(look, cx);
        cx.set_global(crate::window_frame::Offscreen);
    });
    cx
}

/// The platform's text system for `look`'s headless apps, made once per
/// thread and look. A platform built only to take its text system never
/// drops on Linux (its event loop's sources hold the loop), so one per
/// render left a core-count dispatcher and a timer thread behind each time,
/// and a full run hit the user's task limit.
fn text_system(look: Look) -> Arc<dyn PlatformTextSystem> {
    thread_local! {
        static MADE: RefCell<Vec<(Look, Arc<dyn PlatformTextSystem>)>> =
            const { RefCell::new(Vec::new()) };
    }
    MADE.with_borrow_mut(|made| {
        if let Some((_, text_system)) = made.iter().find(|(made_for, _)| *made_for == look) {
            return text_system.clone();
        }
        let text_system = gpui::platform::current_platform(true).text_system();
        made.push((look, text_system.clone()));
        text_system
    })
}
