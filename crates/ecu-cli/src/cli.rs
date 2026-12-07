use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use ecu_core::hash::Algorithm;

const LONG_ABOUT: &str = "\
ECU Pocket OS — your digital toolkit. Everywhere.
MECU Interactive · offline-first · read-only diagnostics · no admin rights.

Run `ecu` with no command to open the interactive dashboard.";

#[derive(Debug, Parser)]
#[command(
    name = "ecu",
    version,
    about = "ECU Pocket OS · MECU Interactive",
    long_about = LONG_ABOUT,
    disable_help_subcommand = true,
    propagate_version = true
)]
pub struct Cli {
    /// Use this folder as the portable home instead of auto-detecting it.
    #[arg(long, global = true, value_name = "PATH")]
    pub home: Option<PathBuf>,

    /// Disable colours (also honours the NO_COLOR environment variable).
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Draw with plain ASCII only (for basic terminals and fonts).
    #[arg(long, global = true)]
    pub ascii: bool,

    /// Skip the brand intro when opening the dashboard.
    #[arg(long, global = true)]
    pub no_intro: bool,

    #[command(subcommand)]
    pub command: Option<Cmd>,
}

impl Cli {
    pub fn command_name(&self) -> &'static str {
        self.command.as_ref().map_or("dashboard", Cmd::name)
    }
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Show help for ECU or a command.
    Help {
        /// Command to describe.
        command: Option<String>,
    },
    /// Open the interactive dashboard (default with no command).
    Dashboard,
    /// Platform, portable home and terminal summary.
    Inspect(JsonArgs),
    /// Read-only CPU, memory and disk information.
    Hardware(HardwareArgs),
    /// Compute or verify a file checksum (read-only).
    Hash(HashArgs),
    /// Check the environment ECU is running in.
    Doctor(JsonArgs),
    /// Show or change settings stored on the portable drive.
    Settings(SettingsArgs),
    /// Locate (or explicitly open) the offline browser dashboard.
    Web(WebArgs),
    /// Print version information.
    Version(JsonArgs),
    /// Opt-in tools for networks you own (requires `network.enabled = true`).
    Sec(SecArgs),

    /// [planned · Phase 7] Connectivity, DNS and latency checks.
    Network(PlannedArgs),
    /// Home lab: saved SSH profiles, web dashboards and port checks.
    Home(HomeArgs),
    /// Developer utilities: JSON, XML, regex, base64/hex/URL encoding.
    Dev(DevArgs),
    /// Read-only folder summary: total size, largest files, types.
    Files(FilesArgs),
    /// Personal notes stored on the portable drive (Markdown files).
    Notes(NotesArgs),
    /// [planned · Phase 8] Encrypted personal storage.
    Vault(PlannedArgs),
    /// [planned · Phase 9] Optional offline AI assistant.
    Ai(PlannedArgs),
}

impl Cmd {
    pub fn name(&self) -> &'static str {
        match self {
            Cmd::Help { .. } => "help",
            Cmd::Dashboard => "dashboard",
            Cmd::Inspect(_) => "inspect",
            Cmd::Hardware(_) => "hardware",
            Cmd::Hash(_) => "hash",
            Cmd::Doctor(_) => "doctor",
            Cmd::Settings(_) => "settings",
            Cmd::Web(_) => "web",
            Cmd::Version(_) => "version",
            Cmd::Sec(_) => "sec",
            Cmd::Network(_) => "network",
            Cmd::Home(_) => "home",
            Cmd::Dev(_) => "dev",
            Cmd::Files(_) => "files",
            Cmd::Notes(_) => "notes",
            Cmd::Vault(_) => "vault",
            Cmd::Ai(_) => "ai",
        }
    }
}

