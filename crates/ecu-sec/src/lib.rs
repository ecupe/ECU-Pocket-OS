//! # ecu-sec
//!
//! Opt-in security tools for networks you own or are authorized to test.
//! v0.2 provides one tool: an asynchronous ICMP echo ("ping") sweep for host
//! discovery.
//!
//! * [`cidr`]   — IPv4 CIDR parsing and host enumeration (std only).
//! * [`scope`]  — which ranges may be swept: private ranges by default, public
//!   ranges only with an explicit opt-in, multicast/reserved never.
//! * [`probe`]  — the [`Prober`] trait and the platform ICMP prober.
//! * [`sweep`]  — bounded-concurrency sweep on tokio with timeouts and retries.
//! * [`icmp`]   — echo request/reply encoding (pure, unit-tested everywhere).
//!
//! ## Privileges
//! No administrator or root rights are used. Windows uses the IcmpSendEcho
//! API (no elevation needed); Linux and macOS use unprivileged ICMP datagram
//! sockets (on Linux this requires `net.ipv4.ping_group_range` to include the
//! user, which is the default on current Ubuntu, Debian and Fedora).
//!
//! ## Policy
//! The caller is responsible for the opt-in (`network.enabled`). This crate
//! enforces the range policy and size limits itself, so no front end can
//! sweep a range the policy forbids.

pub mod cidr;
pub mod error;
pub mod icmp;
pub mod probe;
pub mod scope;
pub mod sweep;
mod sys;

pub use cidr::Ipv4Net;
pub use error::SecError;
pub use probe::{IcmpProber, Prober};
pub use scope::{RangeClass, ScopePolicy};
pub use sweep::{HostResult, SweepConfig, SweepReport};
