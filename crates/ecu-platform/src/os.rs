//! Operating system and CPU architecture detection.
//!
//! Detection is compile-time (`std::env::consts`): a binary built for
//! `aarch64-pc-windows-msvc` reports `windows` / `aarch64` even when it runs
//! under emulation. Runtime OS version details live in `ecu-hardware`.

use std::fmt;

/// Operating system family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsFamily {
    Windows,
    Linux,
    MacOs,
    Android,
    Ios,
    FreeBsd,
    Other(String),
}

impl OsFamily {
    /// Map a `std::env::consts::OS` value.
    pub fn from_consts(os: &str) -> Self {
        match os {
            "windows" => Self::Windows,
            "linux" => Self::Linux,
            "macos" => Self::MacOs,
            "android" => Self::Android,
            "ios" => Self::Ios,
            "freebsd" => Self::FreeBsd,
            other => Self::Other(other.to_owned()),
        }
    }

    /// Short lowercase slug used in folder names (`bin/<slug>-<arch>`).
    pub fn slug(&self) -> &str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::MacOs => "macos",
            Self::Android => "android",
            Self::Ios => "ios",
            Self::FreeBsd => "freebsd",
            Self::Other(s) => s,
        }
    }

    /// Human-readable name.
    pub fn display_name(&self) -> &str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux",
            Self::MacOs => "macOS",
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::FreeBsd => "FreeBSD",
            Self::Other(s) => s,
        }
    }

    /// Executable file suffix on this OS.
    pub fn exe_suffix(&self) -> &'static str {
        if *self == Self::Windows { ".exe" } else { "" }
    }
}

impl fmt::Display for OsFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// CPU architecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
    Arm,
    X86,
    Riscv64,
    Other(String),
}

impl Arch {
    /// Map a `std::env::consts::ARCH` value.
    pub fn from_consts(arch: &str) -> Self {
        match arch {
            "x86_64" => Self::X86_64,
            "aarch64" => Self::Aarch64,
            "arm" => Self::Arm,
            "x86" => Self::X86,
            "riscv64" => Self::Riscv64,
            other => Self::Other(other.to_owned()),
        }
    }

    pub fn slug(&self) -> &str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::Arm => "arm",
            Self::X86 => "x86",
            Self::Riscv64 => "riscv64",
            Self::Other(s) => s,
        }
    }

    /// Pointer width in bits, when known.
    pub fn bits(&self) -> Option<u8> {
        match self {
            Self::X86_64 | Self::Aarch64 | Self::Riscv64 => Some(64),
            Self::Arm | Self::X86 => Some(32),
            Self::Other(_) => None,
        }
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

/// Compile-time platform facts for the running binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformInfo {
    pub os: OsFamily,
    pub arch: Arch,
    /// `unix` or `windows` (from `std::env::consts::FAMILY`).
    pub family: String,
}

impl PlatformInfo {
    /// Facts for the binary that is currently running.
    pub fn current() -> Self {
        Self::from_parts(
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::consts::FAMILY,
        )
    }

    /// Build from raw `consts` strings (used by tests and fixtures).
    pub fn from_parts(os: &str, arch: &str, family: &str) -> Self {
        Self {
            os: OsFamily::from_consts(os),
            arch: Arch::from_consts(arch),
            family: family.to_owned(),
        }
    }

    /// Release folder slug, e.g. `windows-x86_64`, matching `bin/<slug>/`.
    pub fn target_slug(&self) -> String {
        format!("{}-{}", self.os.slug(), self.arch.slug())
    }
}

impl fmt::Display for PlatformInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} · {}", self.os, self.arch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_values() {
        let p = PlatformInfo::from_parts("windows", "x86_64", "windows");
        assert_eq!(p.os, OsFamily::Windows);
        assert_eq!(p.arch, Arch::X86_64);
        assert_eq!(p.target_slug(), "windows-x86_64");
        assert_eq!(p.os.exe_suffix(), ".exe");
        assert_eq!(p.arch.bits(), Some(64));

        let p = PlatformInfo::from_parts("macos", "aarch64", "unix");
        assert_eq!(p.target_slug(), "macos-aarch64");
        assert_eq!(p.to_string(), "macOS · aarch64");
        assert_eq!(p.os.exe_suffix(), "");
    }

    #[test]
    fn unknown_values_are_preserved_not_guessed() {
        let p = PlatformInfo::from_parts("haiku", "loongarch64", "unix");
        assert_eq!(p.os, OsFamily::Other("haiku".into()));
        assert_eq!(p.arch, Arch::Other("loongarch64".into()));
        assert_eq!(p.arch.bits(), None);
        assert_eq!(p.target_slug(), "haiku-loongarch64");
    }

    #[test]
    fn current_matches_consts() {
        let p = PlatformInfo::current();
        assert_eq!(p.os.slug(), std::env::consts::OS);
        assert_eq!(p.arch.slug(), std::env::consts::ARCH);
    }
}
