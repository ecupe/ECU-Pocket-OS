use std::path::PathBuf;

use anyhow::Result;
use ecu_core::config::LoadedConfig;
use ecu_platform::{Home, PlatformInfo, TermCaps};

use crate::cli::Cli;
use crate::style::Style;

/// Everything a command needs, resolved once at startup.
pub struct Context {
    pub platform: PlatformInfo,
    pub home: Home,
    pub config: LoadedConfig,
    pub caps: TermCaps,
    pub style: Style,
    pub log_path: Option<PathBuf>,
}

impl Context {
    pub fn init(cli: &Cli) -> Result<Self> {
        let platform = PlatformInfo::current();
        let home = Home::resolve_current(cli.home.clone());
        let caps = TermCaps::detect().with_overrides(cli.no_color, cli.ascii);
        let config = LoadedConfig::load(&home)?;
        let style = Style::new(caps, config.config.theme);

        // Logs are written only inside a persistent portable home.
        let log_path = home.logs_dir().and_then(|dir| {
            ecu_core::logging::init(&dir, config.config.log_level)
                .ok()
                .flatten()
        });

        for w in &config.warnings {
            eprintln!("{} {w}", style.warn("warning:"));
        }
        Ok(Self {
            platform,
            home,
            config,
            caps,
            style,
            log_path,
        })
    }
}
