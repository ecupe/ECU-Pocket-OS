//! Streaming file checksums.
//!
//! Files are read in 64 KiB chunks, so memory use is constant regardless of
//! file size. Hashing is read-only.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::Digest;

const CHUNK: usize = 64 * 1024;

/// Supported checksum algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    #[default]
    Sha256,
    Sha512,
    Blake3,
}

impl Algorithm {
    pub const ALL: [Algorithm; 3] = [Self::Sha256, Self::Sha512, Self::Blake3];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
            Self::Blake3 => "blake3",
        }
    }

    /// Display label, e.g. `SHA-256`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Sha512 => "SHA-512",
            Self::Blake3 => "BLAKE3",
        }
    }

    /// Hex digest length.
    pub fn hex_len(self) -> usize {
        match self {
            Self::Sha256 | Self::Blake3 => 64,
            Self::Sha512 => 128,
        }
    }

    /// Next algorithm in [`Algorithm::ALL`] (wraps around).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

impl fmt::Display for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Algorithm {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().replace('-', "").as_str() {
            "sha256" => Ok(Self::Sha256),
            "sha512" => Ok(Self::Sha512),
            "blake3" | "b3" => Ok(Self::Blake3),
            _ => Err(format!(
                "unknown algorithm `{s}` (expected sha256, sha512 or blake3)"
            )),
        }
    }
}

/// Incremental hasher over any [`Algorithm`].
pub enum StreamHasher {
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
    Blake3(Box<blake3::Hasher>),
}

impl StreamHasher {
    pub fn new(algo: Algorithm) -> Self {
        match algo {
            Algorithm::Sha256 => Self::Sha256(sha2::Sha256::new()),
            Algorithm::Sha512 => Self::Sha512(sha2::Sha512::new()),
            Algorithm::Blake3 => Self::Blake3(Box::new(blake3::Hasher::new())),
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        match self {
            Self::Sha256(h) => h.update(data),
            Self::Sha512(h) => h.update(data),
            Self::Blake3(h) => {
                h.update(data);
            }
        }
    }

    /// Finish and return the lowercase hex digest.
    pub fn finalize_hex(self) -> String {
        match self {
            Self::Sha256(h) => hex::encode(h.finalize()),
            Self::Sha512(h) => hex::encode(h.finalize()),
            Self::Blake3(h) => h.finalize().to_hex().to_string(),
        }
    }
}

/// Hash bytes already in memory.
pub fn hash_bytes(algo: Algorithm, data: &[u8]) -> String {
    let mut h = StreamHasher::new(algo);
    h.update(data);
    h.finalize_hex()
}

/// Hash a reader in chunks. `progress` receives the running byte count after
/// each chunk and returns `false` to cancel (yielding `ErrorKind::Interrupted`).
pub fn hash_reader<R: Read>(
    mut reader: R,
    algo: Algorithm,
    mut progress: impl FnMut(u64) -> bool,
) -> io::Result<(String, u64)> {
    let mut hasher = StreamHasher::new(algo);
    let mut buf = vec![0u8; CHUNK];
    let mut total = 0u64;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buf[..n]);
        total += n as u64;
        if !progress(total) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "hashing cancelled",
            ));
        }
    }
    Ok((hasher.finalize_hex(), total))
}

/// Result of hashing a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileDigest {
    pub algorithm: Algorithm,
    pub digest: String,
    pub bytes: u64,
}

/// Hash a file on disk (read-only).
pub fn hash_file(
    path: &Path,
    algo: Algorithm,
    progress: impl FnMut(u64) -> bool,
) -> io::Result<FileDigest> {
    let meta = std::fs::metadata(path)?;
    if meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path is a directory, not a file",
        ));
    }
    let file = File::open(path)?;
    let (digest, bytes) = hash_reader(file, algo, progress)?;
    Ok(FileDigest {
        algorithm: algo,
        digest,
        bytes,
    })
}

