//! Which addresses are this computer's or its local network's, which an
//! answer must never make a daemon reach.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

/// Whether `address` is this computer's or its local network's.
#[must_use]
pub fn is_local_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_local_v4(address),
        IpAddr::V6(address) => is_local_v6(address),
    }
}

/// Whether `url` names this computer or its local network by name or
/// address, as written. What a name resolves to is checked when a fetch
/// connects (`fetch`'s resolver).
#[must_use]
pub fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            let last = name.rsplit('.').next().unwrap_or_default();
            last == "localhost" || (last == "local" && name.contains('.'))
        }
        Some(Host::Ipv4(address)) => is_local_v4(address),
        Some(Host::Ipv6(address)) => is_local_v6(address),
        None => true,
    }
}

fn is_local_v4(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_broadcast()
        // 0.0.0.0/8, "this network".
        || first == 0
        // 100.64.0.0/10, carrier-grade NAT and tailnets.
        || (first == 100 && (64..128).contains(&second))
        // 198.18.0.0/15, benchmarking, which some networks route inside.
        || (first == 198 && (18..20).contains(&second))
}

/// Whether `address` is one only this machine or its network reaches.
///
/// Some forms carry an IPv4 address and lead to it: an IPv4-mapped one,
/// NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16`) and the old IPv4-compatible
/// `::a.b.c.d`, which `::` and `::1` are read as too. The rest that is local
/// is unique local (`fc00::/7`) or link local (`fe80::/10`).
fn is_local_v6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_local_v4(mapped);
    }
    let segments = address.segments();
    let embedded = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] || segments[..6] == [0; 6] {
        return is_local_v4(embedded(segments[6], segments[7]));
    }
    if segments[0] == 0x2002 {
        return is_local_v4(embedded(segments[1], segments[2]));
    }
    let first = segments[0];
    (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::{is_local, is_local_ip};

    fn url(text: &str) -> Url {
        Url::parse(text).expect("a URL")
    }

    #[test]
    fn an_ipv4_address_carried_in_ipv6_is_checked_as_itself() {
        let local = |text: &str| is_local_ip(text.parse().expect("an address"));
        assert!(local("64:ff9b::10.0.0.1"));
        assert!(local("2002:c0a8:0101::1"));
        assert!(local("::127.0.0.1"));
        assert!(local("0.1.2.3"));
        assert!(local("198.18.0.5"));
        assert!(!local("64:ff9b::93.184.215.14"));
        assert!(!local("2606:4700::1111"));
    }

    #[test]
    fn this_computer_and_its_network_are_named_local_as_written() {
        for local in [
            "https://localhost/a.png",
            "https://printer.local/a.png",
            "https://127.0.0.1/a.png",
            "https://10.1.2.3/a.png",
            "https://172.16.0.1/a.png",
            "https://192.168.0.1/a.png",
            "https://169.254.169.254/latest/meta-data",
            "https://100.100.1.1/a.png",
            "https://[::1]/a.png",
            "https://[fd00::1]/a.png",
            "https://[fe80::1]/a.png",
            "https://[::ffff:10.0.0.1]/a.png",
        ] {
            assert!(is_local(&url(local)), "{local}");
        }
        for public in ["https://example.com/a.png", "https://93.184.215.14/a.png"] {
            assert!(!is_local(&url(public)), "{public}");
        }
    }
}
