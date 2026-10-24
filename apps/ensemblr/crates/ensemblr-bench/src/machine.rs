//! The machine a run measured on (ADR 0108: CPU, RAM, GPU, kernel and
//! display refresh rate), best effort: what can't be read is `unknown`.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::proc::kib_field;
use crate::report::{Machine, Screen};
use crate::setup::command;

/// What a field is when the machine doesn't say.
const UNKNOWN: &str = "unknown";

/// The machine, with `refresh_hz` as its one display when none can be
/// found.
pub(crate) fn gather(refresh_hz: Option<f64>) -> Machine {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let (cpu, threads) = cpu(&cpuinfo);
    let mut displays = run("kscreen-doctor", &["-j"])
        .map(|json| kscreen(&json))
        .unwrap_or_default();
    if displays.is_empty() {
        displays = run("xrandr", &["--current"])
            .map(|out| xrandr(&out))
            .unwrap_or_default();
    }
    if displays.is_empty() {
        displays.extend(refresh_hz.map(|refresh_hz| Screen {
            name: "--refresh-hz".to_owned(),
            width: 0,
            height: 0,
            refresh_hz,
        }));
    }
    Machine {
        cpu,
        threads,
        ram_bytes: fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|meminfo| kib_field(&meminfo, "MemTotal"))
            .unwrap_or_default(),
        gpu: gpu(),
        kernel: fs::read_to_string("/proc/sys/kernel/osrelease")
            .map_or_else(|_| UNKNOWN.to_owned(), |release| release.trim().to_owned()),
        displays,
        rustc: run("rustc", &["-V"])
            .map_or_else(|| UNKNOWN.to_owned(), |out| out.trim().to_owned()),
    }
}

/// The checkout's commit, and whether it has changes the commit doesn't
/// hold.
pub(crate) fn commit() -> (String, bool) {
    let head = run("git", &["rev-parse", "HEAD"]).map(|out| out.trim().to_owned());
    let dirty = run("git", &["status", "--porcelain"]).is_some_and(|out| !out.trim().is_empty());
    (head.unwrap_or_else(|| UNKNOWN.to_owned()), dirty)
}

/// What `program args` prints, if it ran and succeeded.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = command(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The first `model name` in `/proc/cpuinfo`, and how many processors it
/// lists.
fn cpu(cpuinfo: &str) -> (String, u32) {
    let field = |line: &str, name: &str| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name).then(|| value.trim().to_owned())
    };
    let model = cpuinfo.lines().find_map(|line| field(line, "model name"));
    let threads = cpuinfo
        .lines()
        .filter(|line| field(line, "processor").is_some())
        .count();
    (
        model.unwrap_or_else(|| UNKNOWN.to_owned()),
        u32::try_from(threads).unwrap_or(u32::MAX),
    )
}

/// Every display controller (VGA and 3D), from `lspci`, else the DRM
/// cards' drivers and PCI ids.
fn gpu() -> String {
    let mut gpus: Vec<String> = ["::0300", "::0302"]
        .iter()
        .filter_map(|class| run("lspci", &["-mm", "-d", class]))
        .flat_map(|out| lspci(&out))
        .collect();
    if gpus.is_empty() {
        gpus = drm_cards(Path::new("/sys/class/drm"));
    }
    if gpus.is_empty() {
        return UNKNOWN.to_owned();
    }
    gpus.join("; ")
}

/// Vendor and device of each line of `lspci -mm`: `03:00.0 "VGA
/// compatible controller" "Advanced Micro Devices, Inc. [AMD/ATI]" "Navi
/// 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]" …`.
fn lspci(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|line| {
            // The quoted fields are the odd pieces between quotes.
            let quoted: Vec<_> = line.split('"').skip(1).step_by(2).collect();
            Some(format!("{} {}", quoted.get(1)?, quoted.get(2)?))
        })
        .collect()
}

/// `amdgpu 1002:744C`, for each DRM card's `device/uevent`.
fn drm_cards(drm: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut cards: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("card") && !name.contains('-')
        })
        .filter_map(|entry| fs::read_to_string(entry.path().join("device/uevent")).ok())
        .filter_map(|uevent| {
            let value = |key: &str| {
                uevent
                    .lines()
                    .find_map(|line| line.strip_prefix(key))
                    .map(str::to_owned)
            };
            Some(format!("{} {}", value("DRIVER=")?, value("PCI_ID=")?))
        })
        .collect();
    cards.sort();
    cards.dedup();
    cards
}

