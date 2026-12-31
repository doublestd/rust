//! IP address classification that `std::net` has only on nightly.
//!
//! [`Ipv4Addr::is_global`], `is_shared`, `is_benchmarking`, `is_reserved` and
//! [`Ipv6Addr::is_global`] / `is_documentation` are unstable. These functions follow the
//! same rules (the [IANA special-purpose address registries]), so code written against them
//! can switch to the std methods once they're stable.
//!
//! Every function takes anything that converts into an [`IpAddr`]: an `IpAddr`, an
//! [`Ipv4Addr`] or an [`Ipv6Addr`].
//!
//! [IANA special-purpose address registries]: https://www.iana.org/assignments/iana-ipv4-special-registry/
//!
//! ```
//! use std::net::{IpAddr, Ipv4Addr};
//! use doublestd::net::is_global;
//!
//! // Refuse to connect to anything that isn't on the public internet (SSRF guard).
//! let target: IpAddr = "169.254.169.254".parse().unwrap(); // cloud metadata endpoint
//! assert!(!is_global(target));
//! assert!(is_global(Ipv4Addr::new(8, 8, 8, 8)));
//! ```

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Returns `true` if the address is globally reachable: not private, loopback, link-local,
/// shared (CGNAT), documentation, benchmarking, reserved or otherwise special-purpose.
///
/// IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) are never global, like in std. Unwrap them
/// with [`Ipv6Addr::to_ipv4_mapped`] first if you want them judged as IPv4.
///
/// ```
/// use std::net::{Ipv4Addr, Ipv6Addr};
/// use doublestd::net::is_global;
///
/// assert!(is_global(Ipv4Addr::new(1, 1, 1, 1)));
/// assert!(!is_global(Ipv4Addr::new(10, 0, 0, 1)));
/// assert!(!is_global(Ipv4Addr::new(100, 64, 0, 1)));
/// assert!(is_global("2606:4700::1111".parse::<Ipv6Addr>().unwrap()));
/// assert!(!is_global(Ipv6Addr::LOCALHOST));
/// ```
pub fn is_global(ip: impl Into<IpAddr>) -> bool {
    match ip.into() {
        IpAddr::V4(ip) => is_global_v4(ip),
        IpAddr::V6(ip) => is_global_v6(ip),
    }
}

/// Returns `true` for the shared address space `100.64.0.0/10` (RFC 6598), used by
/// carrier-grade NAT. Always `false` for IPv6.
///
/// ```
/// use std::net::Ipv4Addr;
/// use doublestd::net::is_shared;
///
/// assert!(is_shared(Ipv4Addr::new(100, 64, 0, 1)));
/// assert!(!is_shared(Ipv4Addr::new(100, 128, 0, 1)));
/// ```
pub fn is_shared(ip: impl Into<IpAddr>) -> bool {
    match ip.into() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            a == 100 && b & 0b1100_0000 == 0b0100_0000
        }
        IpAddr::V6(_) => false,
    }
}

/// Returns `true` for the benchmarking ranges `198.18.0.0/15` (RFC 2544) and
/// `2001:2::/48` (RFC 5180).
///
/// ```
/// use std::net::Ipv4Addr;
/// use doublestd::net::is_benchmarking;
///
/// assert!(is_benchmarking(Ipv4Addr::new(198, 19, 255, 255)));
/// assert!(!is_benchmarking(Ipv4Addr::new(198, 20, 0, 0)));
/// ```
pub fn is_benchmarking(ip: impl Into<IpAddr>) -> bool {
    match ip.into() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            a == 198 && b & 0xfe == 18
        }
        IpAddr::V6(ip) => matches!(ip.segments(), [0x2001, 0x2, 0, _, _, _, _, _]),
    }
}

/// Returns `true` for `240.0.0.0/4`, reserved for future use, except the broadcast address
/// `255.255.255.255`. Always `false` for IPv6.
///
/// ```
/// use std::net::Ipv4Addr;
/// use doublestd::net::is_reserved;
///
/// assert!(is_reserved(Ipv4Addr::new(240, 0, 0, 1)));
/// assert!(!is_reserved(Ipv4Addr::BROADCAST));
/// ```
pub fn is_reserved(ip: impl Into<IpAddr>) -> bool {
    match ip.into() {
        IpAddr::V4(ip) => ip.octets()[0] & 0xf0 == 0xf0 && !ip.is_broadcast(),
        IpAddr::V6(_) => false,
    }
}

/// Returns `true` for the documentation ranges: `192.0.2.0/24`, `198.51.100.0/24` and
/// `203.0.113.0/24` for IPv4, and `2001:db8::/32` and `3fff::/20` for IPv6.
///
/// ```
/// use std::net::Ipv6Addr;
/// use doublestd::net::is_documentation;
///
/// assert!(is_documentation("2001:db8::1".parse::<Ipv6Addr>().unwrap()));
/// ```
pub fn is_documentation(ip: impl Into<IpAddr>) -> bool {
    match ip.into() {
        IpAddr::V4(ip) => ip.is_documentation(),
        IpAddr::V6(ip) => matches!(
            ip.segments(),
            [0x2001, 0xdb8, ..] | [0x3fff, 0..=0x0fff, ..]
        ),
    }
}

