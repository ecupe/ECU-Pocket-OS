//! The ECU command catalogue — single source of truth for CLI help, the TUI
//! Help tab and "planned" messages.

/// One top-level command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandInfo {
    pub name: &'static str,
    pub summary: &'static str,
    /// Roadmap phase that delivers (or delivered) the command.
    pub phase: u8,
    /// `true` when usable in this build.
    pub available: bool,
}

/// All commands, in display order.
pub const COMMANDS: &[CommandInfo] = &[
    CommandInfo {
        name: "help",
        summary: "Show help for ECU or a command",
        phase: 1,
        available: true,
    },
    CommandInfo {
        name: "dashboard",
        summary: "Open the interactive dashboard (default with no command)",
        phase: 2,
        available: true,
    },
    CommandInfo {
        name: "inspect",
        summary: "Platform, portable home and terminal summary",
        phase: 1,
        available: true,
    },
    CommandInfo {
        name: "hardware",
        summary: "Read-only CPU, memory and disk information",
        phase: 3,
        available: true,
    },
    CommandInfo {
        name: "hash",
        summary: "Compute or verify a file checksum",
        phase: 4,
        available: true,
    },
    CommandInfo {
        name: "doctor",
        summary: "Check the environment ECU is running in",
        phase: 1,
        available: true,
    },
    CommandInfo {
        name: "settings",
        summary: "Show or change settings",
        phase: 1,
        available: true,
    },
    CommandInfo {
        name: "web",
        summary: "Locate (or open) the offline browser dashboard",
        phase: 5,
        available: true,
    },
    CommandInfo {
        name: "sec",
        summary: "Opt-in tools for networks you own: ICMP host discovery",
        phase: 7,
        available: true,
    },
    CommandInfo {
        name: "version",
        summary: "Print version information",
        phase: 1,
        available: true,
    },
    CommandInfo {
        name: "network",
        summary: "User-initiated connectivity, DNS and latency checks",
        phase: 7,
        available: false,
    },
    CommandInfo {
        name: "home",
        summary: "Home lab: SSH profiles, web dashboards, port checks",
        phase: 7,
        available: true,
    },
    CommandInfo {
        name: "dev",
        summary: "Developer tools: JSON/XML format, regex, base64/hex/URL",
        phase: 4,
        available: true,
    },
    CommandInfo {
        name: "files",
        summary: "Read-only folder summary: size, largest files, types",
        phase: 4,
        available: true,
    },
    CommandInfo {
        name: "notes",
        summary: "Personal notes on the drive: list, new, search, export",
        phase: 5,
        available: true,
    },
    CommandInfo {
        name: "vault",
        summary: "Encrypted personal storage",
        phase: 8,
        available: false,
    },
    CommandInfo {
        name: "ai",
        summary: "Optional offline AI assistant",
        phase: 9,
        available: false,
    },
];

/// Look up a command by name.
pub fn find(name: &str) -> Option<&'static CommandInfo> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// Message shown when a planned command is invoked.
pub fn planned_message(c: &CommandInfo) -> String {
    format!(
        "`ecu {}` is planned for Phase {} and is not available in v{}.\n{}.",
        c.name,
        c.phase,
        crate::VERSION,
        c.summary
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directive_command_set_is_complete() {
        for name in [
            "help", "inspect", "hardware", "network", "home", "dev", "files", "hash", "vault",
            "ai", "notes", "doctor", "settings", "version",
        ] {
            assert!(find(name).is_some(), "missing command {name}");
        }
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<_> = COMMANDS.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COMMANDS.len());
    }

    #[test]
    fn planned_message_mentions_phase() {
        let m = planned_message(find("vault").unwrap());
        assert!(m.contains("Phase 8"));
    }
}
