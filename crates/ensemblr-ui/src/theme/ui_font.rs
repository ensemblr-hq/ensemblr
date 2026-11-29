//! The desktop's own UI font on Linux.
//!
//! The family is read once at start, synchronously, from the provider the
//! active desktop names (`XDG_CURRENT_DESKTOP`): KDE Plasma's `kdeglobals`
//! (a file read), or GNOME's `font-name` through `gsettings` on GNOME and its
//! relatives, and fontconfig's `sans-serif` match through `fc-match` behind
//! either and alone on any other desktop. A provider whose family the text
//! system lacks passes to the next, and a leftover config of another
//! desktop is never asked. The
//! XDG settings portal carries no font key, and a D-Bus client would pull an
//! async runtime into a start that has none yet, so a file read and at most
//! two short child processes are the least that is reliable on every desktop.
//!
//! The parsers are pure and build on every platform, so their tests run on
//! macOS too; only the reading is Linux's.

/// The family `kdeglobals`' `[General]` section names as `font=`, whose value
/// reads `Family,size,...`.
///
/// # Arguments
///
/// * `ini` - the whole file's text.
///
/// # Returns
///
/// The family, or `None` when there is no `[General]` `font=` line or its
/// family is empty.
#[cfg(any(target_os = "linux", test))]
pub(super) fn kde_general_font(ini: &str) -> Option<String> {
    let mut in_general = false;
    for line in ini.lines().map(str::trim) {
        if line.starts_with('[') {
            in_general = line == "[General]";
            continue;
        }
        if !in_general {
            continue;
        }
        let Some(value) = line.strip_prefix("font=") else {
            continue;
        };
        return first_family(value.split(',').next().unwrap_or_default());
    }
    None
}

/// The words a Pango font description puts between the family and the size.
#[cfg(any(target_os = "linux", test))]
const STYLE_WORDS: [&str; 12] = [
    "Regular",
    "Bold",
    "Italic",
    "Oblique",
    "Light",
    "Medium",
    "SemiBold",
    "Semi-Bold",
    "Condensed",
    "Thin",
    "Heavy",
    "Black",
];

/// The family in what `gsettings get org.gnome.desktop.interface font-name`
/// prints: a quoted Pango description such as `'Cantarell 11'` or
/// `'Adwaita Sans Bold 11'`.
///
/// # Arguments
///
/// * `value` - the command's output.
///
/// # Returns
///
/// The family with its quotes, size and style words dropped, or `None` when
/// nothing is left.
#[cfg(any(target_os = "linux", test))]
pub(super) fn gsettings_font_name(value: &str) -> Option<String> {
    let unquoted = value.trim().trim_matches(['\'', '"']);
    let mut words: Vec<&str> = unquoted.split_whitespace().collect();
    if words.last().is_some_and(|word| word.parse::<f32>().is_ok()) {
        words.pop();
    }
    while words.len() > 1 && words.last().is_some_and(|word| STYLE_WORDS.contains(word)) {
        words.pop();
    }
    first_family(&words.join(" "))
}

/// The family in what `fc-match -f '%{family[0]}' sans-serif` prints.
///
/// # Arguments
///
/// * `output` - the command's output.
///
/// # Returns
///
/// The first family it names, or `None` when it is empty.
#[cfg(any(target_os = "linux", test))]
pub(super) fn fc_match_family(output: &str) -> Option<String> {
    first_family(output.lines().next().unwrap_or_default())
}

/// The first family of a comma-separated list, trimmed.
///
/// # Returns
///
/// `None` when it is empty.
#[cfg(any(target_os = "linux", test))]
fn first_family(list: &str) -> Option<String> {
    let family = list.split(',').next().unwrap_or_default().trim();
    (!family.is_empty()).then(|| family.to_owned())
}

/// Where a desktop's UI font family can be read from.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Provider {
    /// Plasma's `kdeglobals`.
    KdeGlobals,
    /// GNOME's `font-name` setting.
    GnomeSettings,
    /// Cinnamon's `font-name` setting.
    CinnamonSettings,
    /// MATE's `font-name` setting.
    MateSettings,
    /// Fontconfig's `sans-serif`.
    Fontconfig,
}

