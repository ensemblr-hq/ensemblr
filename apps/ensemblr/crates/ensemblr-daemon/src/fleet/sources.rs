//! Handshakes in flight, by where the caller came from (ADR 0192): the global
//! bound on them is shared, so without this one host with a few silent sockets
//! could hold every slot and lock the members out.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex};

use crate::state::lock;

/// How many handshakes one source may have in flight.
pub(super) const HANDSHAKES_PER_SOURCE: usize = 4;

/// The count of handshakes in flight for each source. A source's entry is
/// gone when its count returns to zero, so the table is as big as the
/// handshakes in flight and no bigger.
#[derive(Debug, Default, Clone)]
pub(super) struct Sources(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// One handshake's place in its source's count, given back on drop.
#[derive(Debug)]
pub(super) struct SourceSlot {
    sources: Sources,
    source: IpAddr,
}

/// The key a caller counts under: an IPv4-mapped address as its IPv4 one, and
/// an IPv6 address as its /64, which one host or LAN holds whole.
fn source(from: IpAddr) -> IpAddr {
    match from.to_canonical() {
        IpAddr::V6(v6) => {
            let [a, b, c, d, ..] = v6.segments();
            IpAddr::V6(Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0))
        }
        v4 @ IpAddr::V4(_) => v4,
    }
}

impl Sources {
    /// A place for a handshake from `from`, unless it already has
    /// [`HANDSHAKES_PER_SOURCE`].
    pub(super) fn enter(&self, from: IpAddr) -> Option<SourceSlot> {
        let source = source(from);
        let mut counts = lock(&self.0);
        let count = counts.entry(source).or_default();
        if *count >= HANDSHAKES_PER_SOURCE {
            return None;
        }
        *count += 1;
        Some(SourceSlot {
            sources: self.clone(),
            source,
        })
    }

    /// How many sources have a handshake in flight, for the tests.
    #[cfg(test)]
    pub(super) fn tracked(&self) -> usize {
        lock(&self.0).len()
    }
}

impl Drop for SourceSlot {
    fn drop(&mut self) {
        let mut counts = lock(&self.sources.0);
        if let Some(count) = counts.get_mut(&self.source) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.source);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    fn ip(last: u8) -> IpAddr {
        Ipv4Addr::new(192, 0, 2, last).into()
    }

    #[test]
    fn a_source_past_its_share_is_refused_while_another_source_still_gets_in() {
        let sources = Sources::default();
        let held: Vec<_> = (0..HANDSHAKES_PER_SOURCE)
            .map(|_| sources.enter(ip(1)).unwrap())
            .collect();

        assert!(sources.enter(ip(1)).is_none());
        assert!(sources.enter(ip(2)).is_some());
        drop(held);
        assert!(sources.enter(ip(1)).is_some());
    }

    #[test]
    fn a_sources_entry_goes_when_its_last_handshake_ends() {
        let sources = Sources::default();
        let (one, two) = (sources.enter(ip(1)).unwrap(), sources.enter(ip(2)).unwrap());
        assert_eq!(sources.tracked(), 2);

        drop(one);
        assert_eq!(sources.tracked(), 1);
        drop(two);
        assert_eq!(sources.tracked(), 0);
    }

    #[test]
    fn a_refusal_leaves_no_entry_behind() {
        let sources = Sources::default();
        let held: Vec<_> = (0..HANDSHAKES_PER_SOURCE)
            .map(|_| sources.enter(ip(1)).unwrap())
            .collect();
        assert!(sources.enter(ip(1)).is_none());
        drop(held);
        assert_eq!(sources.tracked(), 0);
    }

    #[test]
    fn an_ipv6_host_counts_as_its_64_and_a_mapped_ipv4_as_its_ipv4() {
        let sources = Sources::default();
        let first: IpAddr = "2001:db8:1:2::1".parse().unwrap();
        let held: Vec<_> = (0..HANDSHAKES_PER_SOURCE)
            .map(|_| sources.enter(first).unwrap())
            .collect();
        assert!(
            sources
                .enter("2001:db8:1:2::ffff".parse().unwrap())
                .is_none()
        );
        assert!(sources.enter("2001:db8:1:3::1".parse().unwrap()).is_some());

        let v4 = sources.enter(ip(9)).unwrap();
        let mapped: IpAddr = "::ffff:192.0.2.9".parse().unwrap();
        let more: Vec<_> = (1..HANDSHAKES_PER_SOURCE)
            .map(|_| sources.enter(mapped).unwrap())
            .collect();
        assert!(sources.enter(ip(9)).is_none());
        drop((held, v4, more));
    }
}
