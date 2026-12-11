//! The program the daemon reaches each forge through (ADR 0239): `gh` for
//! GitHub, `glab` for GitLab. Dispatch is a `match` over the two, not a
//! trait object.

use std::path::Path;

use ensemblr_core::forge::Forge;
use tokio::process::Command;

use crate::config::Config;
use crate::spawn;

/// A forge's CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ForgeCli {
    /// `gh`.
    Gh,
    /// `glab`.
    Glab,
}

impl ForgeCli {
    /// The CLI that reaches `forge`.
    pub(crate) const fn of(forge: Forge) -> Self {
        match forge {
            Forge::Github => Self::Gh,
            Forge::Gitlab => Self::Glab,
        }
    }

    /// The program `config` names for it.
    pub(crate) fn program<'a>(self, config: &'a Config) -> &'a Path {
        match self {
            Self::Gh => &config.gh,
            Self::Glab => &config.glab,
        }
    }

    /// A command for it with the daemon's environment: the login shell's
    /// forge variables included (ADR 0240).
    pub(crate) fn command(self, config: &Config) -> Command {
        spawn::command(config, self.program(config))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::Forge;

    use super::ForgeCli;

    #[test]
    fn each_forge_has_its_own_cli() {
        assert_eq!(ForgeCli::of(Forge::Github), ForgeCli::Gh);
        assert_eq!(ForgeCli::of(Forge::Gitlab), ForgeCli::Glab);
    }
}
