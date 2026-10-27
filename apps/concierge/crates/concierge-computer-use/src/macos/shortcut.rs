//! The kill switch on macOS: an event tap that watches every key press in
//! the login session for Control-Option-Shift-Escape (ADR 0069).
//!
//! The tap runs on a thread of its own, with a run loop of its own, for as
//! long as the session is armed, so it works whatever the daemon's tokio
//! runtime and Claude are doing. The thread ends once the keys fire or the
//! [`Armed`] is dropped, whichever comes first. It filters rather than only listens, so it
//! swallows the keys it fires on and the app in front never sees them,
//! which needs Accessibility. It only compares each press with those keys;
//! nothing about a press is kept.
//!
//! macOS turns a tap off when its callback is slow, or when the user's input
//! asks it to; the tap turns itself back on. If it can't, or the tap goes
//! away, the kill switch is lost and the session stops, as on Linux. While
//! a secure text field has the keyboard, such as a password field, macOS
//! sends key presses to no tap at all, so then only the overlay's Stop and
//! `concierge computer-use stop` end the session.
//!
//! Input the session posts passes the tap too, so Claude pressing the keys
//! stops Computer use like the user pressing them.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::thread;

use objc2_core_foundation::{
    CFMachPort, CFRetained, CFRunLoop, CFRunLoopRunResult, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventMask, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use tokio::sync::oneshot;

use super::permission;
use crate::kill_switch::{Armed, KillSwitchError};

/// The keys, as the overlay names them.
pub(crate) const TRIGGER: &str = "Control-Option-Shift-Escape";

/// Escape's virtual key code.
const ESCAPE: i64 = 0x35;

/// The modifiers the keys hold, of those a shortcut can hold.
const HELD: CGEventFlags = CGEventFlags::MaskControl
    .union(CGEventFlags::MaskAlternate)
    .union(CGEventFlags::MaskShift);
const SHORTCUT_MODIFIERS: CGEventFlags = HELD.union(CGEventFlags::MaskCommand);

/// How often the tap's thread looks whether the [`Armed`] is gone, in
/// seconds.
const POLL: f64 = 0.25;

/// Binds the kill switch and returns it armed.
pub(crate) async fn arm() -> Result<Armed, KillSwitchError> {
    permission::require(true).map_err(KillSwitchError)?;
    let (fire, fired) = oneshot::channel();
    let (ready, is_ready) = oneshot::channel();
    thread::Builder::new()
        .name("kill-switch".to_owned())
        .spawn(move || watch(fire, ready))
        .map_err(|error| {
            KillSwitchError(format!(
                "The kill switch couldn't be bound: its thread didn't start ({error})."
            ))
        })?;
    match is_ready.await {
        // The thread holds the tap for as long as `fired` lives in the
        // `Armed`, so nothing else has to keep it bound.
        Ok(Ok(())) => Ok(Armed::new(fired, ()).with_trigger(TRIGGER)),
        Ok(Err(why)) => Err(KillSwitchError(format!(
            "The kill switch couldn't be bound: {why}"
        ))),
        Err(_) => Err(KillSwitchError(
            "The kill switch couldn't be bound: its thread ended early.".to_owned(),
        )),
    }
}

/// What the tap does with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Not the keys: let it through.
    Pass,
    /// The keys: fire, and swallow them.
    Fire,
    /// macOS turned the tap off: turn it back on.
    Reenable,
}

/// What the tap does with an event of `kind`, for key `code` with `flags`.
fn verdict(kind: CGEventType, code: i64, flags: CGEventFlags) -> Verdict {
    match kind {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            Verdict::Reenable
        }
        CGEventType::KeyDown if code == ESCAPE && flags & SHORTCUT_MODIFIERS == HELD => {
            Verdict::Fire
        }
        _ => Verdict::Pass,
    }
}

/// What the tap's callback reaches. It lives on the tap's thread, which
/// is the only one that calls the callback.
struct Watch {
    /// Fires the kill switch, once.
    fire: RefCell<Option<oneshot::Sender<()>>>,
    /// The tap, to turn it back on.
    tap: RefCell<Option<CFRetained<CFMachPort>>>,
    /// Set when the tap couldn't be turned back on.
    lost: Cell<bool>,
}

impl Watch {
    /// Whether the tap's work is over: the keys fired, the [`Armed`] that
    /// waits for them is gone, or the tap was lost.
    fn over(&self) -> bool {
        self.lost.get()
            || self
                .fire
                .borrow()
                .as_ref()
                .is_none_or(oneshot::Sender::is_closed)
    }
}

