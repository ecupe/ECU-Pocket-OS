//! `config.toml` — user settings stored in the portable home.
//!
//! * Unknown keys are reported as warnings, never fatal, so newer config files
//!   still load in older builds.
//! * In ephemeral mode the defaults are used and nothing is written.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use ecu_platform::Home;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::hash::Algorithm;

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? } default $def:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { $($variant),+ }

        impl Default for $name {
            fn default() -> Self { $name::$def }
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            pub fn as_str(self) -> &'static str { match self { $($name::$variant => $text),+ } }
            pub fn expected() -> String { [$($text),+].join(" | ") }
            pub fn next(self) -> Self {
                let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
                Self::ALL[(i + 1) % Self::ALL.len()]
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
        }
        impl FromStr for $name {
            type Err = ();
            fn from_str(s: &str) -> std::result::Result<Self, ()> {
                match s.trim().to_ascii_lowercase().as_str() { $($text => Ok($name::$variant),)+ _ => Err(()) }
            }
        }
    };
}

str_enum!(
    /// Colour theme.
    ThemeName { Phosphor => "phosphor", Mono => "mono", Neutral => "neutral" } default Phosphor
);
str_enum!(
    /// Brand intro behaviour.
    IntroMode { Full => "full", Short => "short", Off => "off" } default Full
);
str_enum!(
    /// Dashboard density.
    LayoutMode { Auto => "auto", Compact => "compact", Expanded => "expanded" } default Auto
);
str_enum!(
    /// Log verbosity for the portable log file.
    LogLevel { Off => "off", Error => "error", Warn => "warn", Info => "info", Debug => "debug" } default Info
);

/// `[network]` settings. Network features are opt-in: nothing in ECU sends
/// a packet unless `enabled` is true *and* the user runs a network command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkSettings {
    pub enabled: bool,
}

/// All user settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeName,
    pub intro: IntroMode,
    pub animations: bool,
    pub layout: LayoutMode,
    pub hash_algorithm: Algorithm,
    pub log_level: LogLevel,
    /// Serialized as a `[network]` table, so it must stay the last field.
    pub network: NetworkSettings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeName::Phosphor,
            intro: IntroMode::Full,
            animations: true,
            layout: LayoutMode::Auto,
            hash_algorithm: Algorithm::Sha256,
            log_level: LogLevel::Info,
            network: NetworkSettings::default(),
        }
    }
}

/// Setting keys with their allowed values (for help and validation).
pub fn settings_catalogue() -> Vec<(&'static str, String)> {
    vec![
        ("theme", ThemeName::expected()),
        ("intro", IntroMode::expected()),
        ("animations", "true | false".into()),
        ("layout", LayoutMode::expected()),
        ("hash_algorithm", "sha256 | sha512 | blake3".into()),
        ("log_level", LogLevel::expected()),
        (
            "network.enabled",
            "true | false (opt-in; default false)".into(),
        ),
    ]
}

const HEADER: &str = "\
# ECU Pocket OS settings — edit freely or use `ecu settings set <key> <value>`.
# This file lives on the portable drive; ECU never writes settings to the host.
";

impl Config {
    /// Parse TOML text. Returns the config plus warnings for unknown keys.
    pub fn parse(src: &str, origin: &Path) -> Result<(Self, Vec<String>)> {
        let table: toml::Table = toml::from_str(src).map_err(|e| CoreError::ConfigParse {
            path: origin.to_path_buf(),
            message: e.to_string(),
        })?;
        // Top-level names: `network.enabled` contributes the `network` table.
        let known: Vec<&str> = settings_catalogue()
            .iter()
            .map(|(k, _)| k.split('.').next().unwrap_or(k))
            .collect();
        let warnings = table
            .keys()
            .filter(|k| !known.contains(&k.as_str()))
            .map(|k| format!("unknown setting `{k}` ignored"))
            .collect();
        let cfg: Config = toml::from_str(src).map_err(|e| CoreError::ConfigParse {
            path: origin.to_path_buf(),
            message: e.to_string(),
        })?;
        Ok((cfg, warnings))
    }

