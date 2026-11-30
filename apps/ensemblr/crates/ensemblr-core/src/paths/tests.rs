use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{
    Env, Isolation, Places, PlacesError, Platform, VARIABLES, forbidden, forbidden_resolved,
    resolve, variables,
};
use crate::product::Channel;

fn env(vars: &[(&str, &str)]) -> Env {
    env_for(Channel::Release, vars)
}

fn env_for(channel: Channel, vars: &[(&str, &str)]) -> Env {
    Env::from_vars(channel, |name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    })
}

const LINUX: &[(&str, &str)] = &[("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];

/// Scratch protection with a fixed Linux runtime directory for these fixtures.
fn scratch(runtime_dir: Option<&str>) -> Isolation {
    Isolation::scratch(&Env {
        xdg_runtime_dir: runtime_dir.map(OsString::from),
        ..Env::default()
    })
}

/// Checks all installed Linux places against the default XDG layout.
#[test]
fn linux_defaults_follow_xdg() {
    let places = resolve(&env(LINUX), Platform::Linux, Channel::Release).unwrap();

    assert_eq!(
        places,
        Places {
            root: "/h/Ensemblr".into(),
            config_dir: "/h/.config/ensemblr".into(),
            data_dir: "/h/.local/share/dev.ensemblr.app".into(),
            socket: "/run/user/1000/ensemblr/daemon.sock".into(),
        }
    );
}

/// Verifies Release uses its own data folder under either Linux data home.
#[test]
fn linux_release_data_is_outside_the_electron_install_directory() {
    for (data_home, expected) in [
        (None, "/h/.local/share/dev.ensemblr.app"),
        (Some("/xdg/data"), "/xdg/data/dev.ensemblr.app"),
    ] {
        let env = Env {
            xdg_data_home: data_home.map(OsString::from),
            ..env(LINUX)
        };
        let places = resolve(&env, Platform::Linux, Channel::Release).unwrap();
        assert_eq!(places.data_dir, Path::new(expected));
    }
}

/// Checks absolute overrides against their corresponding Linux places.
#[test]
fn linux_path_overrides_are_absolute_and_independent() {
    let cases = [
        (
            vec![
                ("HOME", "/h"),
                ("XDG_RUNTIME_DIR", "/run/user/1000"),
                ("XDG_CONFIG_HOME", "/xdg/config"),
                ("XDG_DATA_HOME", "/xdg/data"),
            ],
            Places {
                root: "/h/Ensemblr".into(),
                config_dir: "/xdg/config/ensemblr".into(),
                data_dir: "/xdg/data/dev.ensemblr.app".into(),
                socket: "/run/user/1000/ensemblr/daemon.sock".into(),
            },
        ),
        (
            vec![
                ("HOME", "/h"),
                ("XDG_RUNTIME_DIR", "/run/user/1000"),
                ("XDG_CONFIG_HOME", "config"),
            ],
            Places {
                root: "/h/Ensemblr".into(),
                config_dir: "/h/.config/ensemblr".into(),
                data_dir: "/h/.local/share/dev.ensemblr.app".into(),
                socket: "/run/user/1000/ensemblr/daemon.sock".into(),
            },
        ),
        (
            vec![("HOME", "/h"), ("ENSEMBLR_DIRS", "/tmp/e")],
            Places::under(Path::new("/tmp/e")),
        ),
        (
            vec![
                ("ENSEMBLR_DIRS", "/tmp/e"),
                ("ENSEMBLR_ROOT", "/r"),
                ("ENSEMBLR_CONFIG_DIR", "/c"),
                ("ENSEMBLR_DATA_DIR", "/d"),
                ("ENSEMBLR_SOCKET", "/s.sock"),
            ],
            Places {
                root: "/r".into(),
                config_dir: "/c".into(),
                data_dir: "/d".into(),
                socket: "/s.sock".into(),
            },
        ),
        (
            vec![("ENSEMBLR_DIRS", "/tmp/e"), ("ENSEMBLR_ROOT", "/r")],
            Places {
                root: "/r".into(),
                config_dir: "/tmp/e/config".into(),
                data_dir: "/tmp/e/data".into(),
                socket: "/tmp/e/run/daemon.sock".into(),
            },
        ),
    ];

    for (vars, expected) in cases {
        assert_eq!(
            resolve(&env(&vars), Platform::Linux, Channel::Release).unwrap(),
            expected,
            "{vars:?}"
        );
    }
}

#[test]
fn a_relative_value_is_an_error() {
    for variable in VARIABLES {
        let vars = [
            ("HOME", "/h"),
            ("XDG_RUNTIME_DIR", "/run"),
            (variable, "rel"),
        ];

        assert_eq!(
            resolve(&env(&vars), Platform::Linux, Channel::Release),
            Err(PlacesError::Relative { variable }),
            "{variable}"
        );
    }
}

#[test]
fn the_linux_socket_needs_a_runtime_directory() {
    // Built by hand: `Env::from_vars` falls back to `/run/user/<uid>`.
    let env = Env {
        home: Some("/h".into()),
        ..Env::default()
    };

    assert_eq!(
        resolve(&env, Platform::Linux, Channel::Release),
        Err(PlacesError::Unset {
            variable: "XDG_RUNTIME_DIR"
        })
    );
}

#[test]
fn the_defaults_need_a_home() {
    assert_eq!(
        resolve(
            &env(&[("XDG_RUNTIME_DIR", "/run")]),
            Platform::Linux,
            Channel::Release,
        ),
        Err(PlacesError::Unset { variable: "HOME" })
    );
}

#[test]
fn macos_keeps_config_data_and_socket_in_application_support() {
    let places = resolve(
        &env(&[("HOME", "/Users/u")]),
        Platform::Macos,
        Channel::Release,
    )
    .unwrap();
    let support = PathBuf::from("/Users/u/Library/Application Support/Ensemblr");

    assert_eq!(places.root, Path::new("/Users/u/Ensemblr"));
    assert_eq!(places.config_dir, support);
    assert_eq!(places.data_dir, support);
    assert_eq!(places.socket, support.join("daemon.sock"));
    assert_eq!(places.control_file(), support.join("control.json"));
}

#[test]
fn the_fleet_tunnel_socket_sits_beside_the_daemons_socket() {
    let linux = [("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];
    let places = resolve(&env(&linux), Platform::Linux, Channel::Release).unwrap();
    assert_eq!(
        places.fleet_tunnel_socket(),
        Path::new("/run/user/1000/ensemblr/fleet.sock")
    );
    assert_eq!(
        Places::under(Path::new("/tmp/e")).fleet_tunnel_socket(),
        Path::new("/tmp/e/run/fleet.sock")
    );
}

#[test]
fn concierges_places_are_forbidden_to_every_run() {
    let home = Path::new("/h");
    for dir in [
        "/h/.config/concierge",
        "/h/.local/share/concierge",
        "/h/Library/Application Support/Concierge/x",
        "/h/x/../.config/Concierge",
    ] {
        let places = Places {
            data_dir: PathBuf::from(dir),
            ..Places::under(Path::new("/tmp/e"))
        };

        for isolation in [Isolation::Installed, scratch(None)] {
            assert_eq!(
                forbidden(&places, home, &isolation),
                Some(PathBuf::from(dir)),
                "{dir}"
            );
        }
    }
}

/// Checks that only installed builds can use the installed namespaces.
#[test]
fn the_installed_apps_places_are_forbidden_only_to_a_scratch_run() {
    let home = Path::new("/h");
    for dir in [
        "/h/Ensemblr",
        "/h/Ensemblr/repos",
        "/h/.config/ensemblr",
        "/h/.local/share/ensemblr/x",
        "/h/.local/share/dev.ensemblr.app/x",
        "/h/Library/Application Support/Ensemblr",
        "/h/x/../Ensemblr",
    ] {
        let places = Places {
            data_dir: PathBuf::from(dir),
            ..Places::under(Path::new("/tmp/e"))
        };

        assert_eq!(
            forbidden(&places, home, &scratch(None)),
            Some(PathBuf::from(dir)),
            "{dir}"
        );
        assert_eq!(
            forbidden(&places, home, &Isolation::Installed),
            None,
            "{dir}"
        );
    }
}

#[test]
fn a_sibling_with_a_longer_name_is_not_forbidden() {
    let places = Places {
        root: "/h/Ensemblr-old".into(),
        config_dir: "/h/.config/ensemblr-old".into(),
        data_dir: "/h/.local/share/concierge-old".into(),
        socket: "/h/Library/Application Support/Ensemblr Old/daemon.sock".into(),
    };

    for isolation in [Isolation::Installed, scratch(Some("/run/user/1000"))] {
        assert_eq!(forbidden(&places, Path::new("/h"), &isolation), None);
    }
}

#[test]
fn a_resolved_protected_namespace_cannot_be_reached_by_its_physical_name() {
    let physical = Path::new("/physical/concierge");
    let places = Places {
        root: physical.join("new"),
        ..Places::under(Path::new("/tmp/e"))
    };
    let resolve = |path: &Path| {
        if path == Path::new("/h/.config/concierge") {
            physical.to_owned()
        } else {
            path.to_owned()
        }
    };

    assert_eq!(
        forbidden_resolved(&places, Path::new("/h"), &Isolation::Installed, resolve),
        Some(physical.join("new"))
    );
}

#[test]
fn a_resolved_installed_namespace_cannot_be_reached_by_its_physical_name_in_a_scratch_run() {
    let physical = Path::new("/physical/ensemblr");
    let places = Places {
        root: physical.join("new"),
        ..Places::under(Path::new("/tmp/e"))
    };
    let resolve = |path: &Path| {
        if path == Path::new("/h/Ensemblr") {
            physical.to_owned()
        } else {
            path.to_owned()
        }
    };

    assert_eq!(
        forbidden_resolved(&places, Path::new("/h"), &scratch(None), resolve),
        Some(physical.join("new"))
    );
}

#[test]
fn the_product_reads_only_its_own_variables() {
    let vars = [
        ("HOME", "/h"),
        ("XDG_RUNTIME_DIR", "/run"),
        ("ENSEMBLR_ROOT", "/owned"),
        ("ENSEMBLR_NEXT_ROOT", "/old-dev-only"),
    ];
    let places = resolve(
        &env_for(Channel::Release, &vars),
        Platform::Linux,
        Channel::Release,
    )
    .unwrap();
    assert_eq!(places.root, Path::new("/owned"));

    let defaults = resolve(&env(LINUX), Platform::Linux, Channel::Release).unwrap();
    assert_eq!(defaults.root, Path::new("/h/Ensemblr"));
    assert_eq!(defaults.config_dir, Path::new("/h/.config/ensemblr"));
    assert_eq!(
        defaults.socket,
        Path::new("/run/user/1000/ensemblr/daemon.sock")
    );
}

#[test]
fn the_places_variables_are_the_products_overrides() {
    assert_eq!(
        variables(Channel::Release),
        [
            "ENSEMBLR_DIRS",
            "ENSEMBLR_ROOT",
            "ENSEMBLR_CONFIG_DIR",
            "ENSEMBLR_DATA_DIR",
            "ENSEMBLR_SOCKET"
        ]
    );
    assert_eq!(VARIABLES, variables(Channel::Release));
}
