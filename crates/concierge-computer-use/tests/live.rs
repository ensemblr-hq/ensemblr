//! Smoke tests of the macOS backend against this Mac's screen, pointer and
//! keyboard (ADR 0069).
//!
//! They take screenshots, move the pointer and back, and arm the kill
//! switch and press its keys, so they're skipped unless
//! `CONCIERGE_LIVE_COMPUTER_USE=1` and CI never runs them: `just
//! test-live-computer-use` does. They click nothing, and the only keys they
//! press are the kill switch's, which it swallows. The program that runs
//! them needs Screen & System Audio Recording and Accessibility: from a
//! terminal, the terminal app does, and macOS asks for them the first time.
#![cfg(target_os = "macos")]

use std::time::Duration;

use concierge_computer_use::keys::parse_chord;
use concierge_computer_use::macos::{EventTapKillSwitch, MacBackend};
use concierge_computer_use::{Backend as _, KillSwitch as _};
use objc2_core_graphics::{CGDisplayBounds, CGEvent, CGMainDisplayID};
use tokio::time::timeout;

fn enabled() -> bool {
    let enabled = std::env::var("CONCIERGE_LIVE_COMPUTER_USE").is_ok_and(|value| value == "1");
    if !enabled {
        eprintln!(
            "skipped: set CONCIERGE_LIVE_COMPUTER_USE=1 or run `just test-live-computer-use`"
        );
    }
    enabled
}

#[tokio::test]
async fn a_session_pictures_the_main_display_and_moves_the_pointer() {
    if !enabled() {
        return;
    }
    let backend = MacBackend::new();
    assert_eq!(backend.availability().await, Ok(()));
    let mut session = backend
        .start_session()
        .await
        .expect("the session starts; if not, grant what the message names");

    let first = session.capture().await.expect("a screenshot");
    eprintln!(
        "screenshot: {}×{}, {} bytes of PNG",
        first.width,
        first.height,
        first.png.len()
    );
    assert!(first.width.max(first.height) <= 1568);
    assert!(first.png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("computer-use-live.png");
    std::fs::write(&path, &first.png).expect("the screenshot is written");
    eprintln!("wrote {}", path.display());

    // To the centre, where the system's pointer should be after, then to a
    // corner and a second screenshot, which waits for the moves to settle.
    let (x, y) = (first.width / 2, first.height / 2);
    session
        .pointer_move(x, y)
        .await
        .expect("the pointer moves to the centre");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let display = CGDisplayBounds(CGMainDisplayID());
    let expected = (
        display.origin.x + (f64::from(x) + 0.5) * display.size.width / f64::from(first.width),
        display.origin.y + (f64::from(y) + 0.5) * display.size.height / f64::from(first.height),
    );
    let pointer = CGEvent::location(CGEvent::new(None).as_deref());
    eprintln!(
        "pointer at ({}, {}), expected {expected:?}",
        pointer.x, pointer.y
    );
    assert!(
        (pointer.x - expected.0).abs() <= 1.0 && (pointer.y - expected.1).abs() <= 1.0,
        "the pointer is at ({}, {}), not {expected:?}",
        pointer.x,
        pointer.y
    );
    session
        .pointer_move(first.width - 1, first.height - 1)
        .await
        .expect("the pointer moves to the bottom right corner");
    let second = session.capture().await.expect("a second screenshot");
    assert_eq!((second.width, second.height), (first.width, first.height));
    session.close().await;
}

#[tokio::test]
async fn the_kill_switch_stays_armed_until_its_keys() {
    if !enabled() {
        return;
    }
    let mut armed = EventTapKillSwitch::new()
        .arm()
        .await
        .expect("the event tap is made; if not, grant what the message names");
    assert_eq!(armed.trigger(), Some("Control-Option-Shift-Escape"));
    eprintln!(
        "armed; press {} within 5 seconds to see it fire",
        armed.trigger().unwrap_or_default()
    );
    match timeout(Duration::from_secs(5), armed.fired()).await {
        Ok(true) => eprintln!("fired"),
        Ok(false) => panic!("the kill switch was lost without firing"),
        Err(_) => eprintln!("not pressed; still armed after 5 seconds"),
    }
}

/// The session presses the keys the way Claude's `key` tool would. The tap
/// sees posted input too, and swallows the keys, so no app gets them.
#[tokio::test]
async fn the_kill_switch_fires_on_its_keys_from_the_session() {
    if !enabled() {
        return;
    }
    let mut armed = EventTapKillSwitch::new()
        .arm()
        .await
        .expect("the event tap is made; if not, grant what the message names");
    let mut session = MacBackend::new()
        .start_session()
        .await
        .expect("the session starts; if not, grant what the message names");
    let chord = parse_chord("ctrl+alt+shift+Escape").expect("a chord");
    for keysym in &chord.keysyms {
        session.key(*keysym, true).await.expect("a key goes down");
    }
    for keysym in chord.keysyms.iter().rev() {
        session.key(*keysym, false).await.expect("a key comes up");
    }
    let fired = timeout(Duration::from_secs(2), armed.fired()).await;
    session.close().await;
    assert_eq!(fired, Ok(true), "the kill switch fired");
}
