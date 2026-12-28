//! How far a Task can reach, and the Grants that reach past it (ADR 0004,
//! ADR 0008).

use crate::Harness;
use std::error::Error;
use std::fmt;

/// How far a Task can reach on the user's machine.
///
/// The variants are ordered from least to most reach, so `a < b` reads as
/// "`a` allows less than `b`".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccessLevel {
    /// Files only in the Task's Scratch and, in a Project, that Project's own
    /// directory and Memory. Running commands isn't part of this level. Web
    /// search works only where the model's provider runs it. No page opens from
    /// the user's computer.
    Sandboxed,
    /// A contained shell and the Task's attached Folders. Network goes
    /// through an allowlist.
    FolderAccess,
    /// The whole home directory except secrets, a contained shell and open
    /// network.
    HomeAccess,
    /// The Task acts as the user, with no containment.
    FullAccess,
}

/// A capability the user switches on for one Task because it reaches outside
/// every sandbox. Both start off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grant {
    /// Claude uses the user's real, logged-in browser.
    BrowserControl,
    /// Claude sees the screen and drives the mouse and keyboard.
    ComputerUse,
}

impl Grant {
    /// Every Grant there is.
    pub const ALL: [Self; 2] = [Self::BrowserControl, Self::ComputerUse];

    /// The lowest Access level a Task must hold before this Grant can be
    /// switched on.
    #[must_use]
    pub const fn minimum_access_level(self) -> AccessLevel {
        match self {
            Self::BrowserControl => AccessLevel::FolderAccess,
            Self::ComputerUse => AccessLevel::FullAccess,
        }
    }

    /// Whether a Task on `harness` can use this Grant. Browser control is
    /// Claude Code's `--chrome`, which no other Harness has.
    #[must_use]
    pub const fn works_on(self, harness: Harness) -> bool {
        match self {
            Self::BrowserControl => matches!(harness, Harness::ClaudeCode),
            Self::ComputerUse => true,
        }
    }
}

impl AccessLevel {
    /// Whether a Task at this Access level may hold `grant`.
    #[must_use]
    pub fn permits(self, grant: Grant) -> bool {
        self >= grant.minimum_access_level()
    }

    /// Whether a Task at this Access level can read and write its Folders.
    ///
    /// Sandboxed can't: it reaches only the Task's Scratch. Its Folders stay
    /// attached, unlike Grants a lower level switches off, and come back in
    /// reach when the level goes up again.
    #[must_use]
    pub fn reaches_folders(self) -> bool {
        self >= Self::FolderAccess
    }
}

impl fmt::Display for AccessLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sandboxed => "Sandboxed",
            Self::FolderAccess => "Folder access",
            Self::HomeAccess => "Home access",
            Self::FullAccess => "Full access",
        })
    }
}

impl fmt::Display for Grant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BrowserControl => "Browser control",
            Self::ComputerUse => "Computer use",
        })
    }
}

/// The Grants switched on for one Task. The default has none, which is how
/// every Task starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Grants {
    browser_control: bool,
    computer_use: bool,
}

impl Grants {
    /// No Grants at all.
    pub const NONE: Self = Self {
        browser_control: false,
        computer_use: false,
    };

    /// Whether `grant` is switched on.
    #[must_use]
    pub const fn contains(self, grant: Grant) -> bool {
        match grant {
            Grant::BrowserControl => self.browser_control,
            Grant::ComputerUse => self.computer_use,
        }
    }

    /// Whether every Grant is off.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        !self.browser_control && !self.computer_use
    }

    /// The Grants that are switched on.
    pub fn iter(self) -> impl Iterator<Item = Grant> {
        Grant::ALL
            .into_iter()
            .filter(move |grant| self.contains(*grant))
    }

    #[must_use]
    const fn set(self, grant: Grant, on: bool) -> Self {
        match grant {
            Grant::BrowserControl => Self {
                browser_control: on,
                ..self
            },
            Grant::ComputerUse => Self {
                computer_use: on,
                ..self
            },
        }
    }
}

impl FromIterator<Grant> for Grants {
    fn from_iter<I: IntoIterator<Item = Grant>>(grants: I) -> Self {
        grants
            .into_iter()
            .fold(Self::NONE, |set, grant| set.set(grant, true))
    }
}

/// A Task's Access level together with the Grants it holds on top.
///
/// Every Grant in it is one the Access level permits. The methods that
/// change it keep that true, so code holding an `Access` never has to check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Access {
    level: AccessLevel,
    grants: Grants,
}

impl Access {
    /// `level` with every Grant off.
    #[must_use]
    pub const fn new(level: AccessLevel) -> Self {
        Self {
            level,
            grants: Grants::NONE,
        }
    }

    /// The Access level.
    #[must_use]
    pub const fn level(self) -> AccessLevel {
        self.level
    }

    /// The Grants switched on.
    #[must_use]
    pub const fn grants(self) -> Grants {
        self.grants
    }

    /// This Access with `grant` switched on.
    ///
    /// # Errors
    ///
    /// [`GrantNeedsHigherAccess`] when the Access level doesn't permit
    /// `grant`.
    pub fn with_grant(self, grant: Grant) -> Result<Self, GrantNeedsHigherAccess> {
        if self.level.permits(grant) {
            Ok(Self {
                grants: self.grants.set(grant, true),
                ..self
            })
        } else {
            Err(GrantNeedsHigherAccess {
                grant,
                level: self.level,
            })
        }
    }

