//! Where the daemon's socket is.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// The environment variable that points clients and the daemon at another
/// socket, such as a second daemon for development.
pub const SOCKET_VARIABLE: &str = "CONCIERGE_SOCKET";

/// Why there's no socket path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SocketPathError {
    /// Neither `CONCIERGE_SOCKET` nor `XDG_RUNTIME_DIR` is set.
    #[error("XDG_RUNTIME_DIR isn't set, so there's nowhere to put the daemon's socket")]
    NoRuntimeDirectory,
    /// On macOS: neither `CONCIERGE_SOCKET` nor `HOME` is set.
    #[error("HOME isn't set, so there's nowhere to put the daemon's socket")]
    NoHome,
    /// The path given isn't absolute.
    #[error("{variable} must be an absolute path, not {value:?}")]
    Relative {
        /// The variable that held it.
        variable: &'static str,
        /// What it held.
        value: OsString,
    },
}

/// The directory a platform puts the socket under when `CONCIERGE_SOCKET`
/// doesn't say.
struct Base {
    /// The variable that holds it.
    variable: &'static str,
    /// The socket's path below it.
    below: &'static [&'static str],
    /// What's wrong when the variable isn't set.
    missing: SocketPathError,
}

/// Linux: `$XDG_RUNTIME_DIR/concierge/daemon.sock`.
const LINUX: Base = Base {
    variable: "XDG_RUNTIME_DIR",
    below: &["concierge", "daemon.sock"],
    missing: SocketPathError::NoRuntimeDirectory,
};

/// macOS: `daemon.sock` in the daemon's data directory,
/// `~/Library/Application Support/Concierge`.
const MACOS: Base = Base {
    variable: "HOME",
    below: &["Library", "Application Support", "Concierge", "daemon.sock"],
    missing: SocketPathError::NoHome,
};

/// This platform's [`Base`].
const BASE: Base = if cfg!(target_os = "macos") {
    MACOS
} else {
    LINUX
};

/// The daemon's socket: `CONCIERGE_SOCKET` when it's set, otherwise
/// `$XDG_RUNTIME_DIR/concierge/daemon.sock` on Linux and
/// `~/Library/Application Support/Concierge/daemon.sock` on macOS.
///
/// `XDG_RUNTIME_DIR` belongs to the user alone and goes away when they log
/// out, so the socket never outlives the session it serves. macOS has no
/// such directory for a launchd agent; the daemon makes its own private and
/// clears a stale socket when it starts.
///
/// # Errors
///
/// [`SocketPathError`] when neither variable is set, or one holds a
/// relative path.
pub fn default_socket_path() -> Result<PathBuf, SocketPathError> {
    socket_path_from(
        env::var_os(SOCKET_VARIABLE),
        &BASE,
        env::var_os(BASE.variable),
    )
}

fn socket_path_from(
    socket: Option<OsString>,
    base: &Base,
    directory: Option<OsString>,
) -> Result<PathBuf, SocketPathError> {
    let absolute = |variable: &'static str, value: OsString| {
        let path = PathBuf::from(&value);
        if path.is_absolute() {
            Ok(path)
        } else {
            Err(SocketPathError::Relative { variable, value })
        }
    };
    if let Some(socket) = socket.filter(|socket| !socket.is_empty()) {
        return absolute(SOCKET_VARIABLE, socket);
    }
    let directory = directory
        .filter(|directory| !directory.is_empty())
        .ok_or_else(|| base.missing.clone())?;
    let mut path = absolute(base.variable, directory)?;
    path.extend(base.below);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{LINUX, MACOS, SocketPathError, socket_path_from};

    #[test]
    fn the_socket_lives_in_a_directory_of_its_own_in_the_runtime_directory() {
        assert_eq!(
            socket_path_from(None, &LINUX, Some("/run/user/1000".into())),
            Ok(PathBuf::from("/run/user/1000/concierge/daemon.sock"))
        );
    }

    #[test]
    fn on_macos_the_socket_lives_in_the_data_directory() {
        assert_eq!(
            socket_path_from(None, &MACOS, Some("/Users/ada".into())),
            Ok(PathBuf::from(
                "/Users/ada/Library/Application Support/Concierge/daemon.sock"
            ))
        );
    }

    #[test]
    fn the_macos_sockets_fit_in_sun_path_for_a_long_user_name() {
        // `sun_path` holds 104 bytes on macOS, its terminating NUL included.
        let home = format!("/Users/{}", "a".repeat(32));
        let socket = socket_path_from(None, &MACOS, Some(home.into())).unwrap();
        let computer_use = socket.with_file_name("computer-use.sock");

        for path in [socket, computer_use] {
            assert!(path.as_os_str().len() < 104, "{}", path.display());
        }
    }

    #[test]
    fn concierge_socket_wins_over_the_runtime_directory() {
        for base in [&LINUX, &MACOS] {
            assert_eq!(
                socket_path_from(
                    Some("/tmp/x.sock".into()),
                    base,
                    Some("/run/user/1000".into())
                ),
                Ok(PathBuf::from("/tmp/x.sock"))
            );
        }
    }

    #[test]
    fn no_runtime_directory_or_a_relative_one_gives_no_socket() {
        assert_eq!(
            socket_path_from(Some("".into()), &LINUX, None),
            Err(SocketPathError::NoRuntimeDirectory)
        );
        assert!(matches!(
            socket_path_from(None, &LINUX, Some("run/user".into())),
            Err(SocketPathError::Relative { .. })
        ));
    }

    #[test]
    fn on_macos_no_home_or_a_relative_one_gives_no_socket() {
        assert_eq!(
            socket_path_from(None, &MACOS, Some("".into())),
            Err(SocketPathError::NoHome)
        );
        assert!(matches!(
            socket_path_from(None, &MACOS, Some("Users/ada".into())),
            Err(SocketPathError::Relative {
                variable: "HOME",
                ..
            })
        ));
    }
}
