//! IPv4 CIDR parsing and host enumeration (std only).

use std::fmt;
use std::net::Ipv4Addr;
use std::str::FromStr;

use crate::error::SecError;

/// An IPv4 network, normalised to its network address
/// (`192.168.1.77/24` → `192.168.1.0/24`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ipv4Net {
    network: Ipv4Addr,
    prefix: u8,
}

impl Ipv4Net {
    /// Build from an address and prefix length (0–32).
    pub fn new(addr: Ipv4Addr, prefix: u8) -> Result<Self, SecError> {
        if prefix > 32 {
            return Err(SecError::InvalidCidr(format!("{addr}/{prefix}")));
        }
        let network = Ipv4Addr::from(u32::from(addr) & mask(prefix));
        Ok(Self { network, prefix })
    }

    pub fn network(&self) -> Ipv4Addr {
        self.network
    }

    pub fn prefix(&self) -> u8 {
        self.prefix
    }

    /// Last address of the range (the broadcast address for prefix ≤ 30).
    pub fn last(&self) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.network) | !mask(self.prefix))
    }

    /// Total addresses in the range, including network and broadcast.
    pub fn size(&self) -> u64 {
        1u64 << (32 - u32::from(self.prefix))
    }

    /// Number of usable host addresses: excludes the network and broadcast
    /// addresses, except for /31 (point-to-point, RFC 3021) and /32.
    pub fn host_count(&self) -> u64 {
        match self.prefix {
            32 => 1,
            31 => 2,
            _ => self.size() - 2,
        }
    }

    /// Iterate over usable host addresses in ascending order.
    pub fn hosts(&self) -> impl Iterator<Item = Ipv4Addr> + use<> {
        let start = u32::from(self.network);
        let end = u32::from(self.last());
        let (first, last) = match self.prefix {
            31 | 32 => (start, end),
            _ => (start + 1, end - 1),
        };
        (first..=last).map(Ipv4Addr::from)
    }

    /// `true` if `other` lies entirely inside `self`.
    pub fn contains_net(&self, other: &Ipv4Net) -> bool {
        other.prefix >= self.prefix
            && u32::from(other.network) & mask(self.prefix) == u32::from(self.network)
    }

    /// `true` if the two ranges share any address.
    pub fn overlaps(&self, other: &Ipv4Net) -> bool {
        self.contains_net(other) || other.contains_net(self)
    }
}

fn mask(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - u32::from(prefix))
    }
}

impl FromStr for Ipv4Net {
    type Err = SecError;

    /// Accepts `a.b.c.d/nn` or a bare address (treated as /32).
    fn from_str(s: &str) -> Result<Self, SecError> {
        let s = s.trim();
        if s.contains(':') {
            return Err(SecError::Ipv6Unsupported);
        }
        let bad = || SecError::InvalidCidr(s.to_owned());
        let (addr, prefix) = match s.split_once('/') {
            Some((a, p)) => {
                // Reject "+24", " 24", "024"-style ambiguity: digits only, max 2.
                if p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(bad());
                }
                (a, p.parse::<u8>().map_err(|_| bad())?)
            }
            None => (s, 32),
        };
        // std's parser rejects leading zeros and out-of-range octets.
        let addr: Ipv4Addr = addr.parse().map_err(|_| bad())?;
        Ipv4Net::new(addr, prefix).map_err(|_| bad())
    }
}

impl fmt::Display for Ipv4Net {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.network, self.prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(s: &str) -> Ipv4Net {
        s.parse().unwrap()
    }

    #[test]
    fn parses_and_normalises() {
        let n = net("192.168.1.77/24");
        assert_eq!(n.network(), Ipv4Addr::new(192, 168, 1, 0));
        assert_eq!(n.prefix(), 24);
        assert_eq!(n.to_string(), "192.168.1.0/24");
        assert_eq!(n.last(), Ipv4Addr::new(192, 168, 1, 255));
    }

    #[test]
    fn bare_address_is_a_slash_32() {
        let n = net("10.0.0.5");
        assert_eq!((n.prefix(), n.host_count()), (32, 1));
        assert_eq!(
            n.hosts().collect::<Vec<_>>(),
            vec![Ipv4Addr::new(10, 0, 0, 5)]
        );
    }

    #[test]
    fn host_counts_and_bounds() {
        let n = net("192.168.1.0/24");
        assert_eq!(n.host_count(), 254);
        let hosts: Vec<_> = n.hosts().collect();
        assert_eq!(hosts.len(), 254);
        assert_eq!(hosts.first(), Some(&Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(hosts.last(), Some(&Ipv4Addr::new(192, 168, 1, 254)));

        assert_eq!(net("10.0.0.0/30").hosts().count(), 2);
        assert_eq!(
            net("10.0.0.0/31").hosts().count(),
            2,
            "RFC 3021 point-to-point"
        );
        assert_eq!(net("10.0.0.0/16").host_count(), 65_534);
        assert_eq!(net("0.0.0.0/0").size(), 1 << 32);
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "",
            "192.168.1.0/",
            "192.168.1.0/33",
            "192.168.1.0/-1",
            "192.168.1.0/+8",
            "192.168.1/24",
            "192.168.1.256/24",
            "192.168.01.1/24",
            "abc/24",
            "192.168.1.0/24/1",
            "192.168.1.0/024",
        ] {
            assert!(
                matches!(bad.parse::<Ipv4Net>(), Err(SecError::InvalidCidr(_))),
                "{bad:?} accepted"
            );
        }
        assert!(matches!(
            "fe80::/64".parse::<Ipv4Net>(),
            Err(SecError::Ipv6Unsupported)
        ));
    }

    #[test]
    fn containment_and_overlap() {
        let a = net("192.168.0.0/16");
        let b = net("192.168.4.0/24");
        let c = net("192.169.0.0/24");
        assert!(a.contains_net(&b));
        assert!(!b.contains_net(&a));
        assert!(a.overlaps(&b) && b.overlaps(&a));
        assert!(!a.overlaps(&c));
    }
}
