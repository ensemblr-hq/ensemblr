//! How far a Task can reach, and the Grants that reach past it (ADR 0004,
//! ADR 0008).

/// How far a Task can reach on the user's machine.
///
/// The variants are ordered from least to most reach, so `a < b` reads as
/// "`a` allows less than `b`".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccessLevel {
    /// No shell, files only in the Task's Scratch, and the web only through
    /// search and fetch.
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
    /// The lowest Access level a Task must hold before this Grant can be
    /// switched on.
    #[must_use]
    pub const fn minimum_access_level(self) -> AccessLevel {
        match self {
            Self::BrowserControl => AccessLevel::FolderAccess,
            Self::ComputerUse => AccessLevel::FullAccess,
        }
    }
}

impl AccessLevel {
    /// Whether a Task at this Access level may hold `grant`.
    #[must_use]
    pub fn permits(self, grant: Grant) -> bool {
        self >= grant.minimum_access_level()
    }
}

#[cfg(test)]
mod tests {
    use super::{AccessLevel, Grant};

    #[test]
    fn access_levels_order_from_least_to_most_reach() {
        assert!(AccessLevel::Sandboxed < AccessLevel::FolderAccess);
        assert!(AccessLevel::FolderAccess < AccessLevel::HomeAccess);
        assert!(AccessLevel::HomeAccess < AccessLevel::FullAccess);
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
}
