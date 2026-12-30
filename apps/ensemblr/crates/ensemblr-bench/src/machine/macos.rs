//! macOS machine discovery.

use serde::Deserialize;

use super::{UNKNOWN, architecture, run};
use crate::report::{Machine, Screen};

pub(super) fn gather(refresh_hz: Option<f64>) -> Machine {
    let profile = run(
        "/usr/sbin/system_profiler",
        &["SPDisplaysDataType", "-json", "-detailLevel", "mini"],
    )
    .map(|json| displays(&json, refresh_hz))
    .unwrap_or_default();
    Machine {
        platform: "macOS".to_owned(),
        architecture: architecture(),
        os_version: field("/usr/bin/sw_vers", &["-productVersion"]),
        cpu: sysctl("machdep.cpu.brand_string")
            .or_else(|| sysctl("hw.model"))
            .unwrap_or_else(|| UNKNOWN.to_owned()),
        threads: sysctl("hw.logicalcpu")
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
        ram_bytes: sysctl("hw.memsize")
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
        gpu: if profile.gpu.is_empty() {
            UNKNOWN.to_owned()
        } else {
            profile.gpu
        },
        kernel: sysctl("kern.osrelease").unwrap_or_else(|| UNKNOWN.to_owned()),
        displays: profile.screens,
        rustc: field("rustc", &["-V"]),
    }
}

fn sysctl(name: &str) -> Option<String> {
    run("/usr/sbin/sysctl", &["-n", name]).map(|value| value.trim().to_owned())
}

fn field(program: &str, args: &[&str]) -> String {
    run(program, args).map_or_else(|| UNKNOWN.to_owned(), |value| value.trim().to_owned())
}

#[derive(Debug, Default, PartialEq)]
struct DisplayProfile {
    gpu: String,
    screens: Vec<Screen>,
}

#[derive(Debug, Default, Deserialize)]
struct SystemProfiler {
    #[serde(rename = "SPDisplaysDataType", default)]
    gpus: Vec<Gpu>,
}

#[derive(Debug, Default, Deserialize)]
struct Gpu {
    #[serde(rename = "_name", default)]
    name: String,
    #[serde(rename = "sppci_model", default)]
    model: String,
    #[serde(rename = "spdisplays_ndrvs", default)]
    displays: Vec<Display>,
}

#[derive(Debug, Default, Deserialize)]
struct Display {
    #[serde(rename = "_name", default)]
    name: String,
    /// The mode, with its rate; a Mac's built-in display has it only as
    /// [`Self::built_in_resolution`].
    #[serde(rename = "spdisplays_resolution", default)]
    resolution: String,
    #[serde(rename = "_spdisplays_resolution", default)]
    built_in_resolution: String,
    #[serde(rename = "_spdisplays_pixels", default)]
    pixels: String,
    #[serde(rename = "spdisplays_online", default)]
    online: String,
}

fn displays(json: &str, refresh_hz: Option<f64>) -> DisplayProfile {
    let Ok(profile) = serde_json::from_str::<SystemProfiler>(json) else {
        return DisplayProfile::default();
    };
    let mut gpus: Vec<_> = profile
        .gpus
        .iter()
        .map(|gpu| {
            if gpu.model.is_empty() {
                gpu.name.clone()
            } else {
                gpu.model.clone()
            }
        })
        .filter(|name| !name.is_empty())
        .collect();
    gpus.sort();
    gpus.dedup();
    let screens = profile
        .gpus
        .into_iter()
        .flat_map(|gpu| gpu.displays)
        .filter(|display| display.online != "spdisplays_no")
        .map(|display| {
            let (width, height, measured_refresh) = resolution(&display.resolution)
                .or_else(|| resolution(&display.built_in_resolution))
                .or_else(|| {
                    resolution(&display.pixels).map(|(width, height, _)| (width, height, None))
                })
                .unwrap_or_default();
            Screen {
                name: if display.name.is_empty() {
                    UNKNOWN.to_owned()
                } else {
                    display.name
                },
                width,
                height,
                refresh_hz: measured_refresh.or(refresh_hz).unwrap_or_default(),
            }
        })
        .collect();
    DisplayProfile {
        gpu: gpus.join("; "),
        screens,
    }
}

fn resolution(text: &str) -> Option<(u32, u32, Option<f64>)> {
    let (size, refresh) = text
        .split_once('@')
        .map_or((text, None), |(size, refresh)| (size, Some(refresh)));
    let (width, height) = size.split_once('x')?;
    let refresh_hz = refresh.and_then(|refresh| {
        refresh
            .trim()
            .split_ascii_whitespace()
            .next()?
            .trim_end_matches("Hz")
            .parse()
            .ok()
    });
    Some((
        width.trim().parse().ok()?,
        height.trim().parse().ok()?,
        refresh_hz,
    ))
}

#[cfg(test)]
mod tests {
    use super::{DisplayProfile, displays};
    use crate::report::Screen;

    const PROFILE: &str = r#"{
      "SPDisplaysDataType": [{
        "_name": "Apple M4 Pro",
        "sppci_model": "Apple M4 Pro",
        "spdisplays_ndrvs": [{
          "_name": "EM160",
          "spdisplays_online": "spdisplays_yes",
          "spdisplays_resolution": "1440 x 900 @ 120.00Hz"
        }]
      }]
    }"#;

    #[test]
    fn system_profiler_names_the_gpu_display_mode_and_refresh() {
        assert_eq!(
            displays(PROFILE, None),
            DisplayProfile {
                gpu: "Apple M4 Pro".to_owned(),
                screens: vec![Screen {
                    name: "EM160".to_owned(),
                    width: 1440,
                    height: 900,
                    refresh_hz: 120.0,
                }],
            }
        );
    }

    /// What an M1 Pro's `system_profiler` says of its own display.
    #[test]
    fn a_built_in_display_tells_its_refresh_under_another_name() {
        let built_in = PROFILE
            .replace("\"spdisplays_resolution\"", "\"_spdisplays_resolution\"")
            .replace("EM160", "Color LCD");

        let screens = displays(&built_in, None).screens;

        assert_eq!(screens[0].name, "Color LCD");
        assert_eq!(screens[0].refresh_hz, 120.0);
    }

    #[test]
    fn an_override_fills_only_a_refresh_the_system_did_not_report() {
        let without_refresh = PROFILE.replace(" @ 120.00Hz", "");
        assert_eq!(
            displays(&without_refresh, Some(75.0)).screens[0].refresh_hz,
            75.0
        );
        assert_eq!(displays(PROFILE, Some(75.0)).screens[0].refresh_hz, 120.0);
    }

    #[test]
    fn malformed_or_partial_profiler_json_is_empty() {
        assert_eq!(displays("not json", Some(60.0)), DisplayProfile::default());
        assert_eq!(displays("{}", None), DisplayProfile::default());
    }
}
