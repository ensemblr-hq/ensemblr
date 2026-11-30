use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::autostart::{self, Autostart};
use super::render::{self, Target};
use super::{
    AppImage, Dirs, InstallError, Installed, MARKER, Mode, install, run_update_desktop_database,
    uninstall,
};

/// A home directory in a temporary directory, and every `systemctl` call
/// made against it.
struct Home {
    _root: TempDir,
    dirs: Dirs,
    calls: Vec<String>,
}

impl Home {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let dirs = Dirs::from_vars(Some(root.path().into()), None, None).unwrap();
        Self {
            _root: root,
            dirs,
            calls: Vec::new(),
        }
    }

    fn install(&mut self, appimage: &AppImage, mode: Mode) -> Installed {
        let calls = &mut self.calls;
        install(appimage, &self.dirs, mode, &mut |arguments| {
            calls.push(arguments.join(" "));
            Ok(())
        })
        .unwrap()
    }

    fn unit(&self) -> String {
        fs::read_to_string(self.dirs.unit()).unwrap()
    }

    /// Where the login autostart entry goes.
    fn autostart(&self) -> PathBuf {
        self.dirs.autostart("dev.ensemblr.concierge.desktop")
    }
}

fn appimage(path: &str) -> AppImage {
    AppImage::new(path.into(), false).unwrap()
}

fn installed_paths(dirs: &Dirs) -> Vec<PathBuf> {
    dirs.paths()
        .into_iter()
        .filter(|path| path.exists())
        .collect()
}

#[test]
fn the_xdg_directories_win_when_they_are_absolute() {
    let dirs = Dirs::from_vars(
        Some("/home/me".into()),
        Some("/cfg".into()),
        Some("relative/data".into()),
    )
    .unwrap();

    assert_eq!(
        dirs.unit(),
        Path::new("/cfg/systemd/user/concierge-daemon.service")
    );
    assert_eq!(
        dirs.icon(),
        Path::new("/home/me/.local/share/icons/hicolor/scalable/apps/dev.ensemblr.concierge.svg")
    );
}

#[test]
fn without_a_home_there_is_nowhere_to_install() {
    assert!(matches!(
        Dirs::from_vars(None, Some("/cfg".into()), None),
        Err(InstallError::NoHome)
    ));
}

#[test]
fn an_appimage_path_the_files_couldnt_hold_is_refused() {
    for path in ["Concierge.AppImage", "/tmp/new\nline.AppImage"] {
        assert!(matches!(
            AppImage::new(OsString::from(path), false),
            Err(InstallError::BadAppImage(_))
        ));
    }
}

/// Preserves extract mode even when `AppRun` left only `APPDIR`.
#[test]
fn an_unpacked_appimage_installs_a_unit_that_unpacks_again() {
    let image = AppImage::from_vars(
        Some("/home/me/Apps/Concierge.AppImage".into()),
        Some(OsStr::new("/tmp/appimage_extracted_a1b2c3")),
    )
    .unwrap()
    .unwrap();
    let unit = render::unit(image.target());
    assert!(unit.contains("ExecStart=\"/home/me/Apps/Concierge.AppImage\" daemon\n"));
    assert!(unit.contains("Environment=APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1\n"));
}

#[test]
fn the_first_start_installs_everything_and_starts_the_daemon() {
    let mut home = Home::new();

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(installed, Installed::Written { replaced: vec![] });
    assert_eq!(installed_paths(&home.dirs), home.dirs.paths());
    assert!(
        home.unit()
            .contains("ExecStart=\"/opt/Concierge.AppImage\" daemon")
    );
    let autostart =
        fs::read_to_string(home.dirs.autostart("dev.ensemblr.concierge.desktop")).unwrap();
    assert!(autostart.contains("Exec=\"/opt/Concierge.AppImage\" --hidden"));
    assert_eq!(
        home.calls,
        ["daemon-reload", "enable --now concierge-daemon.service"]
    );
}