/// Normalise a user-supplied digest: trims whitespace, lowercases, accepts an
/// optional `algo:` prefix and the `<digest>  <filename>` form used by
/// `SHA256SUMS` files. Returns `None` if the result is not hex.
pub fn normalize_hex(input: &str) -> Option<String> {
    let s = input.trim();
    let s = s.split_whitespace().next().unwrap_or("");
    let s = s.rsplit(':').next().unwrap_or(s);
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

/// Compare an expected digest (any accepted form) with an actual hex digest.
pub fn verify(expected: &str, actual_hex: &str) -> bool {
    normalize_hex(expected).is_some_and(|e| e == actual_hex.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Known-answer vectors (FIPS 180-4 examples / BLAKE3 reference).
    const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_SHA512: &str = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                              2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
    const EMPTY_BLAKE3: &str = "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262";
    const MILLION_A_SHA256: &str =
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";

    #[test]
    fn known_answers() {
        assert_eq!(hash_bytes(Algorithm::Sha256, b""), EMPTY_SHA256);
        assert_eq!(hash_bytes(Algorithm::Sha256, b"abc"), ABC_SHA256);
        assert_eq!(hash_bytes(Algorithm::Sha512, b"abc"), ABC_SHA512);
        assert_eq!(hash_bytes(Algorithm::Blake3, b""), EMPTY_BLAKE3);
    }

    #[test]
    fn streaming_matches_one_shot_across_chunk_boundaries() {
        let data = vec![b'a'; 1_000_000];
        let (digest, n) = hash_reader(&data[..], Algorithm::Sha256, |_| true).unwrap();
        assert_eq!(n, 1_000_000);
        assert_eq!(digest, MILLION_A_SHA256);
        for algo in Algorithm::ALL {
            let (d, _) = hash_reader(&data[..], algo, |_| true).unwrap();
            assert_eq!(d, hash_bytes(algo, &data), "{algo}");
            assert_eq!(d.len(), algo.hex_len());
        }
    }

    #[test]
    fn progress_reports_and_cancel_works() {
        let data = vec![0u8; CHUNK * 3 + 7];
        let mut seen = vec![];
        hash_reader(&data[..], Algorithm::Blake3, |n| {
            seen.push(n);
            true
        })
        .unwrap();
        assert_eq!(seen.last().copied(), Some(data.len() as u64));
        let err = hash_reader(&data[..], Algorithm::Sha256, |_| false).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn hash_file_reads_and_rejects_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("abc.txt");
        std::fs::write(&p, b"abc").unwrap();
        let d = hash_file(&p, Algorithm::Sha256, |_| true).unwrap();
        assert_eq!((d.digest.as_str(), d.bytes), (ABC_SHA256, 3));
        assert!(hash_file(dir.path(), Algorithm::Sha256, |_| true).is_err());
        assert!(hash_file(&dir.path().join("missing"), Algorithm::Sha256, |_| true).is_err());
    }

    #[test]
    fn verify_accepts_common_forms() {
        assert!(verify(&ABC_SHA256.to_uppercase(), ABC_SHA256));
        assert!(verify(&format!("  sha256:{ABC_SHA256}\n"), ABC_SHA256));
        assert!(verify(&format!("{ABC_SHA256}  abc.txt"), ABC_SHA256));
        assert!(!verify(EMPTY_SHA256, ABC_SHA256));
        assert!(!verify("not-hex", ABC_SHA256));
        assert!(!verify("", ABC_SHA256));
    }

    #[test]
    fn algorithm_parse_and_cycle() {
        assert_eq!("SHA-256".parse::<Algorithm>().unwrap(), Algorithm::Sha256);
        assert_eq!("b3".parse::<Algorithm>().unwrap(), Algorithm::Blake3);
        assert!("md5".parse::<Algorithm>().is_err());
        assert_eq!(Algorithm::Blake3.next(), Algorithm::Sha256);
    }
}
