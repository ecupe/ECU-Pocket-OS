//! base64, hex and URL (percent) encoding.

use std::fmt;
use std::str::FromStr;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Base64,
    Hex,
    Url,
}

impl Codec {
    pub const ALL: [Codec; 3] = [Codec::Base64, Codec::Hex, Codec::Url];

    pub fn name(self) -> &'static str {
        match self {
            Codec::Base64 => "base64",
            Codec::Hex => "hex",
            Codec::Url => "url",
        }
    }

    pub fn encode(self, data: &[u8]) -> String {
        match self {
            Codec::Base64 => STANDARD.encode(data),
            Codec::Hex => hex::encode(data),
            Codec::Url => url_encode(data),
        }
    }

    pub fn decode(self, text: &str) -> Result<Vec<u8>, String> {
        let t = text.trim();
        match self {
            Codec::Base64 => {
                let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
                // Accept standard and URL-safe alphabets, with or without padding.
                [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD]
                    .iter()
                    .find_map(|e| e.decode(&compact).ok())
                    .ok_or_else(|| "not valid base64".to_owned())
            }
            Codec::Hex => {
                let compact: String = t
                    .trim_start_matches("0x")
                    .chars()
                    .filter(|c| !c.is_whitespace() && *c != ':')
                    .collect();
                hex::decode(compact).map_err(|e| format!("not valid hex: {e}"))
            }
            Codec::Url => url_decode(t),
        }
    }
}

impl fmt::Display for Codec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Codec {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "base64" | "b64" => Ok(Codec::Base64),
            "hex" => Ok(Codec::Hex),
            "url" | "percent" => Ok(Codec::Url),
            _ => Err(format!(
                "unknown encoding `{s}` (expected base64, hex or url)"
            )),
        }
    }
}

/// RFC 3986 percent-encoding: everything except unreserved characters.
pub fn url_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 3);
    for &b in data {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Percent-decoding. `+` is kept literally (it only means space in HTML forms).
pub fn url_decode(text: &str) -> Result<Vec<u8>, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let pair = bytes.get(i + 1..i + 3).ok_or("truncated % escape")?;
            let s = std::str::from_utf8(pair).map_err(|_| "bad % escape")?;
            out.push(u8::from_str_radix(s, 16).map_err(|_| format!("bad % escape `%{s}`"))?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip_and_variants() {
        assert_eq!(
            Codec::Base64.encode(b"ECU Pocket OS"),
            "RUNVIFBvY2tldCBPUw=="
        );
        assert_eq!(
            Codec::Base64.decode("RUNVIFBvY2tldCBPUw==").unwrap(),
            b"ECU Pocket OS"
        );
        assert_eq!(
            Codec::Base64.decode("RUNVIFBvY2tldCBPUw").unwrap(),
            b"ECU Pocket OS",
            "no padding"
        );
        assert_eq!(
            Codec::Base64.decode("_-8").unwrap(),
            vec![0xff, 0xef],
            "URL-safe alphabet"
        );
        assert!(Codec::Base64.decode("not base64!").is_err());
    }

    #[test]
    fn hex_round_trip_and_separators() {
        assert_eq!(Codec::Hex.encode(&[0xde, 0xad, 0xbe, 0xef]), "deadbeef");
        assert_eq!(
            Codec::Hex.decode("0xDE AD:be ef").unwrap(),
            vec![0xde, 0xad, 0xbe, 0xef]
        );
        assert!(Codec::Hex.decode("abc").is_err(), "odd length");
    }

    #[test]
    fn url_encoding_rfc3986() {
        assert_eq!(url_encode("a b&c=ñ/~".as_bytes()), "a%20b%26c%3D%C3%B1%2F~");
        assert_eq!(
            url_decode("a%20b%26c%3D%C3%B1%2F~").unwrap(),
            "a b&c=ñ/~".as_bytes()
        );
        assert_eq!(url_decode("a+b").unwrap(), b"a+b");
        assert!(url_decode("%4").is_err());
        assert!(url_decode("%zz").is_err());
    }

    #[test]
    fn parse_names() {
        assert_eq!("B64".parse::<Codec>().unwrap(), Codec::Base64);
        assert!("rot13".parse::<Codec>().is_err());
    }
}
