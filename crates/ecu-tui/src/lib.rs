//! ecu-tui (stub — replaced in milestone 5)
use ecu_core::config::LoadedConfig;
use ecu_hardware::HardwareSource;
use ecu_platform::{Home, PlatformInfo, TermCaps};

pub struct Options {
    pub platform: PlatformInfo,
    pub home: Home,
    pub config: LoadedConfig,
    pub caps: TermCaps,
    pub skip_intro: bool,
}

pub fn run(_options: Options, _source: Box<dyn HardwareSource + Send>) -> std::io::Result<()> {
    Ok(())
}

pub fn terminal_size() -> Option<(u16, u16)> {
    ratatui::crossterm::terminal::size().ok()
}
