//! Error types for `ecu-sec`.

use crate::scope::RangeClass;

#[derive(Debug, thiserror::Error)]
pub enum SecError {
    #[error("`{0}` is not an IPv4 CIDR range (expected e.g. 192.168.1.0/24)")]
    InvalidCidr(String),

    #[error("IPv6 sweeps are not supported (an IPv6 /64 has 18 quintillion addresses)")]
    Ipv6Unsupported,

    #[error("{net} has {hosts} addresses; the limit is {max} (a /16). Sweep a smaller range")]
    TooLarge { net: String, hosts: u64, max: u64 },

    #[error(
        "{net} is a public range. Only sweep networks you own or are authorized to test; \
         re-run with --allow-public if you are"
    )]
    PublicRange { net: String },

    #[error("{net} is {class} address space and is never swept")]
    Forbidden { net: String, class: RangeClass },

    #[error("invalid sweep setting: {0}")]
    InvalidConfig(String),

    #[error("ICMP is unavailable for this user: {0}")]
    IcmpUnavailable(String),

    #[error("could not start the async runtime: {0}")]
    Runtime(#[source] std::io::Error),
}

impl SecError {
    /// `true` for errors caused by the range policy (exit code "refused").
    pub fn is_policy(&self) -> bool {
        matches!(
            self,
            Self::TooLarge { .. } | Self::PublicRange { .. } | Self::Forbidden { .. }
        )
    }

    /// `true` for errors caused by malformed user input (exit code "usage").
    pub fn is_usage(&self) -> bool {
        matches!(
            self,
            Self::InvalidCidr(_) | Self::Ipv6Unsupported | Self::InvalidConfig(_)
        )
    }
}