#[test]
fn a_later_start_of_the_same_appimage_changes_nothing() {
    let mut home = Home::new();
    let appimage = appimage("/opt/Concierge.AppImage");
    home.install(&appimage, Mode::Automatic);
    home.calls.clear();

    assert_eq!(
        home.install(&appimage, Mode::Automatic),
        Installed::UpToDate
    );
    assert_eq!(home.calls, Vec::<String>::new());
}

#[test]
fn a_start_from_a_moved_appimage_points_the_installation_at_it() {
    let mut home = Home::new();
    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    let installed = home.install(
        &appimage("/home/me/Apps/Concierge 2.AppImage"),
        Mode::Automatic,
    );

    assert_eq!(installed, Installed::Written { replaced: vec![] });
    assert!(
        home.unit()
            .contains("ExecStart=\"/home/me/Apps/Concierge 2.AppImage\" daemon")
    );
}

#[test]
fn a_start_leaves_a_unit_installed_another_way_alone() {
    let mut home = Home::new();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, "[Service]\nExecStart=/dev/build\n").unwrap();

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(installed, Installed::LeftAlone { path: unit.clone() });
    assert_eq!(installed_paths(&home.dirs), [unit]);
    assert_eq!(home.calls, Vec::<String>::new());
}

#[test]
fn install_replaces_a_linked_unit_without_writing_through_the_link() {
    let mut home = Home::new();
    let store = TempDir::new().unwrap();
    let managed = store.path().join("concierge-daemon.service");
    fs::write(&managed, "[Service]\nExecStart=/nix/store/daemon\n").unwrap();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    symlink(&managed, &unit).unwrap();

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Forced);

    assert_eq!(
        installed,
        Installed::Written {
            replaced: vec![unit.clone()]
        }
    );
    assert!(!fs::symlink_metadata(&unit).unwrap().is_symlink());
    assert!(home.unit().contains(MARKER));
    assert_eq!(
        fs::read_to_string(&managed).unwrap(),
        "[Service]\nExecStart=/nix/store/daemon\n"
    );
}

#[test]
fn uninstall_removes_what_the_appimage_wrote_and_nothing_else() {
    let mut home = Home::new();
    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    let icon = home.dirs.icon();
    fs::write(&icon, "<svg/>").unwrap();
    home.calls.clear();

    let calls = &mut home.calls;
    let uninstalled = uninstall(&home.dirs, &mut |arguments| {
        calls.push(arguments.join(" "));
        Ok(())
    });

    assert!(uninstalled.problem.is_none());
    assert_eq!(uninstalled.kept, std::slice::from_ref(&icon));
    assert_eq!(uninstalled.removed.len(), home.dirs.paths().len() - 1);
    assert_eq!(installed_paths(&home.dirs), [icon]);
    assert_eq!(
        home.calls,
        ["disable --now concierge-daemon.service", "daemon-reload"]
    );
}

#[test]
fn uninstall_without_systemd_still_removes_the_files_and_the_enable_link() {
    let mut home = Home::new();
    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    let wants = home.dirs.unit_wants();
    fs::create_dir_all(wants.parent().unwrap()).unwrap();
    symlink(home.dirs.unit(), &wants).unwrap();

    let uninstalled = uninstall(&home.dirs, &mut |_| Err("no user bus".to_owned()));

    assert!(matches!(
        uninstalled.problem,
        Some(InstallError::Systemctl { .. })
    ));
    assert_eq!(installed_paths(&home.dirs), Vec::<PathBuf>::new());
    assert!(fs::symlink_metadata(&wants).is_err());
}

#[test]
fn uninstall_leaves_an_installation_made_another_way_running() {
    let home = Home::new();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, "[Service]\nExecStart=/dev/build\n").unwrap();

    let uninstalled = uninstall(&home.dirs, &mut |_| panic!("systemctl ran"));

    assert_eq!(uninstalled.removed, Vec::<PathBuf>::new());
    assert_eq!(uninstalled.kept, [unit]);
}

