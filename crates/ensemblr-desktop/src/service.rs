//! Running one service-manager command without a shell.

use std::io;
use std::process::{Command, ExitStatus};

/// Why a service-manager command did not complete successfully.
#[derive(Debug)]
pub enum CommandError {
    /// The executable could not be started.
    Start {
        /// The executable path.
        program: String,
        /// The operating-system failure.
        source: io::Error,
    },
    /// The command exited unsuccessfully without an error message.
    Silent {
        /// The executable path.
        program: String,
        /// Its exit status.
        status: ExitStatus,
    },
    /// The command explained its unsuccessful exit on standard error.
    Explained(String),
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start { program, source } => write!(formatter, "{program} didn't run: {source}"),
            Self::Silent { program, status } => write!(formatter, "{program} failed: {status}"),
            Self::Explained(said) => formatter.write_str(said),
        }
    }
}

impl std::error::Error for CommandError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start { source, .. } => Some(source),
            Self::Silent { .. } | Self::Explained(_) => None,
        }
    }
}

/// Runs `program` directly with `arguments`, preserving a failed command's
/// trimmed standard error as its message.
///
/// # Errors
///
/// [`CommandError`] says whether the program did not start, exited silently,
/// or explained its failure on standard error.
pub fn run(program: &str, arguments: &[&str]) -> Result<(), CommandError> {
    output(program, arguments).map(drop)
}

/// Runs `program` like [`run`] and answers its standard output.
///
/// # Errors
///
/// The same as [`run`].
pub fn output(program: &str, arguments: &[&str]) -> Result<String, CommandError> {
    let output = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|source| CommandError::Start {
            program: program.to_owned(),
            source,
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = said.trim();
    if said.is_empty() {
        Err(CommandError::Silent {
            program: program.to_owned(),
            status: output.status,
        })
    } else {
        Err(CommandError::Explained(said.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::{output, run};

    #[test]
    fn a_successful_command_answers_its_standard_output() {
        assert_eq!(output("sh", &["-c", "echo loaded"]).unwrap(), "loaded\n");
    }

    #[test]
    fn a_failed_command_preserves_stderr_or_its_status() {
        assert_eq!(
            run("sh", &["-c", "echo 'Unit not found.' >&2; exit 5"])
                .unwrap_err()
                .to_string(),
            "Unit not found."
        );
        assert!(
            run("sh", &["-c", "exit 3"])
                .unwrap_err()
                .to_string()
                .starts_with("sh failed:")
        );
    }
}
