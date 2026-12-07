//! Probers: how a single host is checked.

use std::future::Future;
use std::io;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use crate::error::SecError;
use crate::sys;

/// Checks whether one host answers.
pub trait Prober: Send + Sync + 'static {
    /// Human-readable method, e.g. `Windows IcmpSendEcho`.
    fn method(&self) -> &'static str;

    /// One attempt. `Ok(Some(rtt))`: the host replied. `Ok(None)`: no reply
    /// within `timeout` (or unreachable). `Err`: a local failure.
    fn probe(
        &self,
        ip: Ipv4Addr,
        timeout: Duration,
    ) -> impl Future<Output = io::Result<Option<Duration>>> + Send;
}

/// ICMP echo using the platform's unprivileged mechanism:
/// IcmpSendEcho on Windows, ICMP datagram sockets on Linux and macOS.
pub struct IcmpProber {
    id: u16,
    seq: AtomicU16,
}

impl IcmpProber {
    /// Check that ICMP can be used by this (non-elevated) user.
    pub fn new() -> Result<Self, SecError> {
        sys::preflight()?;
        // Identifier: low bits of the process id (Linux replaces it anyway).
        let id = (std::process::id() & 0xFFFF) as u16;
        Ok(Self {
            id,
            seq: AtomicU16::new(1),
        })
    }
}

impl Prober for IcmpProber {
    fn method(&self) -> &'static str {
        sys::METHOD
    }

    fn probe(
        &self,
        ip: Ipv4Addr,
        timeout: Duration,
    ) -> impl Future<Output = io::Result<Option<Duration>>> + Send {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        sys::echo(ip, timeout, self.id, seq)
    }
}