    /// Serialize with a comment header.
    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).expect("config serializes");
        format!("{HEADER}\n{body}")
    }

    /// Current value of a key as text.
    pub fn get(&self, key: &str) -> Result<String> {
        Ok(match key {
            "theme" => self.theme.to_string(),
            "intro" => self.intro.to_string(),
            "animations" => self.animations.to_string(),
            "layout" => self.layout.to_string(),
            "hash_algorithm" => self.hash_algorithm.to_string(),
            "log_level" => self.log_level.to_string(),
            "network.enabled" => self.network.enabled.to_string(),
            other => return Err(CoreError::UnknownSetting(other.into())),
        })
    }

    /// Set a key from text, validating the value.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let bad = |expected: String| CoreError::InvalidValue {
            key: key.into(),
            value: value.into(),
            expected,
        };
        match key {
            "theme" => self.theme = value.parse().map_err(|_| bad(ThemeName::expected()))?,
            "intro" => self.intro = value.parse().map_err(|_| bad(IntroMode::expected()))?,
            "layout" => self.layout = value.parse().map_err(|_| bad(LayoutMode::expected()))?,
            "log_level" => self.log_level = value.parse().map_err(|_| bad(LogLevel::expected()))?,
            "hash_algorithm" => {
                self.hash_algorithm = value
                    .parse()
                    .map_err(|_| bad("sha256 | sha512 | blake3".into()))?
            }
            "animations" => {
                self.animations = parse_bool(value).ok_or_else(|| bad("true | false".into()))?
            }
            "network.enabled" => {
                self.network.enabled =
                    parse_bool(value).ok_or_else(|| bad("true | false".into()))?
            }
            other => return Err(CoreError::UnknownSetting(other.into())),
        }
        Ok(())
    }

    /// Write atomically (temp file + rename) to `path`.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| CoreError::io(parent, e))?;
        }
        let tmp = path.with_extension("toml.tmp");
        for p in [path, tmp.as_path()] {
            ecu_platform::home::refuse_link(p).map_err(|e| CoreError::io(p, e))?;
        }
        let _ = fs::remove_file(&tmp); // stale temp file from an interrupted save
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| CoreError::io(&tmp, e))?;
        std::io::Write::write_all(&mut f, self.to_toml().as_bytes())
            .map_err(|e| CoreError::io(&tmp, e))?;
        drop(f);
        fs::rename(&tmp, path).map_err(|e| CoreError::io(path, e))?;
        Ok(())
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => Some(true),
        "false" | "off" | "no" | "0" => Some(false),
        _ => None,
    }
}

/// A config together with where it came from.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: Config,
    /// `None` in ephemeral mode.
    pub path: Option<PathBuf>,
    pub warnings: Vec<String>,
    /// `true` if a default file was written on this run.
    pub created: bool,
}

impl LoadedConfig {
    /// Load from the home. In a persistent home, a missing file is created with
    /// defaults (inside `<home>/data` only). In ephemeral mode, defaults.
    pub fn load(home: &Home) -> Result<Self> {
        let Some(path) = home.config_path() else {
            return Ok(Self {
                config: Config::default(),
                path: None,
                warnings: vec![],
                created: false,
            });
        };
        if path.is_file() {
            let src = fs::read_to_string(&path).map_err(|e| CoreError::io(&path, e))?;
            let (config, warnings) = Config::parse(&src, &path)?;
            return Ok(Self {
                config,
                path: Some(path),
                warnings,
                created: false,
            });
        }
        let config = Config::default();
        let created = home.ensure_data_dir().is_ok() && config.save_to(&path).is_ok();
        let warnings = if created {
            vec![]
        } else {
            vec![format!(
                "could not create {} — using defaults (drive read-only?)",
                path.display()
            )]
        };
        Ok(Self {
            config,
            path: Some(path),
            warnings,
            created,
        })
    }

