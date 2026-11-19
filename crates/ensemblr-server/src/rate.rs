//! Rate limits on codes and sign-ins, per address, per IP and across the
//! server, in sliding windows kept in memory. A restart forgets them, which
//! costs an attacker nothing they couldn't get by waiting.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The most keys the limiter remembers. When it is full of keys whose
/// windows are still live, a new key is refused rather than one of them
/// forgotten: forgetting would let a flood of new keys wipe the count of
/// an address under attack.
const MAX_KEYS: usize = 100_000;
/// How many prefix bits of an IPv6 address make one client: a /64 is what
/// one network usually gets, and an attacker holding one picks any address
/// in it.
const IPV6_CLIENT_PREFIX: u32 = 64;

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// One limit: so many hits per window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Rule {
    /// Codes mailed to one address asked for from one network (see
    /// [`address_key`]): 5 per 15 minutes. Keyed by network too, so a
    /// stranger can't use up the window a known address's owner needs;
    /// mail flooding is left to `CodesPerIp` and `CodesOnServer`.
    CodesPerAddress,
    /// Codes asked for from one IP: 20 per hour.
    CodesPerIp,
    /// Codes the whole server mails: `[mail] max_codes_per_hour` per hour.
    /// Its key is ignored; there is one window for the server.
    CodesOnServer,
    /// Wrong codes tried for one address from one network (see
    /// [`address_key`]): 10 per 15 minutes, counted only for a try that
    /// reached a waiting code. A try with no code waiting costs one `SignInsPerIp`
    /// hit and nothing more, so nobody can hold another's address with them.
    SignInsPerAddress,
    /// Sign-ins tried from one IP: 30 per 15 minutes.
    SignInsPerIp,
    /// Wrong codes tried for one address from one network (see
    /// [`address_key`]): 30 per day. Each new code resets its own five tries,
    /// so without a longer window a patient guesser gets about a thousand a
    /// day. [`RateLimits::check`] reads it and [`RateLimits::count`] adds a
    /// wrong code to it.
    WrongCodesPerAddress,
    /// Wrong codes tried for one address from anywhere: 100 per day, the
    /// ceiling for guessing spread over many networks, which
    /// `WrongCodesPerAddress` can't see. A code is one of a million and each
    /// wrong try can hit at most one, so 100 a day is at most 100/10^6 =
    /// 0.01% a day, about 3.6% in a year of steady guessing from at least
    /// four networks. Past it the address is held for the day for everyone:
    /// that takes 100 wrong codes from at least four networks, which ADR 0172
    /// accepted for one.
    WrongCodesOnAddress,
    /// Requests to remove things for good from one Account: 60 per 15
    /// minutes. Each takes the database's lock for as long as its scopes. It
    /// counts the Account, not the Machine, which an Account gains by
    /// signing in again.
    RemovalsPerAccount,
    /// Requests to remove one Task from one Account: 600 per 15 minutes. A
    /// move removes its Tasks one request each, so this gets more room than
    /// `RemovalsPerAccount`; every request still leaves rows behind, which
    /// is why it has a limit at all.
    TaskRemovalsPerAccount,
    /// Requests to claim a turn from one Account: 600 per 15 minutes. A claim
    /// for a Task the server holds nothing of still leaves a `turns` row for
    /// a day, which is why it has a limit at all; 600 is far above the turns
    /// any Account starts.
    TurnClaimsPerAccount,
    /// Replacements of the Account's wrapped key from one Machine: 10 per
    /// 15 minutes.
    KeyChangesPerMachine,
    /// Lookups of an Account's public key by id from one IP: 60 per hour.
    KeyLookupsPerIp,
    /// Requests for a Published copy's page, ciphertext or sign-in from one
    /// IP: 300 per minute, which a copy with many pictures stays under.
    ReadersPerIp,
}