/// The providers to ask on the desktop `desktop` names, in order: its own,
/// then fontconfig's.
///
/// A leftover `kdeglobals` on a GNOME session, or the other way round, never
/// answers for the wrong desktop.
///
/// # Arguments
///
/// * `desktop` - `XDG_CURRENT_DESKTOP`: a colon-separated list such as
///   `ubuntu:GNOME`, in any case.
///
/// # Returns
///
/// KDE asks `kdeglobals`; Cinnamon and MATE ask their own `gsettings`
/// schema; GNOME, Unity and Budgie ask GNOME's; anything else asks
/// fontconfig only.
#[cfg(any(target_os = "linux", test))]
pub(super) fn providers_for(desktop: &str) -> Vec<Provider> {
    let names: Vec<String> = desktop.split(':').map(str::to_ascii_uppercase).collect();
    let on = |wanted: &[&str]| names.iter().any(|name| wanted.contains(&name.as_str()));
    if on(&["KDE"]) {
        vec![Provider::KdeGlobals, Provider::Fontconfig]
    } else if on(&["X-CINNAMON", "CINNAMON"]) {
        vec![Provider::CinnamonSettings, Provider::Fontconfig]
    } else if on(&["MATE"]) {
        vec![Provider::MateSettings, Provider::Fontconfig]
    } else if on(&["GNOME", "UNITY", "BUDGIE"]) {
        vec![Provider::GnomeSettings, Provider::Fontconfig]
    } else {
        vec![Provider::Fontconfig]
    }
}

/// The `gsettings` schema whose `font-name` a provider reads.
///
/// # Returns
///
/// The schema, or `None` for a provider that isn't a `gsettings` one.
#[cfg(any(target_os = "linux", test))]
pub(super) const fn gsettings_schema(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::GnomeSettings => Some("org.gnome.desktop.interface"),
        Provider::CinnamonSettings => Some("org.cinnamon.desktop.interface"),
        Provider::MateSettings => Some("org.mate.interface"),
        Provider::KdeGlobals | Provider::Fontconfig => None,
    }
}

/// The first family `providers` name that `installed` accepts.
///
/// # Arguments
///
/// * `providers` - Who to ask, in order.
/// * `read` - A provider's family, if it names one.
/// * `installed` - Whether the text system has the family.
///
/// # Returns
///
/// The first accepted family; a provider whose family isn't installed passes
/// the turn to the next.
#[cfg(any(target_os = "linux", test))]
pub(super) fn first_installed(
    providers: &[Provider],
    mut read: impl FnMut(Provider) -> Option<String>,
    installed: impl Fn(&str) -> bool,
) -> Option<String> {
    providers
        .iter()
        .find_map(|provider| read(*provider).filter(|family| installed(family)))
}

#[cfg(target_os = "linux")]
pub(super) use linux::desktop_family;