/// The tap's thread: makes the tap, says whether it could, and runs it
/// until its work is over ([`Watch::over`]).
#[expect(
    unsafe_code,
    reason = "an event tap calls back into Rust through a C function and a pointer"
)]
fn watch(fire: oneshot::Sender<()>, ready: oneshot::Sender<Result<(), String>>) {
    let state = Box::new(Watch {
        fire: RefCell::new(Some(fire)),
        tap: RefCell::new(None),
        lost: Cell::new(false),
    });
    let info = ptr::from_ref::<Watch>(&*state).cast_mut().cast::<c_void>();
    let mask: CGEventMask = 1 << CGEventType::KeyDown.0;
    // SAFETY: `on_event` has the callback's signature, and `info` points
    // at `state`, which outlives the tap: the tap is invalidated before
    // `state` is dropped, at the end of this function.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            mask,
            Some(on_event),
            info,
        )
    };
    let Some(tap) = tap else {
        let _sent = ready.send(Err(
            "macOS refused the event tap that watches for its keys.".to_owned(),
        ));
        return;
    };
    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
    // SAFETY: a constant CoreFoundation exports.
    let mode = unsafe { kCFRunLoopDefaultMode };
    let (Some(source), Some(run_loop), Some(mode)) = (source, CFRunLoop::current(), mode) else {
        tap.invalidate();
        let _sent = ready.send(Err("its event tap has no run loop.".to_owned()));
        return;
    };
    run_loop.add_source(Some(&source), Some(mode));
    state.tap.replace(Some(tap.clone()));
    CGEvent::tap_enable(&tap, true);
    // Nobody waits any more when `arm` was given up on: then the tap goes
    // at once.
    if ready.send(Ok(())).is_ok() {
        while !state.over() {
            if CFRunLoop::run_in_mode(Some(mode), POLL, false) == CFRunLoopRunResult::Finished {
                // No source left: the tap is gone.
                break;
            }
        }
    }
    tap.invalidate();
    state.tap.replace(None);
    // `state` drops here with the sender, if the keys never fired, which
    // tells `Armed::fired` the kill switch was lost.
}

/// The tap's callback.
///
/// # Safety
///
/// `info` must point at the [`Watch`] the tap was made with, on its
/// thread.
#[expect(
    unsafe_code,
    reason = "an event tap calls back into Rust through a C function and a pointer"
)]
unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    info: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the tap was made with `info` pointing at the thread's
    // `Watch`, which outlives it, and only the tap's thread calls this.
    let state = unsafe { &*info.cast::<Watch>() };
    // SAFETY: the event is valid for the length of the call.
    let current = unsafe { event.as_ref() };
    let code = CGEvent::integer_value_field(Some(current), CGEventField::KeyboardEventKeycode);
    match verdict(kind, code, CGEvent::flags(Some(current))) {
        Verdict::Pass => event.as_ptr(),
        Verdict::Fire => {
            if let Some(fire) = state.fire.borrow_mut().take() {
                let _sent = fire.send(());
            }
            ptr::null_mut()
        }
        Verdict::Reenable => {
            let enabled = state.tap.borrow().as_ref().is_some_and(|tap| {
                CGEvent::tap_enable(tap, true);
                CGEvent::tap_is_enabled(tap)
            });
            if !enabled {
                state.lost.set(true);
            }
            event.as_ptr()
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2_core_graphics::{CGEventFlags, CGEventType};

    use super::{ESCAPE, Verdict, verdict};

    const HELD: CGEventFlags = CGEventFlags::MaskControl
        .union(CGEventFlags::MaskAlternate)
        .union(CGEventFlags::MaskShift);

    #[test]
    fn control_option_shift_escape_fires() {
        assert_eq!(verdict(CGEventType::KeyDown, ESCAPE, HELD), Verdict::Fire);
        // Caps Lock and the like don't matter.
        let more = HELD | CGEventFlags::MaskAlphaShift | CGEventFlags::MaskNonCoalesced;
        assert_eq!(verdict(CGEventType::KeyDown, ESCAPE, more), Verdict::Fire);
    }

    #[test]
    fn other_keys_and_chords_pass() {
        assert_eq!(verdict(CGEventType::KeyDown, 0x00, HELD), Verdict::Pass);
        let fewer = CGEventFlags::MaskControl | CGEventFlags::MaskAlternate;
        assert_eq!(verdict(CGEventType::KeyDown, ESCAPE, fewer), Verdict::Pass);
        // Option-Command-Escape is Force Quit's, and stays the system's.
        let with_command = HELD | CGEventFlags::MaskCommand;
        assert_eq!(
            verdict(CGEventType::KeyDown, ESCAPE, with_command),
            Verdict::Pass
        );
        assert_eq!(verdict(CGEventType::KeyUp, ESCAPE, HELD), Verdict::Pass);
    }

    #[test]
    fn a_tap_macos_turned_off_turns_back_on() {
        for kind in [
            CGEventType::TapDisabledByTimeout,
            CGEventType::TapDisabledByUserInput,
        ] {
            assert_eq!(verdict(kind, 0, CGEventFlags::empty()), Verdict::Reenable);
        }
    }
}
