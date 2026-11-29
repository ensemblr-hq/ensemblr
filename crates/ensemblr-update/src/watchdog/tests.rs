//! The watchdog against real files: confirming, rolling back, aborting.

use std::fs;
use std::path::Path;

use super::*;
use crate::marker::Marker;
use crate::swap;
use crate::test_support::VirtualClock;

/// One virtual minute, which is what a deadline is in these tests.
const MINUTE: Duration = Duration::from_secs(60);

/// One poll of virtual time.
const TICK: Duration = Duration::from_secs(1);

/// Watches with a clock that only passes time.
fn watch_idle(args: &WatchdogArgs) -> Result<Outcome, WatchdogError> {
    watch_with(args, &VirtualClock::idle(TICK))
}

/// A watchdog's world: its folder, the layout, the marker armed for
/// installing `0.3.1` from a staged file saying `new` over an install path
/// saying `old`, and the arguments for a watchdog with `deadline`.
struct World {
    folder: tempfile::TempDir,
    layout: Layout,
    marker: Marker,
    args: WatchdogArgs,
}

/// A world whose watchdog waits `deadline`.
fn world(deadline: Duration) -> World {
    let folder = tempfile::tempdir().expect("scratch folder");
    let install = folder.path().join("App");
    let staging = folder.path().join("staging");
    fs::create_dir_all(&staging).expect("staging");
    fs::write(&install, "old").expect("install path");
    let staged = staging.join("staged");
    fs::write(&staged, "new").expect("staged");
    let layout = Layout::new(&staging, &install).expect("layout");
    let mut marker = Marker::new("0.3.1", &staged).expect("marker");
    marker.old_ino = Some(marker::inode(&install).expect("old inode"));
    marker::arm(&layout.marker(), &marker).expect("armed");
    let args = WatchdogArgs {
        staging,
        install_path: install,
        id: marker.id.clone(),
        deadline,
        restart: Vec::new(),
    };
    World {
        folder,
        layout,
        marker,
        args,
    }
}

impl World {
    /// Does the swap: the new copy at the install path, the old one in the
    /// backup.
    fn commit(&self) {
        fs::create_dir_all(self.layout.backup().parent().expect("parent")).expect("backup folder");
        swap::replace(
            self.layout.install_path(),
            &self.marker.incoming,
            &self.layout.backup(),
        )
        .expect("swapped");
    }
}

