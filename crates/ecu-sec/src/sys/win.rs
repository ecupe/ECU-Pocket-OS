//! Windows: the IcmpSendEcho API from iphlpapi.dll. It needs no elevation,
//! unlike raw ICMP sockets.
//!
//! This is the only module in the workspace allowed to use `unsafe`
//! (DECISIONS.md D8). Every unsafe block is a single FFI call or a read of
//! the buffer that call filled, with its invariants stated beside it.
#![allow(unsafe_code)]

use std::io;
use std::net::Ipv4Addr;
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    ICMP_ECHO_REPLY, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
};

use crate::error::SecError;
use crate::icmp;

pub const METHOD: &str = "Windows IcmpSendEcho";

/// IP_SUCCESS from ipexport.h.
const IP_SUCCESS: u32 = 0;
/// IP_STATUS codes (IP_BUF_TOO_SMALL .. IP_GENERAL_FAILURE) describe the
/// outcome for the remote host (timed out, unreachable, TTL expired, …).
const IP_STATUS_RANGE: std::ops::RangeInclusive<u32> = 11_000..=11_050;

/// Owned ICMP handle, closed on drop.
struct IcmpHandle(HANDLE);

impl IcmpHandle {
    fn open() -> io::Result<Self> {
        // SAFETY: IcmpCreateFile takes no arguments and returns either a valid
        // handle or an error (the binding converts INVALID_HANDLE_VALUE).
        unsafe { IcmpCreateFile() }
            .map(Self)
            .map_err(io::Error::other)
    }
}

impl Drop for IcmpHandle {
    fn drop(&mut self) {
        // SAFETY: self.0 came from a successful IcmpCreateFile and is closed
        // exactly once, here.
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}

pub fn preflight() -> Result<(), SecError> {
    IcmpHandle::open()
        .map(drop)
        .map_err(|e| SecError::IcmpUnavailable(e.to_string()))
}

pub async fn echo(
    ip: Ipv4Addr,
    timeout: Duration,
    _id: u16,
    _seq: u16,
) -> io::Result<Option<Duration>> {
    // IcmpSendEcho blocks; run it on tokio's blocking pool.
    tokio::task::spawn_blocking(move || echo_blocking(ip, timeout))
        .await
        .map_err(io::Error::other)?
}

fn echo_blocking(ip: Ipv4Addr, timeout: Duration) -> io::Result<Option<Duration>> {
    let handle = IcmpHandle::open()?;
    let payload = icmp::payload(ip);
    // Docs: the reply buffer must hold one ICMP_ECHO_REPLY plus the request
    // data plus 8 bytes (room for an ICMP error message). Add slack.
    let mut reply = vec![0u8; size_of::<ICMP_ECHO_REPLY>() + payload.len() + 8 + 64];
    let dest = u32::from_ne_bytes(ip.octets()); // IPAddr is network byte order in memory
    let timeout_ms = u32::try_from(timeout.as_millis())
        .unwrap_or(u32::MAX)
        .max(1);

    // SAFETY: `handle` is a live ICMP handle; `payload` and `reply` are valid
    // for reads/writes of the lengths passed (both fit in u16/u32: payload is
    // 12 bytes, reply < 200 bytes); no IP options are passed.
    let count = unsafe {
        IcmpSendEcho(
            handle.0,
            dest,
            payload.as_ptr().cast(),
            payload.len() as u16,
            None,
            reply.as_mut_ptr().cast(),
            reply.len() as u32,
            timeout_ms,
        )
    };
    if count == 0 {
        let err = io::Error::last_os_error();
        return match err.raw_os_error().map(|c| c as u32) {
            Some(code) if IP_STATUS_RANGE.contains(&code) => Ok(None), // timed out / unreachable
            _ => Err(err),
        };
    }
    // SAFETY: count >= 1, so IcmpSendEcho wrote at least one ICMP_ECHO_REPLY
    // at the start of `reply`, which is longer than the struct. The Vec<u8>
    // is only byte-aligned, hence read_unaligned. The struct's pointer fields
    // (Data, Options.OptionsData) are not dereferenced.
    let r: ICMP_ECHO_REPLY = unsafe { std::ptr::read_unaligned(reply.as_ptr().cast()) };
    if r.Status == IP_SUCCESS && r.Address == dest {
        Ok(Some(Duration::from_millis(u64::from(r.RoundTripTime))))
    } else {
        Ok(None) // e.g. "destination host unreachable" reported by the gateway
    }
}
