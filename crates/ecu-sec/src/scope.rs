//! Range policy: what may be swept.
//!
//! * Private, CGNAT (Tailscale), link-local and loopback ranges are allowed.
//! * Public ranges are refused unless the user explicitly passes
//!   `--allow-public` (for networks they own or are authorized to test).
//! * Multicast, broadcast, "this network" (0.0.0.0/8), benchmarking,
//!   documentation and reserved space are never swept.
//! * At most a /16 (65 534 hosts).

use std::fmt;

use crate::cidr::Ipv4Net;
use crate::error::SecError;

/// Largest range that may be swept: a /16.
pub const MAX_HOSTS: u64 = 65_534;

/// Classification of a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeClass {
    /// RFC 1918: 10/8, 172.16/12, 192.168/16.
    Private,
    /// RFC 6598 shared address space, used by Tailscale and carrier NAT.
    Cgnat,
    /// RFC 3927 link-local.
    LinkLocal,
    Loopback,
    /// Anything routable on the internet.
    Public,
    /// Multicast, reserved, documentation, benchmarking, 0.0.0.0/8, broadcast.
    Reserved,
}

impl RangeClass {
    pub fn is_local(self) -> bool {
        matches!(
            self,
            Self::Private | Self::Cgnat | Self::LinkLocal | Self::Loopback
        )
    }
}

impl fmt::Display for RangeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Private => "private",
            Self::Cgnat => "CGNAT / Tailscale",
            Self::LinkLocal => "link-local",
            Self::Loopback => "loopback",
            Self::Public => "public",
            Self::Reserved => "reserved or multicast",
        })
    }
}

const fn n(a: u8, b: u8, c: u8, d: u8, prefix: u8) -> (u32, u8) {
    (u32::from_be_bytes([a, b, c, d]), prefix)
}

const LOCAL: &[((u32, u8), RangeClass)] = &[
    (n(10, 0, 0, 0, 8), RangeClass::Private),
    (n(172, 16, 0, 0, 12), RangeClass::Private),
    (n(192, 168, 0, 0, 16), RangeClass::Private),
    (n(100, 64, 0, 0, 10), RangeClass::Cgnat),
    (n(169, 254, 0, 0, 16), RangeClass::LinkLocal),
    (n(127, 0, 0, 0, 8), RangeClass::Loopback),
];

/// Never swept, regardless of flags (IANA special-purpose registry).
const RESERVED: &[(u32, u8)] = &[
    n(0, 0, 0, 0, 8),       // "this network"
    n(192, 0, 0, 0, 24),    // IETF protocol assignments
    n(192, 0, 2, 0, 24),    // TEST-NET-1
    n(198, 18, 0, 0, 15),   // benchmarking
    n(198, 51, 100, 0, 24), // TEST-NET-2
    n(203, 0, 113, 0, 24),  // TEST-NET-3
    n(224, 0, 0, 0, 4),     // multicast
    n(240, 0, 0, 0, 4),     // reserved + 255.255.255.255 broadcast
];

fn block((addr, prefix): (u32, u8)) -> Ipv4Net {
    Ipv4Net::new(addr.into(), prefix).expect("valid constant")
}

/// Classify a range. A range that is not entirely inside one local block is
/// treated as public; one that touches reserved space is `Reserved`.
pub fn classify(net: &Ipv4Net) -> RangeClass {
    if RESERVED.iter().any(|r| block(*r).overlaps(net)) {
        return RangeClass::Reserved;
    }
    LOCAL
        .iter()
        .find(|(b, _)| block(*b).contains_net(net))
        .map(|(_, class)| *class)
        .unwrap_or(RangeClass::Public)
}

/// The policy applied before any packet is sent.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScopePolicy {
    /// Set only by an explicit `--allow-public`.
    pub allow_public: bool,
}

impl ScopePolicy {
    /// Check a range against the policy. Returns its class on success.
    pub fn check(&self, net: &Ipv4Net) -> Result<RangeClass, SecError> {
        let name = net.to_string();
        if net.host_count() > MAX_HOSTS {
            return Err(SecError::TooLarge {
                net: name,
                hosts: net.host_count(),
                max: MAX_HOSTS,
            });
        }
        match classify(net) {
            RangeClass::Reserved => Err(SecError::Forbidden {
                net: name,
                class: RangeClass::Reserved,
            }),
            RangeClass::Public if !self.allow_public => Err(SecError::PublicRange { net: name }),
            class => Ok(class),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(s: &str) -> Ipv4Net {
        s.parse().unwrap()
    }

    #[test]
    fn classifies_local_ranges() {
        assert_eq!(classify(&net("192.168.1.0/24")), RangeClass::Private);
        assert_eq!(classify(&net("10.20.0.0/16")), RangeClass::Private);
        assert_eq!(classify(&net("172.31.255.0/24")), RangeClass::Private);
        assert_eq!(classify(&net("100.100.1.0/24")), RangeClass::Cgnat);
        assert_eq!(classify(&net("169.254.10.0/24")), RangeClass::LinkLocal);
        assert_eq!(classify(&net("127.0.0.1/32")), RangeClass::Loopback);
    }

    #[test]
    fn classifies_public_and_reserved() {
        assert_eq!(classify(&net("8.8.8.0/24")), RangeClass::Public);
        assert_eq!(
            classify(&net("172.32.0.0/24")),
            RangeClass::Public,
            "just outside 172.16/12"
        );
        assert_eq!(
            classify(&net("192.168.0.0/15")),
            RangeClass::Public,
            "straddles 192.168/16"
        );
        assert_eq!(classify(&net("224.0.0.0/24")), RangeClass::Reserved);
        assert_eq!(classify(&net("255.255.255.255/32")), RangeClass::Reserved);
        assert_eq!(classify(&net("0.0.0.0/8")), RangeClass::Reserved);
        assert_eq!(classify(&net("192.0.2.0/24")), RangeClass::Reserved);
    }

    #[test]
    fn default_policy_refuses_public() {
        let p = ScopePolicy::default();
        assert!(p.check(&net("192.168.1.0/24")).is_ok());
        assert!(matches!(
            p.check(&net("8.8.8.0/24")),
            Err(SecError::PublicRange { .. })
        ));
    }

    #[test]
    fn allow_public_unlocks_public_but_never_reserved() {
        let p = ScopePolicy { allow_public: true };
        assert_eq!(p.check(&net("8.8.8.0/24")).unwrap(), RangeClass::Public);
        assert!(matches!(
            p.check(&net("224.0.0.0/24")),
            Err(SecError::Forbidden { .. })
        ));
    }

    #[test]
    fn size_cap_is_a_slash_16() {
        let p = ScopePolicy { allow_public: true };
        assert!(p.check(&net("10.1.0.0/16")).is_ok());
        assert!(matches!(
            p.check(&net("10.0.0.0/15")),
            Err(SecError::TooLarge { .. })
        ));
        assert!(matches!(
            p.check(&net("0.0.0.0/0")),
            Err(SecError::TooLarge { .. })
        ));
    }
}
