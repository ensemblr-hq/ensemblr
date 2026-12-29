//! How `SpawnSettings::gate_shell` reaches the installed Claude Code
//! (ADR 0309).

use std::borrow::Cow;

use ensemblr_harness::{CliVersion, SessionError, SpawnSettings, StartError};

use crate::command;

/// The first Claude Code that asks a `PreSkillShellCommand` hook about a
/// skill's injected commands. An older one runs them without asking it.
const SKILL_HOOK_VERSION: CliVersion = CliVersion::new(2, 1, 332);

/// How a process's shell is gated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellGate {
    /// Nothing changes.
    Off,
    /// The gate's hooks decide: a `Bash` call it passes still asks, and a
    /// skill's injected commands ask it too.
    Hooks,
    /// Claude Code's own ask rules take `Bash`, so a skill with an injected
    /// command doesn't load.
    AskRule,
}

impl ShellGate {
    /// The gate `settings` asks for on a Claude Code of `version`. Returns
    /// [`ShellGate::AskRule`] whenever the hooks can't be relied on: the
    /// version is older or unknown, or nothing registers the gate.
    pub(crate) fn of(settings: &SpawnSettings, version: Option<CliVersion>) -> Self {
        if !settings.gate_shell {
            Self::Off
        } else if settings.gate_tool_calls
            && version.is_some_and(|version| version >= SKILL_HOOK_VERSION)
        {
            Self::Hooks
        } else {
            Self::AskRule
        }
    }

    /// `settings` as this gate needs them: for [`ShellGate::AskRule`], joined
    /// by the `Bash` ask rule with the sandbox's auto-allow off, else as they
    /// are.
    ///
    /// # Errors
    ///
    /// [`StartError::Handshake`] when the rule can't join the caller's own
    /// settings, rather than starting a `claude` whose shell nothing asks
    /// about.
    pub(crate) fn applied(
        self,
        settings: &SpawnSettings,
    ) -> Result<Cow<'_, SpawnSettings>, StartError> {
        if self != Self::AskRule {
            return Ok(Cow::Borrowed(settings));
        }
        command::asking_about_bash(settings)
            .map(Cow::Owned)
            .ok_or_else(|| {
                let reason = "the extra settings can't take the shell's ask rule".to_owned();
                StartError::Handshake(SessionError::Refused(reason))
            })
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{CliVersion, SpawnSettings};

    use super::ShellGate;

    /// Settings that gate the shell behind the gate's hook.
    fn gated() -> SpawnSettings {
        SpawnSettings {
            gate_tool_calls: true,
            gate_shell: true,
            ..SpawnSettings::new("/work")
        }
    }

    #[test]
    fn the_hooks_decide_only_from_the_version_that_has_the_skill_hook() {
        let of = |version| ShellGate::of(&gated(), Some(version));

        assert_eq!(of(CliVersion::new(2, 1, 331)), ShellGate::AskRule);
        assert_eq!(of(CliVersion::new(2, 1, 332)), ShellGate::Hooks);
        assert_eq!(of(CliVersion::new(2, 2, 0)), ShellGate::Hooks);
    }

    #[test]
    fn an_unknown_version_counts_as_older() {
        assert_eq!(ShellGate::of(&gated(), None), ShellGate::AskRule);
    }

    #[test]
    fn a_gated_shell_without_the_gate_still_asks() {
        let settings = SpawnSettings {
            gate_tool_calls: false,
            ..gated()
        };

        let shell = ShellGate::of(&settings, Some(CliVersion::new(2, 1, 358)));

        assert_eq!(shell, ShellGate::AskRule);
    }

    #[test]
    fn a_shell_nobody_gates_is_left_alone() {
        let settings = SpawnSettings::new("/work");

        assert_eq!(ShellGate::of(&settings, None), ShellGate::Off);
    }
}