    /// Persist the current config. Errors in ephemeral mode.
    pub fn save(&self) -> Result<()> {
        let path = self.path.as_ref().ok_or(CoreError::Ephemeral)?;
        self.config.save_to(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecu_platform::home::ResolveInputs;

    fn home_in(dir: &Path) -> Home {
        Home::resolve(&ResolveInputs {
            flag: Some(dir.to_path_buf()),
            ..Default::default()
        })
    }

    #[test]
    fn defaults_round_trip() {
        let cfg = Config::default();
        let (back, warnings) = Config::parse(&cfg.to_toml(), Path::new("x")).unwrap();
        assert_eq!(back, cfg);
        assert!(warnings.is_empty());
    }

    #[test]
    fn partial_file_fills_defaults_and_warns_on_unknown() {
        let (cfg, warnings) =
            Config::parse("theme = \"mono\"\nfuture_key = 1\n", Path::new("x")).unwrap();
        assert_eq!(cfg.theme, ThemeName::Mono);
        assert_eq!(cfg.intro, IntroMode::Full);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("future_key"));
    }

    #[test]
    fn invalid_values_are_errors() {
        assert!(Config::parse("theme = \"rainbow\"", Path::new("x")).is_err());
        assert!(Config::parse("this is not toml", Path::new("x")).is_err());
    }

    #[test]
    fn set_and_get_validate() {
        let mut c = Config::default();
        c.set("theme", "Neutral").unwrap();
        c.set("animations", "off").unwrap();
        c.set("hash_algorithm", "blake3").unwrap();
        assert_eq!(c.get("theme").unwrap(), "neutral");
        assert_eq!(c.get("animations").unwrap(), "false");
        assert_eq!(c.get("hash_algorithm").unwrap(), "blake3");
        assert!(matches!(
            c.set("theme", "pink"),
            Err(CoreError::InvalidValue { .. })
        ));
        assert!(matches!(
            c.set("nope", "1"),
            Err(CoreError::UnknownSetting(_))
        ));
        assert!(matches!(c.get("nope"), Err(CoreError::UnknownSetting(_))));
    }

    #[test]
    fn ephemeral_loads_defaults_and_cannot_save() {
        let l = LoadedConfig::load(&Home::ephemeral()).unwrap();
        assert_eq!(l.config, Config::default());
        assert!(l.path.is_none());
        assert!(matches!(l.save(), Err(CoreError::Ephemeral)));
    }

    #[test]
    fn persistent_home_creates_then_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let home = home_in(dir.path());
        let mut l = LoadedConfig::load(&home).unwrap();
        assert!(l.created);
        let path = dir.path().join("data/config.toml");
        assert!(path.is_file());
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("# ECU Pocket OS")
        );

        l.config.set("intro", "short").unwrap();
        l.save().unwrap();
        let again = LoadedConfig::load(&home).unwrap();
        assert!(!again.created);
        assert_eq!(again.config.intro, IntroMode::Short);
        // no stray temp files
        let names: Vec<_> = fs::read_dir(dir.path().join("data"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec!["config.toml"]);
    }

    #[test]
    fn network_is_opt_in_and_round_trips() {
        let c = Config::default();
        assert!(!c.network.enabled, "network features are off by default");
        let text = c.to_toml();
        assert!(text.contains("[network]"), "{text}");
        assert!(text.contains("enabled = false"));

        let mut c = c;
        c.set("network.enabled", "on").unwrap();
        assert_eq!(c.get("network.enabled").unwrap(), "true");
        let (back, warnings) = Config::parse(&c.to_toml(), Path::new("x")).unwrap();
        assert!(back.network.enabled);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(matches!(
            c.set("network.enabled", "maybe"),
            Err(CoreError::InvalidValue { .. })
        ));
    }

    #[test]
    fn unknown_network_keys_are_errors_not_silently_enabled() {
        // A typo such as `enable = true` must not look like it enabled anything.
        assert!(Config::parse("[network]\nenable = true\n", Path::new("x")).is_err());
        let (c, w) = Config::parse("[network]\nenabled = true\n", Path::new("x")).unwrap();
        assert!(c.network.enabled && w.is_empty());
    }

    #[test]
    fn enum_cycle() {
        assert_eq!(ThemeName::Neutral.next(), ThemeName::Phosphor);
        assert_eq!(IntroMode::Full.next(), IntroMode::Short);
    }
}
