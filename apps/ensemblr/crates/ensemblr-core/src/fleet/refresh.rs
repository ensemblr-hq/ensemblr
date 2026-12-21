//! Whether a Machine may refresh a shared Linear token pair (ADR 0259).

/// What a Machine does about an access token that needs refreshing, once it
/// has asked the other members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshStep {
    /// Refresh with the newest pair held here.
    Refresh,
    /// A member that wasn't heard may hold a newer pair.
    Wait,
    /// Every member was heard and Linear refused the pair.
    ReconnectRequired,
}

/// How many other members a Machine asked about one account, and how many of
/// them can hold no newer pair for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    /// The other members of the Fleet.
    pub members: usize,
    /// Those that completed the exchange with this account in it.
    pub completed: usize,
}

/// Decides what to do with a token pair that needs refreshing.
///
/// `asked` is what asking the Fleet found; `refused` says whether Linear has
/// refused to refresh the pair held here. Returns the step to take.
///
/// ADR 0259 names a stricter variant for the case where Linear turns out to
/// end the whole authorization when an old refresh token is used again:
/// `Wait` instead of `Refresh` until every other member was heard about the
/// account. This function is the one place to change.
#[must_use]
pub const fn refresh_step(asked: Asked, refused: bool) -> RefreshStep {
    match (refused, asked.completed >= asked.members) {
        (false, _) => RefreshStep::Refresh,
        (true, false) => RefreshStep::Wait,
        (true, true) => RefreshStep::ReconnectRequired,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWAY: Asked = Asked {
        members: 3,
        completed: 1,
    };
    const ALL: Asked = Asked {
        members: 3,
        completed: 3,
    };

    #[test]
    fn a_refresh_goes_ahead_when_some_members_are_away() {
        assert_eq!(refresh_step(AWAY, false), RefreshStep::Refresh);
        assert_eq!(refresh_step(ALL, false), RefreshStep::Refresh);
    }

    #[test]
    fn a_refused_refresh_waits_while_a_member_is_away() {
        assert_eq!(refresh_step(AWAY, true), RefreshStep::Wait);
    }

    #[test]
    fn a_refused_refresh_with_every_member_asked_needs_reconnecting() {
        assert_eq!(refresh_step(ALL, true), RefreshStep::ReconnectRequired);
    }
}
