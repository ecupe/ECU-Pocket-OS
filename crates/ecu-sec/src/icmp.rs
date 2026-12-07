//! ICMPv4 echo request/reply encoding. Pure functions, unit-tested on every
//! platform (Windows builds the request in the kernel, but the payload and
//! parsing rules are shared).

use std::net::Ipv4Addr;

pub const ECHO_REPLY: u8 = 0;
pub const ECHO_REQUEST: u8 = 8;

/// Marker at the start of every payload ECU sends, so stray replies to other
/// programs' pings are never mistaken for ours.
pub const MAGIC: &[u8; 8] = b"ECU-SEC\0";

/// Payload: magic followed by the target address, so a reply can be tied to
/// the host it answers for.
pub fn payload(target: Ipv4Addr) -> Vec<u8> {
    let mut p = MAGIC.to_vec();
    p.extend_from_slice(&target.octets());
    p
}

/// RFC 1071 Internet checksum.
pub fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = data
        .chunks(2)
        .map(|c| u32::from(u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])))
        .sum();
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Build an echo request: type 8, code 0, checksum, identifier, sequence, payload.
pub fn echo_request(id: u16, seq: u16, payload: &[u8]) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(8 + payload.len());
    pkt.extend_from_slice(&[ECHO_REQUEST, 0, 0, 0]);
    pkt.extend_from_slice(&id.to_be_bytes());
    pkt.extend_from_slice(&seq.to_be_bytes());
    pkt.extend_from_slice(payload);
    let sum = checksum(&pkt);
    pkt[2..4].copy_from_slice(&sum.to_be_bytes());
    pkt
}

/// A parsed echo reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoReply<'a> {
    pub id: u16,
    pub seq: u16,
    pub payload: &'a [u8],
}

impl EchoReply<'_> {
    /// `true` if this reply answers ECU's request for `target`.
    pub fn answers(&self, target: Ipv4Addr, seq: u16) -> bool {
        self.seq == seq && self.payload.starts_with(&payload(target))
    }
}

/// Parse an echo reply. Accepts a bare ICMP message (Linux datagram sockets)
/// or one preceded by an IPv4 header (macOS datagram sockets). Returns `None`
/// for anything that is not an echo reply.
pub fn parse_echo_reply(buf: &[u8]) -> Option<EchoReply<'_>> {
    let icmp = match buf.first() {
        // An IPv4 header starts with version 4; no ICMP type has 0x4_ there.
        Some(b) if b >> 4 == 4 => {
            let ihl = usize::from(b & 0x0F) * 4;
            if ihl < 20 {
                return None;
            }
            buf.get(ihl..)?
        }
        _ => buf,
    };
    if icmp.len() < 8 || icmp[0] != ECHO_REPLY || icmp[1] != 0 {
        return None;
    }
    Some(EchoReply {
        id: u16::from_be_bytes([icmp[4], icmp[5]]),
        seq: u16::from_be_bytes([icmp[6], icmp[7]]),
        payload: &icmp[8..],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 10);

    #[test]
    fn checksum_known_vector() {
        // RFC 1071 example words 0001 f203 f4f5 f6f7 sum to ddf2, checksum 220d.
        assert_eq!(
            checksum(&[0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7]),
            0x220d
        );
        // Odd length is zero-padded.
        assert_eq!(checksum(&[0xff]), !0xff00);
    }

    #[test]
    fn request_layout_and_valid_checksum() {
        let p = echo_request(0x1234, 7, &payload(T));
        assert_eq!(&p[..2], &[ECHO_REQUEST, 0]);
        assert_eq!(&p[4..8], &[0x12, 0x34, 0x00, 0x07]);
        assert_eq!(&p[8..16], MAGIC);
        assert_eq!(
            checksum(&p),
            0,
            "a packet with a correct checksum sums to zero"
        );
    }

    fn reply_for(req: &[u8]) -> Vec<u8> {
        let mut r = req.to_vec();
        r[0] = ECHO_REPLY;
        r[2..4].copy_from_slice(&[0, 0]);
        let s = checksum(&r);
        r[2..4].copy_from_slice(&s.to_be_bytes());
        r
    }

    #[test]
    fn parses_bare_reply_and_matches_target() {
        let r = reply_for(&echo_request(1, 42, &payload(T)));
        let parsed = parse_echo_reply(&r).unwrap();
        assert_eq!((parsed.id, parsed.seq), (1, 42));
        assert!(parsed.answers(T, 42));
        assert!(!parsed.answers(T, 43), "wrong sequence");
        assert!(
            !parsed.answers(Ipv4Addr::new(192, 168, 1, 11), 42),
            "reply for another host"
        );
    }

    #[test]
    fn strips_ipv4_header_like_macos() {
        let icmp = reply_for(&echo_request(1, 9, &payload(T)));
        let mut with_ip = vec![
            0x45, 0, 0, 0, 0, 0, 0, 0, 64, 1, 0, 0, 192, 168, 1, 10, 192, 168, 1, 2,
        ];
        with_ip.extend_from_slice(&icmp);
        assert!(parse_echo_reply(&with_ip).unwrap().answers(T, 9));
    }

    #[test]
    fn rejects_non_replies() {
        assert!(
            parse_echo_reply(&echo_request(1, 1, b"x")).is_none(),
            "a request is not a reply"
        );
        assert!(parse_echo_reply(&[0, 0, 0]).is_none(), "too short");
        assert!(
            parse_echo_reply(&[3, 1, 0, 0, 0, 0, 0, 0]).is_none(),
            "destination unreachable"
        );
        assert!(
            parse_echo_reply(&[0x41, 0, 0]).is_none(),
            "IPv4 header too short"
        );
    }
}