impl Rule {
    /// How long the window is, in milliseconds.
    const fn window(self) -> i64 {
        match self {
            Self::CodesPerAddress
            | Self::SignInsPerAddress
            | Self::SignInsPerIp
            | Self::RemovalsPerAccount
            | Self::TaskRemovalsPerAccount
            | Self::TurnClaimsPerAccount
            | Self::KeyChangesPerMachine => 15 * MINUTE,
            Self::CodesPerIp | Self::CodesOnServer | Self::KeyLookupsPerIp => 60 * MINUTE,
            Self::ReadersPerIp => MINUTE,
            Self::WrongCodesPerAddress | Self::WrongCodesOnAddress => DAY,
        }
    }
}

/// The key the per-IP rules count `ip` under: the address itself for
/// IPv4, its /64 for IPv6.
pub(crate) fn ip_key(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let kept = u128::MAX << (128 - IPV6_CLIENT_PREFIX);
            format!(
                "{}/{IPV6_CLIENT_PREFIX}",
                Ipv6Addr::from(u128::from(v6) & kept)
            )
        }
    }
}

/// The key the per-address rules that also look at the network count
/// `address` under, given the `ip` [`ip_key`] made. An IP key has no `|`, so
/// the pair can't be confused with another.
pub(crate) fn address_key(address: &str, ip: &str) -> String {
    format!("{address}|{ip}")
}

/// The hits each rule has seen, per key.
#[derive(Debug)]
pub(crate) struct RateLimits {
    state: Mutex<State>,
    max_codes_per_hour: usize,
    max_keys: usize,
}

#[derive(Debug, Default)]
struct State {
    /// The per-address and per-IP windows.
    hits: HashMap<(Rule, String), VecDeque<i64>>,
    /// The server's own window of codes mailed, apart from the map so no
    /// number of keys can push it out.
    server_codes: VecDeque<i64>,
}

impl State {
    /// Adds a hit at `now` to `rule`'s window for `key`.
    fn add(&mut self, rule: Rule, key: &str, now: i64) {
        if rule == Rule::CodesOnServer {
            self.server_codes.push_back(now);
        } else {
            self.hits
                .entry((rule, key.to_owned()))
                .or_default()
                .push_back(now);
        }
    }

    /// The window of `rule` for `key`, if it has one yet.
    fn window_mut(&mut self, rule: Rule, key: &str) -> Option<&mut VecDeque<i64>> {
        if rule == Rule::CodesOnServer {
            Some(&mut self.server_codes)
        } else {
            self.hits.get_mut(&(rule, key.to_owned()))
        }
    }
}

impl RateLimits {
    /// A limiter that lets the server mail `max_codes_per_hour` codes an
    /// hour.
    pub(crate) fn new(max_codes_per_hour: usize) -> Self {
        Self::with_max_keys(max_codes_per_hour, MAX_KEYS)
    }

