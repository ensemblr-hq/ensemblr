use std::path::Path;
use std::time::Duration;

use super::{
    ControlTiming, Source, app_measures, app_refresh_hz, control_timing, profile_of, scenario,
    source_is_stable,
};
use crate::app::{AppReport, AppWindow};
use crate::{AppInfo, Machine, Options, Scenario, Screen};

fn options() -> Options {
    Options {
        scripts: "/x/scripts".into(),
        ..Options::default()
    }
}

#[test]
fn the_soak_and_the_window_overrides_reshape_the_scenario() {
    let soak = scenario(&Options {
        soak: true,
        warm_up: Some(Duration::from_secs(2)),
        idle: Some(Duration::from_secs(3)),
        ..options()
    })
    .unwrap();

    assert_eq!(soak.warm_up, Duration::from_secs(2));
    assert_eq!(soak.load, Scenario::SOAK_LOAD);
    assert_eq!(soak.idle, Duration::from_secs(3));
    assert_eq!(scenario(&options()).unwrap(), Scenario::FULL);
}

#[test]
fn the_soak_keeps_its_warm_up_without_an_override() {
    let soak = scenario(&Options {
        soak: true,
        ..options()
    })
    .unwrap();

    assert_eq!(soak.warm_up, Scenario::SOAK_WARM_UP);
}

#[test]
fn a_soak_prepares_control_agents_before_warm_up() {
    assert_eq!(control_timing(true), ControlTiming::BeforeWarmUp);
}

#[test]
fn a_regular_run_starts_control_agents_at_load() {
    assert_eq!(control_timing(false), ControlTiming::AtLoad);
}

#[test]
fn a_run_that_could_measure_nothing_is_refused() {
    assert!(scenario(&Options::default()).is_err(), "relative scripts");
    assert!(
        scenario(&Options {
            rate: 0.0,
            ..options()
        })
        .is_err()
    );
    assert!(
        scenario(&Options {
            rate: f64::NAN,
            ..options()
        })
        .is_err()
    );
    let empty = Scenario {
        sessions_per_workspace: 0,
        ..Scenario::GATE
    };
    assert!(
        scenario(&Options {
            scenario: empty,
            ..options()
        })
        .is_err()
    );
    assert!(
        scenario(&Options {
            load: Some(Duration::ZERO),
            ..options()
        })
        .is_err()
    );
    assert!(
        scenario(&Options {
            warm_up: Some(Duration::ZERO),
            ..options()
        })
        .is_err()
    );
}

#[test]
fn an_app_requires_a_real_display_refresh_rate() {
    let with_app = Options {
        app: Some("/x/ensemblr-app".into()),
        ..options()
    };

    let error = app_refresh_hz(&with_app, &Machine::default()).unwrap_err();
    assert!(error.to_string().contains("pass --refresh-hz"), "{error}");

    let machine = Machine {
        displays: vec![Screen {
            name: "Built-in Display".to_owned(),
            width: 3024,
            height: 1964,
            refresh_hz: 120.0,
        }],
        ..Machine::default()
    };
    assert_eq!(app_refresh_hz(&with_app, &machine).unwrap(), Some(120.0));
    assert_eq!(
        app_refresh_hz(&options(), &Machine::default()).unwrap(),
        None
    );
}

#[test]
fn the_profile_is_the_binarys_folder() {
    assert_eq!(
        profile_of(Path::new("target/release/ensemblr-daemon")),
        "release"
    );
    assert_eq!(profile_of(Path::new("ensemblr-daemon")), "unknown");
}

#[test]
fn a_run_refuses_a_checkout_that_changes_while_measured() {
    let clean = Source {
        commit: "before".to_owned(),
        dirty: false,
    };
    assert_eq!(source_is_stable(clean.clone(), &clean).unwrap(), clean);

    for changed in [
        Source {
            commit: "after".to_owned(),
            dirty: false,
        },
        Source {
            commit: "before".to_owned(),
            dirty: true,
        },
    ] {
        let error = source_is_stable(clean.clone(), &changed).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("checkout changed while measuring"),
            "{error}"
        );
    }
}

#[test]
fn an_app_report_without_phases_is_an_error_not_a_pass() {
    let app = AppInfo {
        cold_starts_ms: Vec::new(),
        report: AppReport {
            interactive_at_monotonic_ns: 0,
            window: AppWindow {
                width: 1.0,
                height: 1.0,
                scale: 1.0,
            },
            phases: Vec::new(),
        },
        cpu_by_stream: Vec::new(),
        rss_peak_mb: 0.0,
        cpu_idle: 0.0,
        cpu_hidden_terminals: 0.0,
        rss_growth: None,
        rss_series: Vec::new(),
    };

    let error = app_measures(&app, 0.0).unwrap_err();
    assert!(error.to_string().contains("was measured"), "{error}");
}