/// What `kscreen-doctor -j` (KDE) says, the parts read.
#[derive(Debug, Deserialize)]
struct Kscreen {
    outputs: Vec<Output>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    name: String,
    enabled: bool,
    current_mode_id: String,
    modes: Vec<Mode>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mode {
    id: String,
    refresh_rate: f64,
    size: Size,
}

#[derive(Debug, Deserialize)]
struct Size {
    width: u32,
    height: u32,
}

/// The enabled outputs of `kscreen-doctor -j`, each at its current mode.
fn kscreen(json: &str) -> Vec<Screen> {
    let Ok(kscreen) = serde_json::from_str::<Kscreen>(json) else {
        return Vec::new();
    };
    kscreen
        .outputs
        .into_iter()
        .filter(|output| output.enabled)
        .filter_map(|output| {
            let mode = output
                .modes
                .into_iter()
                .find(|mode| mode.id == output.current_mode_id)?;
            Some(Screen {
                name: output.name,
                width: mode.size.width,
                height: mode.size.height,
                refresh_hz: mode.refresh_rate,
            })
        })
        .collect()
}

/// The connected outputs of `xrandr --current`, each at the mode marked
/// `*`: `DP-1 connected …` then `   3840x2160    143.99*+  60.00`.
fn xrandr(out: &str) -> Vec<Screen> {
    let mut screens = Vec::new();
    let mut output = None;
    for line in out.lines() {
        if !line.starts_with(' ') {
            output = line
                .split_once(" connected")
                .map(|(name, _)| name.to_owned());
            continue;
        }
        let Some(name) = &output else { continue };
        let mut fields = line.split_whitespace();
        let Some((width, height)) = fields.next().and_then(|mode| mode.split_once('x')) else {
            continue;
        };
        let current = fields.find(|rate| rate.contains('*'));
        if let Some(rate) = current.and_then(|rate| rate.trim_end_matches(['*', '+']).parse().ok())
        {
            screens.push(Screen {
                name: name.clone(),
                width: width.parse().unwrap_or_default(),
                height: height.parse().unwrap_or_default(),
                refresh_hz: rate,
            });
        }
    }
    screens
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{cpu, drm_cards, kscreen, lspci, xrandr};
    use crate::proc::kib_field;
    use crate::report::Screen;

    #[test]
    fn the_cpu_is_its_first_model_name_and_its_processors() {
        let cpuinfo = "processor\t: 0\nmodel name\t: 12th Gen Intel(R) Core(TM) i9-12900K\n\n\
                       processor\t: 1\nmodel name\t: 12th Gen Intel(R) Core(TM) i9-12900K\n";

        assert_eq!(
            cpu(cpuinfo),
            ("12th Gen Intel(R) Core(TM) i9-12900K".to_owned(), 2)
        );
        assert_eq!(cpu(""), ("unknown".to_owned(), 0));
    }

    #[test]
    fn ram_is_memtotal_in_bytes() {
        assert_eq!(
            kib_field("MemTotal:       65536000 kB\nMemFree: 1 kB\n", "MemTotal"),
            Some(65_536_000 * 1024)
        );
    }

    #[test]
    fn lspci_gives_vendor_and_device() {
        let out = "03:00.0 \"VGA compatible controller\" \"Advanced Micro Devices, Inc. [AMD/ATI]\" \
                   \"Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]\" -rc8 -p00 \"Sapphire\" \"NITRO+\"\n";

        assert_eq!(
            lspci(out),
            [
                "Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]"
            ]
        );
    }

    #[test]
    fn without_lspci_the_drm_cards_name_their_driver() {
        let drm = tempfile::tempdir().unwrap();
        for card in ["card1", "card1-DP-1"] {
            fs::create_dir_all(drm.path().join(card).join("device")).unwrap();
            fs::write(
                drm.path().join(card).join("device/uevent"),
                "DRIVER=amdgpu\nPCI_CLASS=30000\nPCI_ID=1002:744C\n",
            )
            .unwrap();
        }

        assert_eq!(drm_cards(drm.path()), ["amdgpu 1002:744C"]);
    }

    #[test]
    fn kscreen_lists_enabled_outputs_at_their_current_mode() {
        let json = r#"{"outputs": [
            {"name": "DP-1", "enabled": true, "currentModeId": "1", "modes": [
                {"id": "1", "refreshRate": 143.99899291992188, "size": {"width": 3840, "height": 2160}},
                {"id": "10", "refreshRate": 60, "size": {"width": 1280, "height": 720}}]},
            {"name": "HDMI-A-1", "enabled": false, "currentModeId": "2", "modes": []}]}"#;

        assert_eq!(
            kscreen(json),
            [Screen {
                name: "DP-1".to_owned(),
                width: 3840,
                height: 2160,
                refresh_hz: 143.998_992_919_921_88,
            }]
        );
        assert_eq!(kscreen("not json"), Vec::<Screen>::new());
    }

    #[test]
    fn xrandr_lists_connected_outputs_at_their_starred_mode() {
        let out = "Screen 0: minimum 8 x 8, current 3840 x 2160\n\
                   DP-1 connected primary 3840x2160+0+0 (normal) 600mm x 340mm\n\
                   \x20  3840x2160    143.99*+  60.00 \n\
                   \x20  1920x1080     60.00 \n\
                   HDMI-1 disconnected (normal)\n\
                   \x20  1280x720      60.00 \n";

        assert_eq!(
            xrandr(out),
            [Screen {
                name: "DP-1".to_owned(),
                width: 3840,
                height: 2160,
                refresh_hz: 143.99,
            }]
        );
    }
}