#[derive(Debug, Args)]
pub struct JsonArgs {
    /// Machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct PlannedArgs {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
    pub rest: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Section {
    Os,
    Cpu,
    Gpu,
    Memory,
    Disks,
    Battery,
    Usb,
    Temps,
}

#[derive(Debug, Args)]
pub struct HardwareArgs {
    /// Show only one section.
    #[arg(value_enum)]
    pub section: Option<Section>,
    /// Machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct HashArgs {
    /// File to hash.
    pub file: PathBuf,
    /// Algorithm: sha256 (default from settings), sha512 or blake3.
    #[arg(long, short, value_parser = parse_algo)]
    pub algo: Option<Algorithm>,
    /// Expected digest; exit code 1 if it does not match.
    #[arg(long, value_name = "DIGEST")]
    pub verify: Option<String>,
    /// Machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
}

fn parse_algo(s: &str) -> Result<Algorithm, String> {
    s.parse()
}

#[derive(Debug, Args)]
pub struct SettingsArgs {
    #[command(subcommand)]
    pub action: Option<SettingsAction>,
}

#[derive(Debug, Subcommand)]
pub enum SettingsAction {
    /// List all settings and their values (default).
    Show,
    /// Print the path of config.toml.
    Path,
    /// Print one setting.
    Get { key: String },
    /// Change one setting and save it to the portable drive.
    Set { key: String, value: String },
}

#[derive(Debug, Args)]
pub struct SecArgs {
    #[command(subcommand)]
    pub command: SecCmd,
}

#[derive(Debug, Subcommand)]
pub enum SecCmd {
    /// Find hosts that answer ICMP echo (ping) in an IPv4 range.
    ///
    /// Opt-in: requires `ecu settings set network.enabled true`. Private,
    /// CGNAT/Tailscale, link-local and loopback ranges are allowed; public
    /// ranges need --allow-public; multicast and reserved space are refused.
    /// At most a /16. No administrator rights are used.
    Hosts(HostsArgs),
}

#[derive(Debug, Args)]
pub struct HostsArgs {
    /// IPv4 range, e.g. 192.168.1.0/24 (a bare address means /32).
    pub cidr: String,
    /// Wait per attempt, in milliseconds (50–10000).
    #[arg(long, default_value_t = 1000, value_name = "MS")]
    pub timeout_ms: u64,
    /// Probes in flight at once (1–256).
    #[arg(long, default_value_t = 64, value_name = "N")]
    pub concurrency: usize,
    /// Extra attempts for hosts that do not answer (0–3).
    #[arg(long, default_value_t = 1, value_name = "N")]
    pub retries: u8,
    /// Allow a public range. Only for networks you own or are authorized to test.
    #[arg(long)]
    pub allow_public: bool,
    /// List hosts that did not reply too.
    #[arg(long)]
    pub all: bool,
    /// Machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct DevArgs {
    #[command(subcommand)]
    pub command: DevCmd,
}

/// Input for the developer tools: TEXT, --file, or piped stdin.
#[derive(Debug, Args)]
pub struct InputArgs {
    /// Text to process (omit to use --file or piped input).
    pub text: Option<String>,
    /// Read the input from a file instead.
    #[arg(long, short, value_name = "PATH", conflicts_with = "text")]
    pub file: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JsonAction {
    Format,
    Minify,
    Validate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum XmlAction {
    Format,
    Validate,
}

#[derive(Debug, Subcommand)]
pub enum DevCmd {
    /// Format, minify or validate JSON (key order is kept).
    Json {
        #[arg(value_enum)]
        action: JsonAction,
        #[command(flatten)]
        input: InputArgs,
        /// Spaces per indent level when formatting.
        #[arg(long, default_value_t = 2)]
        indent: usize,
    },
    /// Format or validate XML (no external entities are ever fetched).
    Xml {
        #[arg(value_enum)]
        action: XmlAction,
        #[command(flatten)]
        input: InputArgs,
        #[arg(long, default_value_t = 2)]
        indent: usize,
    },
    /// Test a regular expression; exit code 1 when nothing matches.
    Regex {
        /// Pattern (Rust regex syntax).
        pattern: String,
        #[command(flatten)]
        input: InputArgs,
        /// Case-insensitive.
        #[arg(short = 'i', long)]
        ignore_case: bool,
        /// ^ and $ match at line breaks.
        #[arg(short = 'm', long)]
        multi_line: bool,
        /// Stop after N matches (0 = all).
        #[arg(long, default_value_t = 10_000)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// Encode as base64, hex or url (percent-encoding).
    Encode {
        #[arg(value_parser = parse_codec)]
        codec: ecu_dev::codec::Codec,
        #[command(flatten)]
        input: InputArgs,
    },
    /// Decode base64, hex or url (percent-encoding).
    Decode {
        #[arg(value_parser = parse_codec)]
        codec: ecu_dev::codec::Codec,
        #[command(flatten)]
        input: InputArgs,
        /// Write the decoded bytes to a new file (needed for binary data).
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
        /// Allow --out to overwrite an existing file.
        #[arg(long)]
        force: bool,
    },
}

fn parse_codec(s: &str) -> Result<ecu_dev::codec::Codec, String> {
    s.parse()
}

#[derive(Debug, Args)]
pub struct FilesArgs {
    /// Folder to summarise (read-only; links are not followed).
    pub path: PathBuf,
    /// How many of the largest files and types to list.
    #[arg(long, default_value_t = 10)]
    pub top: usize,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct NotesArgs {
    #[command(subcommand)]
    pub command: Option<NotesCmd>,
}

#[derive(Debug, Subcommand)]
pub enum NotesCmd {
    /// List notes, most recent first (default).
    List {
        #[arg(long)]
        json: bool,
    },
    /// Create a note (text from --text, piped input, or --edit).
    New {
        title: String,
        /// Note text.
        #[arg(long, short)]
        text: Option<String>,
        /// Open the new note in a text editor.
        #[arg(long)]
        edit: bool,
    },
    /// Print a note.
    Show { id: String },
    /// Open a note in a text editor (Notepad on Windows, $EDITOR elsewhere).
    Edit { id: String },
    /// Add text to the end of a note.
    Append { id: String, text: Option<String> },
    /// Search titles and text (case-insensitive); exit code 1 when nothing matches.
    Search {
        query: String,
        #[arg(long)]
        json: bool,
    },
    /// Move a note to the notes trash (data/notes/.trash).
    Rm { id: String },
    /// Export all notes to a JSON file the browser dashboard can open.
    Export {
        file: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Import notes from an export file (existing notes are kept).
    Import {
        file: PathBuf,
        /// Replace notes that already exist (old text goes to the trash).
        #[arg(long)]
        overwrite: bool,
    },
}

#[derive(Debug, Args)]
pub struct HomeArgs {
    #[command(subcommand)]
    pub command: Option<HomeCmd>,
}

#[derive(Debug, Subcommand)]
pub enum HomeCmd {
    /// List saved hosts (default).
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one profile and the ssh command it uses.
    Show { name: String },
    /// Save a host: ecu home add pve root@192.168.1.10 --kind proxmox
    Add {
        /// Short name (a-z, 0-9, -).
        name: String,
        /// [user@]host[:port]
        target: String,
        /// proxmox, ubuntu, minecraft or other.
        #[arg(long, value_parser = parse_kind)]
        kind: Option<ecu_core::homelab::HostKind>,
        /// Web dashboard URL (Proxmox defaults to https://host:8006).
        #[arg(long)]
        web: Option<String>,
        /// Path to an SSH private key (the path only; ECU never stores keys).
        #[arg(long, value_name = "PATH")]
        identity: Option<PathBuf>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Delete a saved host.
    Rm { name: String },
    /// Connect with the system ssh client (requires network.enabled).
    Ssh {
        name: String,
        /// Remote command, after `--`: ecu home ssh pve -- uptime
        #[arg(last = true)]
        command: Vec<String>,
    },
    /// Open the host's web dashboard in your browser (requires network.enabled).
    Open { name: String },
    /// Check whether ssh, web and service ports answer (requires network.enabled).
    Check {
        /// One host (default: all).
        name: Option<String>,
        #[arg(long, default_value_t = 1500, value_name = "MS")]
        timeout_ms: u64,
    },
}

fn parse_kind(s: &str) -> Result<ecu_core::homelab::HostKind, String> {
    s.parse()
}

#[derive(Debug, Args)]
pub struct WebArgs {
    /// Open the dashboard in the system's default browser.
    #[arg(long)]
    pub open: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_catalogue_command_is_a_subcommand() {
        let cmd = Cli::command();
        for c in ecu_core::commands::COMMANDS {
            assert!(cmd.find_subcommand(c.name).is_some(), "missing {}", c.name);
        }
    }
}