    /// This Access with `grant` switched off.
    #[must_use]
    pub const fn without_grant(self, grant: Grant) -> Self {
        Self {
            grants: self.grants.set(grant, false),
            ..self
        }
    }

    /// This Access with only the Grants a Task on `harness` can use.
    #[must_use]
    pub fn working_on(self, harness: Harness) -> Self {
        Self {
            grants: self
                .grants
                .iter()
                .filter(|grant| grant.works_on(harness))
                .collect(),
            ..self
        }
    }

    /// This Access moved to `level`.
    ///
    /// Raising the level keeps every Grant. Lowering it switches off the
    /// Grants the new level doesn't permit; [`Self::grants_lost_at`] says
    /// which those are.
    #[must_use]
    pub fn at_level(self, level: AccessLevel) -> Self {
        Self {
            level,
            grants: self
                .grants
                .iter()
                .filter(|grant| level.permits(*grant))
                .collect(),
        }
    }

    /// The Grants that [`Self::at_level`] would switch off.
    #[must_use]
    pub fn grants_lost_at(self, level: AccessLevel) -> Grants {
        self.grants
            .iter()
            .filter(|grant| !level.permits(*grant))
            .collect()
    }
}

/// A Grant that was refused because the Task's Access level is too low for
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrantNeedsHigherAccess {
    /// The Grant that was refused.
    pub grant: Grant,
    /// The Access level the Task has.
    pub level: AccessLevel,
}

impl fmt::Display for GrantNeedsHigherAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} needs {} or higher, and this Task has {}",
            self.grant,
            self.grant.minimum_access_level(),
            self.level,
        )
    }
}

impl Error for GrantNeedsHigherAccess {}

#[cfg(test)]
mod tests {
    use super::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
    use crate::Harness;

    #[test]
    fn access_levels_order_from_least_to_most_reach() {
        assert!(AccessLevel::Sandboxed < AccessLevel::FolderAccess);
        assert!(AccessLevel::FolderAccess < AccessLevel::HomeAccess);
        assert!(AccessLevel::HomeAccess < AccessLevel::FullAccess);
    }

    #[test]
    fn browser_control_works_only_on_claude_code() {
        let both = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::BrowserControl)
            .unwrap()
            .with_grant(Grant::ComputerUse)
            .unwrap();

        assert_eq!(both.working_on(Harness::ClaudeCode), both);
        for harness in [Harness::Codex, Harness::Pi] {
            assert!(!Grant::BrowserControl.works_on(harness));
            assert!(Grant::ComputerUse.works_on(harness));
            assert_eq!(
                both.working_on(harness),
                both.without_grant(Grant::BrowserControl)
            );
        }
    }

    #[test]
    fn browser_control_needs_folder_access_or_higher() {
        assert!(!AccessLevel::Sandboxed.permits(Grant::BrowserControl));
        assert!(AccessLevel::FolderAccess.permits(Grant::BrowserControl));
        assert!(AccessLevel::FullAccess.permits(Grant::BrowserControl));
    }

    #[test]
    fn computer_use_needs_full_access() {
        assert!(!AccessLevel::HomeAccess.permits(Grant::ComputerUse));
        assert!(AccessLevel::FullAccess.permits(Grant::ComputerUse));
    }

    #[test]
    fn sandboxed_reaches_no_folders_and_every_higher_level_does() {
        assert!(!AccessLevel::Sandboxed.reaches_folders());
        assert!(AccessLevel::FolderAccess.reaches_folders());
        assert!(AccessLevel::HomeAccess.reaches_folders());
        assert!(AccessLevel::FullAccess.reaches_folders());
    }

    #[test]
    fn every_grant_starts_off() {
        assert!(Grants::default().is_empty());
        assert!(Access::new(AccessLevel::FullAccess).grants().is_empty());
    }

    #[test]
    fn a_grant_the_access_level_permits_can_be_switched_on_and_off() {
        let access = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::ComputerUse)
            .unwrap();
        assert!(access.grants().contains(Grant::ComputerUse));
        assert!(!access.grants().contains(Grant::BrowserControl));

        let access = access.without_grant(Grant::ComputerUse);
        assert!(access.grants().is_empty());
    }

    #[test]
    fn a_grant_above_the_access_level_is_refused() {
        let refused = Access::new(AccessLevel::HomeAccess).with_grant(Grant::ComputerUse);

        assert_eq!(
            refused,
            Err(GrantNeedsHigherAccess {
                grant: Grant::ComputerUse,
                level: AccessLevel::HomeAccess,
            })
        );
    }

    #[test]
    fn raising_the_access_level_keeps_every_grant() {
        let access = Access::new(AccessLevel::FolderAccess)
            .with_grant(Grant::BrowserControl)
            .unwrap();

        let raised = access.at_level(AccessLevel::FullAccess);

        assert_eq!(raised.level(), AccessLevel::FullAccess);
        assert_eq!(raised.grants(), access.grants());
        assert!(access.grants_lost_at(AccessLevel::FullAccess).is_empty());
    }

    #[test]
    fn lowering_the_access_level_switches_off_the_grants_it_no_longer_permits() {
        let access = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::BrowserControl)
            .and_then(|access| access.with_grant(Grant::ComputerUse))
            .unwrap();

        let lowered = access.at_level(AccessLevel::HomeAccess);

        assert_eq!(
            lowered.grants().iter().collect::<Vec<_>>(),
            [Grant::BrowserControl]
        );
        assert_eq!(
            access
                .grants_lost_at(AccessLevel::HomeAccess)
                .iter()
                .collect::<Vec<_>>(),
            [Grant::ComputerUse]
        );
    }
}
