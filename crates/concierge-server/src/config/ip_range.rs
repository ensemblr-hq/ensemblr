//! IP addresses and CIDR ranges in the config file, such as `"::1"` or
//! `"172.16.0.0/12"`.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use serde::{Deserialize, Deserializer, de};

/// A range of IP addresses: a network and how many of its leading bits
/// count. A bare address is a range of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpRange {
    network: IpAddr,
    prefix: u8,
}

impl IpRange {
    /// The range of `prefix` leading bits of `address`. Bits after the
    /// prefix are dropped, so `10.1.2.3/8` is `10.0.0.0/8`.
    ///
    /// # Errors
    ///
    /// [`InvalidIpRange`] when `prefix` is longer than the address.
    pub fn new(address: IpAddr, prefix: u8) -> Result<Self, InvalidIpRange> {
        let address = address.to_canonical();
        if prefix > bits(address) {
            return Err(InvalidIpRange(format!("{address}/{prefix}")));
        }
        Ok(Self {
            network: mask(address, prefix),
            prefix,
        })
    }

    /// The range of the one address `address`.
    #[must_use]
    pub fn single(address: IpAddr) -> Self {
        let address = address.to_canonical();
        Self {
            network: address,
            prefix: bits(address),
        }
    }

    /// Whether `address` is in the range. An IPv4 address written as
    /// IPv6, `::ffff:a.b.c.d`, counts as the IPv4 address.
    #[must_use]
    pub fn contains(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        address.is_ipv4() == self.network.is_ipv4() && mask(address, self.prefix) == self.network
    }

    /// Loopback: `127.0.0.0/8` and `::1`.
    #[must_use]
    pub fn loopback() -> Vec<Self> {
        vec![
            Self {
                network: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 0)),
                prefix: 8,
            },
            Self::single(IpAddr::V6(Ipv6Addr::LOCALHOST)),
        ]
    }
}

/// How many bits the address has.
const fn bits(address: IpAddr) -> u8 {
    match address {
        IpAddr::V4(_) => 32,
        IpAddr::V6(_) => 128,
    }
}

/// `address` with every bit after the first `prefix` cleared.
fn mask(address: IpAddr, prefix: u8) -> IpAddr {
    match address {
        IpAddr::V4(v4) => {
            let kept = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V4(Ipv4Addr::from(u32::from(v4) & kept))
        }
        IpAddr::V6(v6) => {
            let kept = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V6(Ipv6Addr::from(u128::from(v6) & kept))
        }
    }
}

impl fmt::Display for IpRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.prefix == bits(self.network) {
            write!(f, "{}", self.network)
        } else {
            write!(f, "{}/{}", self.network, self.prefix)
        }
    }
}

/// Text that isn't an IP address or a CIDR range.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "\"{0}\" isn't an IP address or a CIDR range such as \"127.0.0.1\", \"::1\" or \"172.16.0.0/12\""
)]
pub struct InvalidIpRange(String);

impl FromStr for IpRange {
    type Err = InvalidIpRange;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidIpRange(text.to_owned());
        let trimmed = text.trim();
        match trimmed.split_once('/') {
            None => trimmed.parse().map(Self::single).map_err(|_| invalid()),
            Some((address, prefix)) => {
                let address: IpAddr = address.parse().map_err(|_| invalid())?;
                if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(invalid());
                }
                let prefix: u8 = prefix.parse().map_err(|_| invalid())?;
                Self::new(address, prefix).map_err(|_| invalid())
            }
        }
    }
}

impl<'de> Deserialize<'de> for IpRange {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::IpRange;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn range(text: &str) -> IpRange {
        text.parse().unwrap()
    }

    #[test]
    fn a_range_holds_the_addresses_under_its_prefix() {
        let docker = range("172.16.0.0/12");
        assert!(docker.contains(ip("172.18.0.2")));
        assert!(docker.contains(ip("172.31.255.255")));
        assert!(!docker.contains(ip("172.32.0.1")));
        assert!(!docker.contains(ip("::1")));
        let v6 = range("fd00::/8");
        assert!(v6.contains(ip("fd12:3456::1")));
        assert!(!v6.contains(ip("fe80::1")));
        assert!(range("0.0.0.0/0").contains(ip("203.0.113.9")));
    }

    #[test]
    fn a_bare_address_is_a_range_of_one() {
        let one = range("127.0.0.1");
        assert!(one.contains(ip("127.0.0.1")));
        assert!(!one.contains(ip("127.0.0.2")));
        assert_eq!(one.to_string(), "127.0.0.1");
        assert_eq!(range("10.1.2.3/8").to_string(), "10.0.0.0/8");
    }

    #[test]
    fn an_ipv4_address_written_as_ipv6_counts_as_ipv4() {
        assert!(range("127.0.0.0/8").contains(ip("::ffff:127.0.0.1")));
        assert!(range("::ffff:10.0.0.1").contains(ip("10.0.0.1")));
    }

    #[test]
    fn loopback_is_both_families() {
        let loopback = IpRange::loopback();
        assert!(
            loopback
                .iter()
                .any(|range| range.contains(ip("127.0.0.53")))
        );
        assert!(loopback.iter().any(|range| range.contains(ip("::1"))));
        assert!(!loopback.iter().any(|range| range.contains(ip("10.0.0.1"))));
    }

    #[test]
    fn text_that_isnt_a_range_is_refused_by_name() {
        for text in [
            "",
            "localhost",
            "10.0.0.0/33",
            "::/129",
            "10.0.0.0/",
            "10.0.0.0/+8",
            "10.0.0/8",
            "10.0.0.0/8/8",
        ] {
            let error = text.parse::<IpRange>().unwrap_err();
            assert!(
                error.to_string().starts_with(&format!("\"{text}\"")),
                "{error}"
            );
        }
    }
}
