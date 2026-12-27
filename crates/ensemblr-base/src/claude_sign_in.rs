//! Why a sign-in to Claude Code failed, as data: a daemon sends it, and the
//! app words it in the user's language.

use std::fmt;

/// Why `claude auth login`, started for the user, didn't sign in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "why", rename_all = "snake_case"))]
pub enum ClaudeSignInFailure {
    /// Its program is nowhere the search looked.
    NotFound {
        /// The program's name, such as `claude`.
        program: String,
        /// How many directories were searched.
        directories: usize,
    },
    /// Its program couldn't be run.
    NotLaunched {
        /// The program's file.
        program: String,
        /// What went wrong, in the system's words.
        detail: String,
    },
    /// It ended without signing in.
    Ended {
        /// Its exit code; `None` when it was stopped.
        code: Option<i32>,
        /// The last it printed, on one line; empty when it said nothing.
        said: String,
    },
    /// Nobody finished in the browser in time.
    TimedOut {
        /// How long it waited.
        minutes: u64,
    },
    /// The daemon can't tell how it ended.
    LostTrack {
        /// What went wrong, in the system's words.
        detail: String,
    },
}

/// The failure in English, for the CLIs and the logs.
impl fmt::Display for ClaudeSignInFailure {
    /// Writes the failure to `f` as one or two sentences.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound {
                program,
                directories,
            } => {
                let noun = if *directories == 1 {
                    "directory"
                } else {
                    "directories"
                };
                write!(f, "Couldn't find {program} in {directories} {noun}.")
            }
            Self::NotLaunched { program, detail } => {
                write!(f, "Couldn't run {program}: {detail}")
            }
            Self::Ended { code, said } => {
                f.write_str("Sign-in didn't finish. Try again. (claude auth login")?;
                match code {
                    Some(code) => write!(f, ", exit code {code}")?,
                    None => f.write_str(" was stopped")?,
                }
                if !said.is_empty() {
                    write!(f, ": {said}")?;
                }
                f.write_str(")")
            }
            Self::TimedOut { minutes } => write!(
                f,
                "Nobody finished signing in within {minutes} minutes, so the sign-in stopped waiting."
            ),
            Self::LostTrack { detail } => write!(f, "Lost track of the sign-in: {detail}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ClaudeSignInFailure;

    #[test]
    fn a_failure_without_output_names_only_how_it_ended() {
        let said = |code| {
            let said = String::new();
            ClaudeSignInFailure::Ended { code, said }.to_string()
        };
        assert_eq!(
            said(Some(2)),
            "Sign-in didn't finish. Try again. (claude auth login, exit code 2)"
        );
        assert_eq!(
            said(None),
            "Sign-in didn't finish. Try again. (claude auth login was stopped)"
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn it_goes_on_the_wire_by_its_reason() {
        let failure = ClaudeSignInFailure::Ended {
            code: Some(1),
            said: "OAuth error".to_owned(),
        };
        let wire = serde_json::json!({"why": "ended", "code": 1, "said": "OAuth error"});
        assert_eq!(serde_json::to_value(&failure).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<ClaudeSignInFailure>(wire).unwrap(),
            failure
        );
    }
}