/// Reads the file at `path`.
fn text(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

#[test]
fn arguments_survive_the_trip_through_the_command_line() {
    let args = world(Duration::from_secs(42)).args;
    let kickstart = ["launchctl", "kickstart", "-k", "gui/501/x y"].map(OsString::from);
    for restart in [Vec::new(), kickstart.to_vec()] {
        let args = WatchdogArgs {
            restart,
            ..args.clone()
        };
        assert_eq!(WatchdogArgs::parse(args.to_args()).expect("parsed"), args);
    }
}

#[test]
fn watchdog_paths_round_trip_without_utf8_and_must_be_absolute() {
    use std::os::unix::ffi::OsStringExt as _;

    let mut args = world(MINUTE).args;
    let name = OsString::from_vec(b"non-utf8-\xff".to_vec());
    args.staging.push(&name);
    args.install_path.push(&name);
    args.restart.push(name);
    assert_eq!(WatchdogArgs::parse(args.to_args()).expect("parsed"), args);
    args.staging = "relative".into();
    assert!(matches!(
        WatchdogArgs::parse(args.to_args()),
        Err(WatchdogError::Args(_))
    ));
    assert!(matches!(
        spawn(Path::new("relative-watchdog"), &[] as &[OsString], &args),
        Err(WatchdogError::InvalidProgram)
    ));
}

#[test]
fn the_watchdog_program_must_come_from_the_original_install() {
    let world = world(MINUTE);
    let outside = &world.marker.incoming;
    assert!(matches!(
        original_program(outside, &world.args),
        Err(WatchdogError::InvalidProgram)
    ));
    #[cfg(target_os = "linux")]
    let program = world.args.install_path.clone();
    #[cfg(target_os = "macos")]
    let program = {
        fs::remove_file(&world.args.install_path).expect("replace fixture with bundle");
        let bin = world.args.install_path.join("Contents/MacOS");
        fs::create_dir_all(&bin).expect("bundle layout");
        let program = bin.join("ensemblr-daemon");
        fs::write(&program, "original daemon").expect("bundle executable");
        program
    };
    assert_eq!(
        original_program(&program, &world.args).expect("original"),
        fs::canonicalize(program).expect("path")
    );
}

#[cfg(target_os = "linux")]
#[test]
fn systemd_rejects_native_paths_that_a_direct_child_can_use() {
    use std::os::unix::ffi::OsStringExt as _;

    let mut args = world(MINUTE).args;
    args.staging.push(OsString::from_vec(vec![0xff]));
    let leading: [&str; 0] = [];
    assert!(matches!(
        systemd_route(&args.install_path, &leading, &args, true),
        Err(WatchdogError::NonUtf8SystemdArgument)
    ));
    assert!(!systemd_route(&args.install_path, &leading, &args, false).expect("direct route"));
}

#[test]
fn bad_arguments_are_typed_errors() {
    for args in [
        vec![],
        vec!["--staging".into()],
        vec!["--bogus".into(), "x".into()],
        vec!["--deadline-secs".into(), "soon".into()],
    ] {
        assert!(matches!(
            WatchdogArgs::parse(args),
            Err(WatchdogError::Args(_))
        ));
    }
}

#[test]
fn a_marker_cleared_in_time_confirms_the_update_and_deletes_the_backup() {
    let world = world(MINUTE);
    world.commit();
    let clock = VirtualClock::new(TICK, |wait| {
        if wait == 3 {
            assert!(transaction::confirm(&world.layout, "0.3.1").expect("confirmed"));
        }
    });
    assert_eq!(
        watch_with(&world.args, &clock).expect("watched"),
        Outcome::Confirmed
    );
    assert_eq!(text(world.layout.install_path()), "new");
    assert!(!world.layout.backup().exists());
}

#[test]
fn a_marker_gone_before_the_watchdog_starts_is_an_aborted_install() {
    let world = world(MINUTE);
    marker::clear(&world.layout.marker()).expect("cleared");
    assert_eq!(watch_idle(&world.args).expect("watched"), Outcome::Aborted);
}

#[test]
fn a_marker_still_armed_at_the_deadline_rolls_back_and_restarts() {
    let mut world = world(MINUTE);
    world.commit();
    let witness = world.folder.path().join("restarted");
    world.args.restart = vec!["touch".into(), witness.as_os_str().to_owned()];
    let outcome = watch_idle(&world.args).expect("watched");
    assert_eq!(outcome, Outcome::RolledBack { restarted: true });
    assert_eq!(text(world.layout.install_path()), "old");
    assert_eq!(text(&world.layout.failed()), "new");
    assert!(transaction::was_rolled_back(&world.layout, "0.3.1").expect("history"));
    assert!(
        marker::read(&world.layout.marker())
            .expect("read")
            .is_none()
    );
    assert!(witness.exists());
}

#[test]
fn the_watchdog_restarts_the_original_even_if_it_cannot_record_history() {
    let mut world = world(MINUTE);
    world.commit();
    world.args.restart = vec!["true".into()];
    fs::create_dir(world.layout.rolled_back_file()).expect("history unavailable");
    assert_eq!(
        watch_idle(&world.args).expect("restored"),
        Outcome::RolledBack { restarted: true }
    );
    assert_eq!(text(world.layout.install_path()), "old");
    assert!(world.layout.marker().exists());
}

#[test]
fn a_failing_restart_command_is_reported_but_the_rollback_stands() {
    let mut world = world(MINUTE);
    world.commit();
    world.args.restart = vec!["/nonexistent/restart".into()];
    let outcome = watch_idle(&world.args).expect("watched");
    assert_eq!(outcome, Outcome::RolledBack { restarted: false });
    assert_eq!(text(world.layout.install_path()), "old");
}

#[test]
fn a_swap_that_was_armed_but_never_committed_is_aborted_without_a_restart() {
    let mut world = world(MINUTE);
    let witness = world.folder.path().join("restarted");
    world.args.restart = vec!["touch".into(), witness.as_os_str().to_owned()];
    assert_eq!(watch_idle(&world.args).expect("watched"), Outcome::Aborted);
    assert_eq!(text(world.layout.install_path()), "old");
    assert_eq!(text(&world.marker.incoming), "new");
    assert!(!witness.exists());
    assert!(!transaction::was_rolled_back(&world.layout, "0.3.1").expect("history"));
}

#[test]
fn an_empty_install_path_is_repaired_at_the_deadline() {
    let world = world(MINUTE);
    fs::create_dir_all(world.layout.backup().parent().expect("parent")).expect("backup folder");
    fs::rename(world.layout.install_path(), world.layout.backup()).expect("first rename");
    let outcome = watch_idle(&world.args).expect("watched");
    assert_eq!(outcome, Outcome::RolledBack { restarted: false });
    assert_eq!(text(world.layout.install_path()), "old");
}

#[test]
fn a_marker_of_a_later_install_is_left_alone() {
    let mut world = world(MINUTE);
    world.args.id = "another-install".to_owned();
    assert_eq!(
        watch_idle(&world.args).expect("watched"),
        Outcome::Superseded
    );
    assert!(
        marker::read(&world.layout.marker())
            .expect("read")
            .is_some()
    );
}

#[test]
fn a_confirm_that_comes_after_the_rollback_finds_nothing_to_confirm() {
    let world = world(MINUTE);
    world.commit();
    assert_eq!(
        watch_idle(&world.args).expect("watched"),
        Outcome::RolledBack { restarted: false }
    );
    assert!(!transaction::confirm(&world.layout, "0.3.1").expect("confirm"));
    assert_eq!(text(world.layout.install_path()), "old");
}

#[test]
fn run_takes_the_hidden_subcommands_arguments() {
    let world = world(Duration::ZERO);
    assert_eq!(run(world.args.to_args()).expect("ran"), Outcome::Aborted);
}

#[cfg(target_os = "linux")]
#[test]
fn the_systemd_unit_is_of_type_exec_and_carries_the_program_after_a_double_dash() {
    let world = world(Duration::from_secs(60));
    let command = systemd_run_command(
        Path::new("/opt/app/ensemblr"),
        &["__watchdog"],
        &world.args,
        Some(OsStr::new("1")),
    );
    let args: Vec<_> = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(args.contains(&"--property=Type=exec".to_owned()));
    assert!(args.contains(&"--setenv=APPIMAGE_EXTRACT_AND_RUN=1".to_owned()));
    let dashes = args.iter().position(|a| a == "--").expect("separator");
    assert_eq!(args[dashes + 1], "/opt/app/ensemblr");
    assert_eq!(args[dashes + 2], "__watchdog");
    assert!(
        args.iter()
            .any(|a| a.starts_with("--unit=ensemblr-update-watchdog-0_3_1"))
    );
}
