//! Linux / macOS: unprivileged ICMP datagram sockets (no root, no
//! CAP_NET_RAW). On Linux the user must be inside `net.ipv4.ping_group_range`
//! (the default on current Ubuntu, Debian and Fedora); macOS allows it for all
//! users. All code here is safe Rust.

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use tokio::net::UdpSocket;

use crate::error::SecError;
use crate::icmp;

pub const METHOD: &str = "ICMP datagram socket";

fn icmp_socket() -> io::Result<Socket> {
    Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4))
}

pub fn preflight() -> Result<(), SecError> {
    match icmp_socket() {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Err(SecError::IcmpUnavailable(
            "unprivileged ICMP sockets are disabled. On Linux allow them with \
             `sudo sysctl -w net.ipv4.ping_group_range=\"0 2147483647\"` (ECU never runs as root)"
                .into(),
        )),
        Err(e) => Err(SecError::IcmpUnavailable(e.to_string())),
    }
}

/// A socket connected to `ip`, so the kernel only delivers that host's replies.
fn open(ip: Ipv4Addr) -> io::Result<UdpSocket> {
    let sock = icmp_socket()?;
    sock.set_nonblocking(true)?;
    sock.connect(&SockAddr::from(SocketAddrV4::new(ip, 0)))?;
    let std_sock: std::net::UdpSocket = sock.into();
    UdpSocket::from_std(std_sock)
}

fn is_unreachable(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::HostUnreachable
            | io::ErrorKind::NetworkUnreachable
    )
}

pub async fn echo(
    ip: Ipv4Addr,
    timeout: Duration,
    id: u16,
    seq: u16,
) -> io::Result<Option<Duration>> {
    let sock = open(ip)?;
    let packet = icmp::echo_request(id, seq, &icmp::payload(ip));
    let start = Instant::now();
    match sock.send(&packet).await {
        Ok(_) => {}
        Err(e) if is_unreachable(&e) => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut buf = [0u8; 1500];
    loop {
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Ok(None);
        }
        match tokio::time::timeout(remaining, sock.recv(&mut buf)).await {
            Err(_) => return Ok(None), // timed out
            Ok(Err(e)) if is_unreachable(&e) => return Ok(None),
            Ok(Err(e)) => return Err(e),
            Ok(Ok(n)) => {
                if icmp::parse_echo_reply(&buf[..n]).is_some_and(|r| r.answers(ip, seq)) {
                    return Ok(Some(start.elapsed()));
                }
                // Not ours (e.g. a late reply to an earlier attempt): keep waiting.
            }
        }
    }
}