/// The desktop's UI font family; there is none to read off Linux.
///
/// # Returns
///
/// Always `None`.
#[cfg(not(target_os = "linux"))]
pub(super) fn desktop_family(_installed: impl Fn(&str) -> bool) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;

    use super::{Provider, first_installed, gsettings_schema, providers_for};
    use std::process::{Command, Stdio};

    /// Where `kdeglobals` is: `$XDG_CONFIG_HOME` or `~/.config`.
    ///
    /// # Returns
    ///
    /// The file's path, or `None` when neither variable is set.
    fn kdeglobals() -> Option<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(config.join("kdeglobals"))
    }

    /// Runs `program` with `args`, stderr silenced.
    ///
    /// # Returns
    ///
    /// Its stdout when it exits successfully, else `None`.
    fn output_of(program: &str, args: &[&str]) -> Option<String> {
        let output = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .inspect_err(|error| tracing::debug!(%error, program, "couldn't ask for the UI font"))
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// The desktop's UI font family, from the providers its
    /// `XDG_CURRENT_DESKTOP` names ([`providers_for`]), the first whose
    /// family `installed` accepts.
    ///
    /// # Arguments
    ///
    /// * `installed` - Whether the text system has a family.
    ///
    /// # Returns
    ///
    /// The family, or `None`.
    pub(in crate::theme) fn desktop_family(installed: impl Fn(&str) -> bool) -> Option<String> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        first_installed(
            &providers_for(&desktop),
            |provider| match provider {
                Provider::KdeGlobals => kdeglobals()
                    .and_then(|path| std::fs::read_to_string(path).ok())
                    .and_then(|ini| super::kde_general_font(&ini)),
                Provider::GnomeSettings | Provider::CinnamonSettings | Provider::MateSettings => {
                    gsettings_schema(provider)
                        .and_then(|schema| output_of("gsettings", &["get", schema, "font-name"]))
                        .and_then(|value| super::gsettings_font_name(&value))
                }
                Provider::Fontconfig => {
                    output_of("fc-match", &["-f", "%{family[0]}", "sans-serif"])
                        .and_then(|value| super::fc_match_family(&value))
                }
            },
            installed,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Provider, fc_match_family, first_installed, gsettings_font_name, gsettings_schema,
        kde_general_font, providers_for,
    };

    #[test]
    fn plasma_names_its_family_before_the_first_comma() {
        let ini = "[General]\nColorScheme=BreezeDark\nfont=Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\nmenuFont=Other,10\n";
        assert_eq!(kde_general_font(ini).as_deref(), Some("Noto Sans"));
    }

    #[test]
    fn plasma_font_lines_outside_general_do_not_count() {
        let ini = "[WM]\nfont=Wrong,10\n[General]\nname=x\n";
        assert_eq!(kde_general_font(ini), None);
    }

    #[test]
    fn plasma_with_an_empty_family_has_none() {
        assert_eq!(kde_general_font("[General]\nfont=,10\n"), None);
    }

    #[test]
    fn gnome_drops_the_quotes_and_the_size() {
        assert_eq!(
            gsettings_font_name("'Cantarell 11'\n").as_deref(),
            Some("Cantarell")
        );
        assert_eq!(
            gsettings_font_name("'Adwaita Sans 11.5'").as_deref(),
            Some("Adwaita Sans")
        );
    }

    #[test]
    fn gnome_drops_style_words_but_keeps_multi_word_families() {
        assert_eq!(
            gsettings_font_name("'Noto Sans Bold 10'").as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(
            gsettings_font_name("'Ubuntu Sans 11'").as_deref(),
            Some("Ubuntu Sans")
        );
    }

    #[test]
    fn gnome_with_only_a_style_word_keeps_it_as_the_family() {
        assert_eq!(
            gsettings_font_name("'Regular 11'").as_deref(),
            Some("Regular")
        );
        assert_eq!(gsettings_font_name("''"), None);
    }

    #[test]
    fn fontconfig_gives_its_first_family() {
        assert_eq!(
            fc_match_family("DejaVu Sans,DejaVu Sans Condensed\nignored").as_deref(),
            Some("DejaVu Sans")
        );
        assert_eq!(fc_match_family(""), None);
    }

    #[test]
    fn each_desktop_asks_its_own_provider_then_fontconfig() {
        use Provider::{CinnamonSettings, Fontconfig, GnomeSettings, KdeGlobals, MateSettings};
        assert_eq!(providers_for("KDE"), [KdeGlobals, Fontconfig]);
        assert_eq!(providers_for("ubuntu:GNOME"), [GnomeSettings, Fontconfig]);
        assert_eq!(providers_for("X-Cinnamon"), [CinnamonSettings, Fontconfig]);
        assert_eq!(providers_for("MATE"), [MateSettings, Fontconfig]);
        for desktop in ["Unity", "Budgie:GNOME"] {
            assert_eq!(
                providers_for(desktop),
                [GnomeSettings, Fontconfig],
                "{desktop}"
            );
        }
        assert_eq!(providers_for("sway"), [Fontconfig]);
        assert_eq!(providers_for(""), [Fontconfig]);
    }

    #[test]
    fn a_gnome_session_ignores_a_leftover_plasma_font() {
        let providers = providers_for("GNOME");
        let family = first_installed(
            &providers,
            |provider| match provider {
                Provider::KdeGlobals => Some("Noto Sans".to_owned()),
                Provider::GnomeSettings => Some("Cantarell".to_owned()),
                Provider::CinnamonSettings | Provider::MateSettings => Some("Wrong".to_owned()),
                Provider::Fontconfig => Some("DejaVu Sans".to_owned()),
            },
            |_| true,
        );
        assert_eq!(family.as_deref(), Some("Cantarell"));
    }

    #[test]
    fn a_provider_whose_family_is_not_installed_passes_to_fontconfig() {
        let providers = providers_for("KDE");
        let family = first_installed(
            &providers,
            |provider| match provider {
                Provider::KdeGlobals => Some("Missing Sans".to_owned()),
                Provider::GnomeSettings | Provider::CinnamonSettings | Provider::MateSettings => {
                    Some("Cantarell".to_owned())
                }
                Provider::Fontconfig => Some("DejaVu Sans".to_owned()),
            },
            |family| family != "Missing Sans",
        );
        assert_eq!(family.as_deref(), Some("DejaVu Sans"));
        assert_eq!(first_installed(&providers, |_| None, |_| true), None);
    }

    #[test]
    fn cinnamon_and_mate_read_their_own_schema_not_gnomes() {
        assert_eq!(
            gsettings_schema(Provider::CinnamonSettings),
            Some("org.cinnamon.desktop.interface")
        );
        assert_eq!(
            gsettings_schema(Provider::MateSettings),
            Some("org.mate.interface")
        );
        assert_eq!(
            gsettings_schema(Provider::GnomeSettings),
            Some("org.gnome.desktop.interface")
        );
        assert_eq!(gsettings_schema(Provider::Fontconfig), None);
    }

    #[test]
    fn a_desktop_that_names_inter_stops_the_search_there() {
        let providers = providers_for("GNOME");
        let family = first_installed(
            &providers,
            |provider| match provider {
                Provider::GnomeSettings => Some("Inter".to_owned()),
                _ => Some("DejaVu Sans".to_owned()),
            },
            |_| true,
        );
        assert_eq!(family.as_deref(), Some("Inter"));
    }
}