    /// As [`RateLimits::new`], remembering at most `max_keys` keys.
    fn with_max_keys(max_codes_per_hour: usize, max_keys: usize) -> Self {
        Self {
            state: Mutex::default(),
            max_codes_per_hour,
            max_keys,
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many hits `rule`'s window holds.
    const fn limit(&self, rule: Rule) -> usize {
        match rule {
            Rule::CodesPerAddress => 5,
            Rule::CodesPerIp => 20,
            Rule::CodesOnServer => self.max_codes_per_hour,
            Rule::SignInsPerAddress | Rule::KeyChangesPerMachine => 10,
            Rule::SignInsPerIp | Rule::WrongCodesPerAddress => 30,
            Rule::WrongCodesOnAddress => 100,
            Rule::RemovalsPerAccount | Rule::KeyLookupsPerIp => 60,
            Rule::ReadersPerIp => 300,
            Rule::TaskRemovalsPerAccount | Rule::TurnClaimsPerAccount => 600,
        }
    }

    /// Counts one hit against every `(rule, key)` in `checks` at `now`, or
    /// none if any of them is full, or if a new key doesn't fit. A refusal
    /// carries how many seconds until there is room again.
    pub(crate) fn admit(&self, checks: &[(Rule, &str)], now: i64) -> Result<(), u32> {
        let mut state = self.lock();
        let mut wait: i64 = 0;
        let mut new_keys = 0;
        for &(rule, key) in checks {
            let limit = self.limit(rule);
            match state.window_mut(rule, key) {
                Some(seen) => wait = wait.max(wait_for_room(seen, rule, limit, now)),
                None => new_keys += 1,
            }
        }
        if wait > 0 {
            return Err(seconds(wait));
        }
        if new_keys > 0 && state.hits.len() + new_keys > self.max_keys {
            state.hits.retain(|(rule, _), seen| {
                seen.back().is_some_and(|last| *last > now - rule.window())
            });
            if state.hits.len() + new_keys > self.max_keys {
                // Every key is live: refuse until the first of them empties.
                let first_free = state
                    .hits
                    .iter()
                    .filter_map(|((rule, _), seen)| seen.back().map(|last| last + rule.window()))
                    .min()
                    .unwrap_or(now);
                return Err(seconds(first_free - now));
            }
        }
        for &(rule, key) in checks {
            state.add(rule, key, now);
        }
        Ok(())
    }

    /// Whether `rule`'s window for `key` has room, without counting a hit:
    /// for a rule that counts only some of what it admits. A refusal
    /// carries how many seconds until there is room.
    pub(crate) fn check(&self, rule: Rule, key: &str, now: i64) -> Result<(), u32> {
        let limit = self.limit(rule);
        let mut state = self.lock();
        match state.window_mut(rule, key) {
            Some(seen) => match wait_for_room(seen, rule, limit, now) {
                0 => Ok(()),
                wait => Err(seconds(wait)),
            },
            None => Ok(()),
        }
    }

    /// Counts one hit against `rule` for `key` at `now`, after
    /// [`RateLimits::check`] let the request through. A key past
    /// [`MAX_KEYS`] is still counted: the rules `check` reads were admitted
    /// with ones that bound them.
    pub(crate) fn count(&self, rule: Rule, key: &str, now: i64) {
        self.lock().add(rule, key, now);
    }

    /// Takes back the hits [`RateLimits::admit`] counted against `checks`
    /// at `at`, for a request a later check refused.
    pub(crate) fn release(&self, checks: &[(Rule, &str)], at: i64) {
        let mut state = self.lock();
        for &(rule, key) in checks {
            if let Some(seen) = state.window_mut(rule, key)
                && let Some(index) = seen.iter().rposition(|hit| *hit == at)
            {
                seen.remove(index);
            }
        }
    }
}

/// Drops the hits that left `seen`'s window and says how many milliseconds
/// until it has room for one more, 0 if it has room now.
fn wait_for_room(seen: &mut VecDeque<i64>, rule: Rule, limit: usize, now: i64) -> i64 {
    while seen.front().is_some_and(|hit| *hit <= now - rule.window()) {
        seen.pop_front();
    }
    if seen.len() < limit {
        return 0;
    }
    // The hit whose leaving makes room: with a limit lowered below what the
    // window holds, more than the oldest has to go.
    let leaving = seen.len() - limit;
    seen.get(leaving)
        .map_or(rule.window(), |hit| hit + rule.window() - now)
}

/// Milliseconds as whole seconds, rounded up, at least one.
fn seconds(millis: i64) -> u32 {
    u32::try_from((millis + 999) / 1000)
        .unwrap_or(u32::MAX)
        .max(1)
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::{DAY, MINUTE, RateLimits, Rule, ip_key};

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_sixth_code_in_a_window_waits_for_the_first_to_leave_it() {
        let limits = RateLimits::new(200);
        for minute in 0..5 {
            limits
                .admit(
                    &[(Rule::CodesPerAddress, "ada@example.com")],
                    minute * MINUTE,
                )
                .unwrap();
        }
        let wait = limits
            .admit(&[(Rule::CodesPerAddress, "ada@example.com")], 5 * MINUTE)
            .unwrap_err();
        assert_eq!(wait, 10 * 60);
        limits
            .admit(&[(Rule::CodesPerAddress, "bob@example.com")], 5 * MINUTE)
            .unwrap();
        limits
            .admit(&[(Rule::CodesPerAddress, "ada@example.com")], 15 * MINUTE)
            .unwrap();
    }

    #[test]
    fn a_refusal_counts_against_none_of_the_keys() {
        let limits = RateLimits::new(200);
        for _ in 0..5 {
            limits
                .admit(&[(Rule::CodesPerAddress, "ada@example.com")], 0)
                .unwrap();
        }
        let checks = [
            (Rule::CodesPerIp, "192.0.2.1"),
            (Rule::CodesPerAddress, "ada@example.com"),
        ];
        assert!(limits.admit(&checks, 0).is_err());
        for _ in 0..20 {
            limits.admit(&[(Rule::CodesPerIp, "192.0.2.1")], 0).unwrap();
        }
        assert!(limits.admit(&[(Rule::CodesPerIp, "192.0.2.1")], 0).is_err());
    }

    #[test]
    fn removals_and_readers_have_their_own_windows() {
        let limits = RateLimits::new(200);
        for _ in 0..60 {
            limits
                .admit(&[(Rule::RemovalsPerAccount, "machine")], 0)
                .unwrap();
        }
        assert!(
            limits
                .admit(&[(Rule::RemovalsPerAccount, "machine")], 0)
                .is_err()
        );
        // Another Machine, and the Machine after the window.
        limits
            .admit(&[(Rule::RemovalsPerAccount, "other")], 0)
            .unwrap();
        limits
            .admit(&[(Rule::RemovalsPerAccount, "machine")], 15 * MINUTE)
            .unwrap();
        // A reader's window is a minute.
        for _ in 0..300 {
            limits
                .admit(&[(Rule::ReadersPerIp, "192.0.2.1")], 0)
                .unwrap();
        }
        assert_eq!(
            limits.admit(&[(Rule::ReadersPerIp, "192.0.2.1")], 0),
            Err(60)
        );
        limits
            .admit(&[(Rule::ReadersPerIp, "192.0.2.1")], MINUTE)
            .unwrap();
    }

    #[test]
    fn the_server_mails_at_most_its_hourly_cap() {
        let limits = RateLimits::new(3);
        for _ in 0..3 {
            limits.admit(&[(Rule::CodesOnServer, "")], 0).unwrap();
        }
        assert_eq!(limits.admit(&[(Rule::CodesOnServer, "")], 0), Err(60 * 60));
        limits
            .admit(&[(Rule::CodesOnServer, "")], 60 * MINUTE)
            .unwrap();
    }

    #[test]
    fn wrong_codes_are_checked_without_counting_and_hold_an_address_for_a_day() {
        let limits = RateLimits::new(200);
        let rule = Rule::WrongCodesPerAddress;
        for _ in 0..100 {
            limits.check(rule, "ada@example.com", 0).unwrap();
        }
        for minute in 0..30 {
            limits.count(rule, "ada@example.com", minute * MINUTE);
        }
        let now = 30 * MINUTE;
        assert_eq!(
            limits.check(rule, "ada@example.com", now),
            Err((24 * 60 - 30) * 60),
            "until the first wrong code is a day old"
        );
        limits.check(rule, "bob@example.com", now).unwrap();
        limits.check(rule, "ada@example.com", DAY).unwrap();
    }

    #[test]
    fn released_hits_no_longer_count() {
        let limits = RateLimits::new(200);
        let checks = [
            (Rule::CodesPerIp, "192.0.2.1"),
            (Rule::CodesPerAddress, "ada@example.com"),
        ];
        for minute in 0..5 {
            limits.admit(&checks, minute).unwrap();
            limits.release(&checks, minute);
        }
        for minute in 5..10 {
            limits.admit(&checks, minute).unwrap();
        }
        assert!(limits.admit(&checks, 10).is_err());
    }

    #[test]
    fn an_ipv6_client_is_its_64_and_an_ipv4_client_its_address() {
        assert_eq!(ip_key(ip("2001:db8:1:2::1")), "2001:db8:1:2::/64");
        assert_eq!(
            ip_key(ip("2001:db8:1:2:ffff:ffff:ffff:ffff")),
            "2001:db8:1:2::/64"
        );
        assert_ne!(ip_key(ip("2001:db8:1:3::1")), ip_key(ip("2001:db8:1:2::1")));
        assert_eq!(ip_key(ip("192.0.2.1")), "192.0.2.1");
        assert_ne!(ip_key(ip("192.0.2.1")), ip_key(ip("192.0.2.2")));
        assert_eq!(ip_key(ip("::ffff:192.0.2.1")), "192.0.2.1");
    }

    #[test]
    fn a_limiter_full_of_live_keys_refuses_a_new_one_and_forgets_none() {
        let limits = RateLimits::with_max_keys(200, 2);
        limits
            .admit(&[(Rule::SignInsPerAddress, "ada@example.com")], 0)
            .unwrap();
        limits
            .admit(&[(Rule::SignInsPerIp, "192.0.2.1")], MINUTE)
            .unwrap();
        let wait = limits
            .admit(&[(Rule::SignInsPerIp, "192.0.2.2")], 2 * MINUTE)
            .unwrap_err();
        assert_eq!(wait, 13 * 60, "until the first key's window empties");
        let state = limits.lock();
        assert_eq!(state.hits.len(), 2);
        assert!(
            state
                .hits
                .contains_key(&(Rule::SignInsPerAddress, "ada@example.com".to_owned()))
        );
        drop(state);
        limits
            .admit(&[(Rule::SignInsPerAddress, "ada@example.com")], 2 * MINUTE)
            .unwrap();
        // At 16 minutes the IP's window has emptied, so its key makes room.
        limits
            .admit(&[(Rule::SignInsPerIp, "192.0.2.2")], 16 * MINUTE)
            .unwrap();
    }

    #[test]
    fn the_servers_window_is_no_key_and_survives_a_full_map() {
        let limits = RateLimits::with_max_keys(2, 1);
        limits
            .admit(&[(Rule::SignInsPerIp, "192.0.2.1")], 0)
            .unwrap();
        limits.admit(&[(Rule::CodesOnServer, "")], 0).unwrap();
        limits.admit(&[(Rule::CodesOnServer, "")], 0).unwrap();
        assert!(limits.admit(&[(Rule::CodesOnServer, "")], 0).is_err());
        assert_eq!(limits.lock().hits.len(), 1);
    }

    #[test]
    fn keys_whose_window_emptied_make_room() {
        let limits = RateLimits::with_max_keys(200, 2);
        limits.admit(&[(Rule::SignInsPerIp, "old")], 0).unwrap();
        limits
            .admit(&[(Rule::SignInsPerIp, "recent")], 20 * MINUTE)
            .unwrap();
        limits
            .admit(&[(Rule::SignInsPerIp, "new")], 20 * MINUTE)
            .unwrap();
        let state = limits.lock();
        assert!(
            !state
                .hits
                .contains_key(&(Rule::SignInsPerIp, "old".to_owned()))
        );
        assert!(
            state
                .hits
                .contains_key(&(Rule::SignInsPerIp, "recent".to_owned()))
        );
        assert!(
            state
                .hits
                .contains_key(&(Rule::SignInsPerIp, "new".to_owned()))
        );
    }
}
