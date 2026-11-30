//! The narrow launch environment transmitted to the watchdog using native arguments.

use std::ffi::{OsStr, OsString};
use std::io;

use crate::App;

use super::host::Host;

/// Inherited settings used by the installed apps and their launchers.
const INHERITED: &[&str] = &[
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    "XDG_DATA_DIRS",
    "XDG_CONFIG_DIRS",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
    "APPIMAGE_EXTRACT_AND_RUN",
];

/// The exact instance overrides each daemon reads on startup.
fn resolved(app: App) -> &'static [&'static str] {
    match app {
        App::Ensemblr => &[
            "ENSEMBLR_ROOT",
            "ENSEMBLR_CONFIG_DIR",
            "ENSEMBLR_DATA_DIR",
            "ENSEMBLR_SOCKET",
        ],
        App::Concierge => &[
            "CONCIERGE_CONFIG_DIR",
            "CONCIERGE_DATA_DIR",
            "CONCIERGE_SOCKET",
        ],
    }
}

/// Combines the explicitly resolved paths with the supported inherited variables.
pub(super) fn capture(
    host: &dyn Host,
    app: App,
    paths: Vec<(OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    paths
        .into_iter()
        .filter(|(name, _)| resolved(app).iter().any(|key| name == OsStr::new(key)))
        .chain(
            INHERITED
                .iter()
                .filter_map(|&name| Some((name.into(), host.var(name)?))),
        )
        .collect()
}

/// Writes alternating names and native values, terminated by an empty name.
pub(super) fn write(args: &mut Vec<OsString>, env: &[(OsString, OsString)]) {
    args.extend(
        env.iter()
            .flat_map(|(name, value)| [name.clone(), value.clone()]),
    );
    args.push(OsString::new());
}

/// Reads the launch environment and refuses variables outside this app's allowlist.
pub(super) fn read(
    app: App,
    args: &mut impl Iterator<Item = OsString>,
) -> io::Result<Vec<(OsString, OsString)>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid watchdog environment");
    let mut env = Vec::new();
    loop {
        let name = args.next().ok_or_else(invalid)?;
        if name.is_empty() {
            return Ok(env);
        }
        if !resolved(app)
            .iter()
            .chain(INHERITED)
            .any(|key| name == OsStr::new(key))
            || env.iter().any(|(seen, _)| seen == &name)
        {
            return Err(invalid());
        }
        env.push((name, args.next().ok_or_else(invalid)?));
    }
}
