//! Platform ICMP back ends. Each exposes `METHOD`, `preflight()` and
//! `echo(ip, timeout, id, seq)`.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{METHOD, echo, preflight};

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{METHOD, echo, preflight};

#[cfg(not(any(unix, windows)))]
mod unsupported {
    use std::{io, net::Ipv4Addr, time::Duration};

    use crate::error::SecError;

    pub const METHOD: &str = "unsupported";

    pub fn preflight() -> Result<(), SecError> {
        Err(SecError::IcmpUnavailable(
            "no ICMP back end for this platform".into(),
        ))
    }

    pub async fn echo(_: Ipv4Addr, _: Duration, _: u16, _: u16) -> io::Result<Option<Duration>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no ICMP back end",
        ))
    }
}
#[cfg(not(any(unix, windows)))]
pub use unsupported::{METHOD, echo, preflight};
