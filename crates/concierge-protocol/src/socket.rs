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
    /// The path given isn't absolute.
    #[error("{variable} must be an absolute path, not {value:?}")]
    Relative {
        /// The variable that held it.
        variable: &'static str,
        /// What it held.
        value: OsString,
    },
}

/// The daemon's socket: `CONCIERGE_SOCKET` when it's set, otherwise
/// `$XDG_RUNTIME_DIR/concierge/daemon.sock`.
///
/// `XDG_RUNTIME_DIR` belongs to the user alone and goes away when they log
/// out, so the socket never outlives the session it serves.
///
/// # Errors
///
/// [`SocketPathError`] when neither variable is set, or one holds a
/// relative path.
pub fn default_socket_path() -> Result<PathBuf, SocketPathError> {
    socket_path_from(env::var_os(SOCKET_VARIABLE), env::var_os("XDG_RUNTIME_DIR"))
}

fn socket_path_from(
    socket: Option<OsString>,
    runtime: Option<OsString>,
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
    let runtime = runtime
        .filter(|runtime| !runtime.is_empty())
        .ok_or(SocketPathError::NoRuntimeDirectory)?;
    Ok(absolute("XDG_RUNTIME_DIR", runtime)?
        .join("concierge")
        .join("daemon.sock"))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{SocketPathError, socket_path_from};

    #[test]
    fn the_socket_lives_in_a_directory_of_its_own_in_the_runtime_directory() {
        assert_eq!(
            socket_path_from(None, Some("/run/user/1000".into())),
            Ok(PathBuf::from("/run/user/1000/concierge/daemon.sock"))
        );
    }

    #[test]
    fn concierge_socket_wins_over_the_runtime_directory() {
        assert_eq!(
            socket_path_from(Some("/tmp/x.sock".into()), Some("/run/user/1000".into())),
            Ok(PathBuf::from("/tmp/x.sock"))
        );
    }

    #[test]
    fn no_runtime_directory_or_a_relative_one_gives_no_socket() {
        assert_eq!(
            socket_path_from(Some("".into()), None),
            Err(SocketPathError::NoRuntimeDirectory)
        );
        assert!(matches!(
            socket_path_from(None, Some("run/user".into())),
            Err(SocketPathError::Relative { .. })
        ));
    }
}