/// Writes the unit `version` of the AppImage at `path` would install.
fn install_unit_from(home: &Home, path: &Path, version: &str) {
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    let target = Target {
        path: path.to_str().unwrap(),
        version,
        extract_and_run: false,
    };
    fs::write(&unit, render::unit(target)).unwrap();
}

#[test]
fn an_older_appimage_leaves_a_newer_ones_installation_alone_while_that_one_exists() {
    let mut home = Home::new();
    let apps = TempDir::new().unwrap();
    let newer = apps.path().join("Concierge-99.0.0.AppImage");
    fs::write(&newer, "AppImage").unwrap();
    install_unit_from(&home, &newer, "99.0.0");

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(
        installed,
        Installed::Newer {
            version: "99.0.0".to_owned(),
            appimage: newer.clone(),
        }
    );
    assert!(home.unit().contains("99.0.0"));
    assert_eq!(home.calls, Vec::<String>::new());

    // --install takes it back.
    let forced = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Forced);
    assert_eq!(forced, Installed::Written { replaced: vec![] });
}

#[test]
fn a_newer_installation_whose_appimage_is_gone_is_taken_over() {
    let mut home = Home::new();
    install_unit_from(
        &home,
        Path::new("/gone/Concierge-99.0.0.AppImage"),
        "99.0.0",
    );

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(installed, Installed::Written { replaced: vec![] });
    assert!(home.unit().contains("/opt/Concierge.AppImage"));
}

#[test]
fn a_start_leaves_a_linked_autostart_directory_alone_and_install_writes_through_it() {
    let mut home = Home::new();
    let dotfiles = TempDir::new().unwrap();
    let autostart = home
        .dirs
        .autostart("dev.ensemblr.concierge.desktop")
        .parent()
        .unwrap()
        .to_owned();
    fs::create_dir_all(autostart.parent().unwrap()).unwrap();
    symlink(dotfiles.path(), &autostart).unwrap();

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(installed, Installed::LeftAlone { path: autostart });
    assert_eq!(installed_paths(&home.dirs), Vec::<PathBuf>::new());
    assert_eq!(fs::read_dir(dotfiles.path()).unwrap().count(), 0);

    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Forced);
    assert_eq!(fs::read_dir(dotfiles.path()).unwrap().count(), 1);
}

#[test]
fn a_file_that_only_quotes_the_marker_is_someone_elses() {
    let mut home = Home::new();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(
        &unit,
        format!("[Service]\n# {MARKER} 1.0.0. Copied from the AppImage's unit\nExecStart=/mine\n"),
    )
    .unwrap();

    let installed = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    assert_eq!(installed, Installed::LeftAlone { path: unit.clone() });

    let uninstalled = uninstall(&home.dirs, &mut |_| panic!("systemctl ran"));
    assert_eq!(uninstalled.kept, [unit]);
}

#[test]
fn a_symlink_left_where_the_temporary_file_goes_isnt_written_through() {
    let mut home = Home::new();
    let elsewhere = TempDir::new().unwrap();
    let victim = elsewhere.path().join("victim");
    fs::write(&victim, "untouched").unwrap();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    symlink(
        &victim,
        unit.with_file_name(".concierge-daemon.service.concierge-new"),
    )
    .unwrap();

    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(fs::read_to_string(&victim).unwrap(), "untouched");
    assert!(home.unit().contains(MARKER));
}

#[test]
fn a_missing_update_desktop_database_is_not_an_error() {
    let home = Home::new();

    run_update_desktop_database("concierge-test-no-such-program", &home.dirs.data);
}

#[test]
fn a_failing_update_desktop_database_is_not_an_error() {
    let home = Home::new();

    run_update_desktop_database("false", &home.dirs.data);
}