fn is_global_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, d] = ip.octets();
    !(a == 0 // "this network"
        || ip.is_private()
        || is_shared(ip)
        || ip.is_loopback()
        || ip.is_link_local()
        // IETF protocol assignments; .9 and .10 are globally reachable anycast.
        || (a == 192 && b == 0 && c == 0 && d != 9 && d != 10)
        || ip.is_documentation()
        || is_benchmarking(ip)
        || is_reserved(ip)
        || ip.is_broadcast())
}

fn is_global_v6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    let bits = u128::from_be_bytes(ip.octets());
    !(ip.is_unspecified()
        || ip.is_loopback()
        || matches!(segments, [0, 0, 0, 0, 0, 0xffff, _, _]) // IPv4-mapped
        || matches!(segments, [0x64, 0xff9b, 1, _, _, _, _, _]) // local IPv4/IPv6 translation
        || matches!(segments, [0x100, 0, 0, 0, _, _, _, _]) // discard-only
        // IETF protocol assignments, minus the blocks inside it that are globally reachable.
        || (matches!(segments, [0x2001, b, _, _, _, _, _, _] if b < 0x200)
            && !(bits == 0x2001_0001_0000_0000_0000_0000_0000_0001 // PCP anycast
                || bits == 0x2001_0001_0000_0000_0000_0000_0000_0002 // TURN anycast
                || matches!(segments, [0x2001, 3, _, _, _, _, _, _]) // AMT
                || matches!(segments, [0x2001, 4, 0x112, _, _, _, _, _]) // AS112-v6
                || matches!(segments, [0x2001, 0x20..=0x3f, _, _, _, _, _, _]))) // ORCHIDv2 and DRIP entity tags
        || matches!(segments, [0x2002, _, _, _, _, _, _, _]) // 6to4
        || is_documentation(ip)
        || matches!(segments, [0x5f00, ..]) // SRv6 SIDs
        || ip.is_unique_local()
        || ip.is_unicast_link_local())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }
    fn v6(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    #[test]
    fn global_ipv4() {
        for ip in [
            "1.1.1.1",
            "8.8.8.8",
            "192.0.0.9",
            "192.0.0.10",
            "100.128.0.1",
            "198.20.0.1",
        ] {
            assert!(is_global(v4(ip)), "{ip} should be global");
        }
    }

    #[test]
    fn non_global_ipv4() {
        for ip in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "100.127.255.255",
            "127.0.0.1",
            "127.255.255.255",
            "169.254.169.254",
            "192.0.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "198.18.0.1",
            "198.19.255.255",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            assert!(!is_global(v4(ip)), "{ip} should not be global");
        }
    }

    #[test]
    fn global_ipv6() {
        for ip in [
            "2606:4700::1111",
            "2001:4860:4860::8888",
            "2001:1::1",
            "2001:1::2",
            "2001:3::1",
            "2001:4:112::1",
            "2001:20::1",
            "2001:30::1",
            "2001:3f::1",
        ] {
            assert!(is_global(v6(ip)), "{ip} should be global");
        }
    }

    #[test]
    fn non_global_ipv6() {
        for ip in [
            "::",
            "::1",
            "::ffff:8.8.8.8",
            "::ffff:127.0.0.1",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:1::3",
            "2001:2::1",
            "2001:db8::1",
            "3fff::1",
            "2002::1",
            "5f00::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
        ] {
            assert!(!is_global(v6(ip)), "{ip} should not be global");
        }
    }

    #[test]
    fn range_edges() {
        assert!(is_shared(v4("100.64.0.0")) && is_shared(v4("100.127.255.255")));
        assert!(!is_shared(v4("100.63.255.255")) && !is_shared(v4("100.128.0.0")));
        assert!(!is_benchmarking(v4("198.17.255.255")) && !is_benchmarking(v4("198.20.0.0")));
        assert!(is_benchmarking(v6("2001:2::ffff")) && !is_benchmarking(v6("2001:2:1::")));
        assert!(is_reserved(v4("255.255.255.254")) && !is_reserved(v4("239.255.255.255")));
        assert!(is_documentation(v6("3fff:fff::")) && !is_documentation(v6("3fff:1000::")));
    }

    #[test]
    fn ipv4_only_ranges_are_false_for_ipv6() {
        assert!(!is_shared(v6("::ffff:100.64.0.1")));
        assert!(!is_reserved(v6("::ffff:240.0.0.1")));
    }

    #[test]
    fn accepts_every_address_type() {
        let ip = v4("10.0.0.1");
        assert_eq!(is_global(ip), is_global(IpAddr::V4(ip)));
        assert!(!is_global(Ipv6Addr::LOCALHOST));
    }
}
