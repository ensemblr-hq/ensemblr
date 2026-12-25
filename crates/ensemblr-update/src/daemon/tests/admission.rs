//! Admission races and the permanent boundary after an exchange.

use super::*;

/// Returns a ready worker whose drain deadline is immediate for deterministic deadline tests.
fn ready() -> (tempfile::TempDir, Arc<Updates>) {
    let (folder, mut worker, _) = fixture(true);
    Arc::get_mut(&mut worker).unwrap().admission_limit = Duration::ZERO;
    worker.set_state(UpdateState::Ready {
        version: CANDIDATE.into(),
    });
    (folder, worker)
}

/// Returns a restart action bounded by `approved` work items.
fn restart(approved: u32) -> InstallAction {
    InstallAction::Restart {
        approved,
        desktop: None,
    }
}

#[test]
fn work_still_recording_at_the_deadline_is_asked_about_failed_or_deferred() {
    let (_folder, worker) = ready();
    let _recording = worker.admit().unwrap();
    assert_eq!(
        worker.reserve(CANDIDATE, restart(0), || 0),
        Err(UpdateRestart::TurnsRunning { count: 1 })
    );
    assert_eq!(
        worker.reserve(CANDIDATE, restart(1), || 2),
        Err(UpdateRestart::TurnsRunning { count: 2 })
    );
    assert!(matches!(
        worker.reserve(CANDIDATE, restart(1), || 0),
        Err(UpdateRestart::Failed { .. })
    ));
    assert!(matches!(
        worker.reserve(CANDIDATE, InstallAction::Hint, || 0),
        Ok((_, false))
    ));
    assert!(worker.admit().is_some());
}

#[test]
fn an_idle_stop_waits_for_work_coming_in_busy_work_and_an_install() {
    let (_folder, worker) = ready();
    let recording = worker.admit().unwrap();
    assert!(!worker.stop_if_idle(|| 0));
    drop(recording);
    assert!(!worker.stop_if_idle(|| 1));
    worker.set_installing_for_test(true);
    assert!(!worker.stop_if_idle(|| panic!("an install holds the gate")));
    worker.set_installing_for_test(false);
    assert!(worker.stop_if_idle(|| 0));
    assert!(worker.admit().is_none());
    assert!(worker.stop_if_idle(|| panic!("already stopped")));
}

#[test]
fn once_the_copies_are_exchanged_nothing_is_admitted() {
    for result in [Ok(false), Err(crate::UpdateError::Cancelled)] {
        let (_folder, worker) = ready();
        worker.set_installing_for_test(true);
        worker.settle_swap(&result);
        if result.is_ok() {
            assert!(worker.is_stopping());
            assert!(worker.admit().is_none());
        } else {
            worker.restore_ready(CANDIDATE);
            assert!(worker.admit().is_some());
        }
    }
}

#[test]
fn work_racing_an_install_is_counted_or_refused() {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicBool, Ordering};
    let (_folder, worker) = ready();
    let start = Barrier::new(2);
    let recorded = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let sender = scope.spawn(|| {
            start.wait();
            let Some(_admitted) = worker.admit() else {
                return false;
            };
            recorded.store(true, Ordering::SeqCst);
            true
        });
        start.wait();
        let reserved = worker.reserve(CANDIDATE, restart(0), || {
            usize::from(recorded.load(Ordering::SeqCst))
        });
        if sender.join().unwrap() {
            assert_eq!(reserved, Err(UpdateRestart::TurnsRunning { count: 1 }));
        } else {
            assert!(matches!(reserved, Ok((_, true))));
        }
    });
}

#[test]
fn a_cancelled_or_refused_install_lets_work_in_again() {
    for change in 0..3 {
        let (_folder, worker) = ready();
        let desktop = Mutex::new(None);
        let answer = worker.reserve(CANDIDATE, InstallAction::Hint, || {
            assert!(worker.admit().is_none());
            match change {
                0 => worker.set_enabled(false),
                1 => {
                    *desktop.lock().unwrap() =
                        worker.register_client(App::Ensemblr, "ensemblr-app 0.3.0", true);
                }
                _ => {}
            }
            1
        });
        if change == 0 {
            assert_eq!(answer, Err(UpdateRestart::Unavailable));
        } else {
            assert!(matches!(answer, Ok((_, false))));
        }
        assert!(worker.admit().is_some());
    }
}