#[test]
fn a_start_leaves_an_autostart_entry_the_user_removed_out() {
    let mut home = Home::new();
    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    fs::remove_file(home.autostart()).unwrap();

    let same = home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    let moved = home.install(&appimage("/home/me/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(same, Installed::UpToDate);
    assert_eq!(moved, Installed::Written { replaced: vec![] });
    assert!(home.unit().contains("/home/me/Concierge.AppImage"));
    assert!(!home.autostart().exists());
    assert_eq!(autostart::state(&home.dirs).unwrap(), Autostart::Off);
}

#[test]
fn an_autostart_entry_a_desktop_switched_off_is_kept_as_it_is() {
    let mut home = Home::new();
    home.install(&appimage("/opt/Concierge.AppImage"), Mode::Automatic);
    let hidden = format!(
        "{}Hidden=true\n",
        fs::read_to_string(home.autostart()).unwrap()
    );
    fs::write(home.autostart(), &hidden).unwrap();

    home.install(&appimage("/home/me/Concierge.AppImage"), Mode::Automatic);

    assert_eq!(fs::read_to_string(home.autostart()).unwrap(), hidden);
    assert_eq!(autostart::state(&home.dirs).unwrap(), Autostart::Off);
}

#[test]
fn install_keeps_the_autostart_choice_but_a_fresh_install_turns_it_on() {
    let mut home = Home::new();
    let appimage = appimage("/opt/Concierge.AppImage");
    home.install(&appimage, Mode::Automatic);
    fs::remove_file(home.autostart()).unwrap();

    home.install(&appimage, Mode::Forced);
    assert!(!home.autostart().exists());

    uninstall(&home.dirs, &mut |_| Ok(()));
    home.install(&appimage, Mode::Automatic);
    assert_eq!(autostart::state(&home.dirs).unwrap(), Autostart::On);
}

#[test]
fn settings_turns_the_autostart_entry_off_and_on() {
    let mut home = Home::new();
    let appimage = appimage("/opt/Concierge.AppImage");
    home.install(&appimage, Mode::Automatic);
    assert_eq!(autostart::state(&home.dirs).unwrap(), Autostart::On);

    let off = autostart::set(&appimage, &home.dirs, false).unwrap();
    assert_eq!(off, Autostart::Off);
    assert!(!home.autostart().exists());
    assert_eq!(
        home.install(&appimage, Mode::Automatic),
        Installed::UpToDate
    );

    let on = autostart::set(&appimage, &home.dirs, true).unwrap();
    assert_eq!(on, Autostart::On);
    assert!(
        fs::read_to_string(home.autostart())
            .unwrap()
            .contains("Exec=\"/opt/Concierge.AppImage\" --hidden")
    );
    assert_eq!(
        home.install(&appimage, Mode::Automatic),
        Installed::UpToDate
    );
}

#[test]
fn settings_turns_on_an_entry_a_desktop_switched_off() {
    let mut home = Home::new();
    let appimage = appimage("/opt/Concierge.AppImage");
    home.install(&appimage, Mode::Automatic);
    let entry = fs::read_to_string(home.autostart()).unwrap();
    fs::write(
        home.autostart(),
        format!("{entry}X-GNOME-Autostart-enabled=false\n"),
    )
    .unwrap();

    let on = autostart::set(&appimage, &home.dirs, true).unwrap();

    assert_eq!(on, Autostart::On);
    assert_eq!(fs::read_to_string(home.autostart()).unwrap(), entry);
}

#[test]
fn settings_leaves_an_installation_made_another_way_alone() {
    let home = Home::new();
    let unit = home.dirs.unit();
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, "[Service]\nExecStart=/nix/store/daemon\n").unwrap();
    let appimage = appimage("/opt/Concierge.AppImage");

    assert_eq!(
        autostart::state(&home.dirs).unwrap(),
        Autostart::Elsewhere { on: false }
    );
    let set = autostart::set(&appimage, &home.dirs, true).unwrap();

    assert_eq!(set, Autostart::Elsewhere { on: false });
    assert!(!home.autostart().exists());
}
