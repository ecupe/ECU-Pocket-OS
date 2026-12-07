//! Home lab profiles: your servers (Proxmox, Ubuntu, Minecraft, …) saved in
//! `<home>/data/homelab.toml` on the drive.
//!
//! * **No secrets.** Passwords, tokens and key contents are refused; only the
//!   *path* of an SSH key may be stored. Authentication is left to `ssh`
//!   itself (keys, agent).
//! * **Injection-proof.** Every field is validated so it cannot be read as an
//!   option by `ssh` (no leading `-`, no spaces or shell characters), and the
//!   destination is always passed after `--`.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::str::FromStr;

use ecu_platform::Home;
use ecu_platform::home::refuse_link;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// What kind of server a profile is (decides default service ports).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HostKind {
    Proxmox,
    Ubuntu,
    Minecraft,
    #[default]
    Other,
}

impl HostKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proxmox => "proxmox",
            Self::Ubuntu => "ubuntu",
            Self::Minecraft => "minecraft",
            Self::Other => "other",
        }
    }

    /// Default web dashboard port, if the kind has one.
    pub fn default_web_port(self) -> Option<u16> {
        match self {
            Self::Proxmox => Some(8006),
            _ => None,
        }
    }

    /// Extra service port worth checking (e.g. Minecraft's game port).
    pub fn service_port(self) -> Option<(&'static str, u16)> {
        match self {
            Self::Minecraft => Some(("minecraft", 25565)),
            _ => None,
        }
    }
}

impl fmt::Display for HostKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for HostKind {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "proxmox" | "pve" => Ok(Self::Proxmox),
            "ubuntu" | "linux" | "debian" => Ok(Self::Ubuntu),
            "minecraft" | "mc" => Ok(Self::Minecraft),
            "other" => Ok(Self::Other),
            _ => Err(format!(
                "unknown kind `{s}` (proxmox, ubuntu, minecraft or other)"
            )),
        }
    }
}

fn default_port() -> u16 {
    22
}

/// One saved server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostProfile {
    pub name: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default)]
    pub kind: HostKind,
    /// Web dashboard URL (e.g. `https://192.168.1.10:8006`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<String>,
    /// Path to an SSH private key file. Never the key itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

fn bad(field: &str, value: &str, expected: &str) -> CoreError {
    CoreError::InvalidValue {
        key: field.into(),
        value: value.into(),
        expected: expected.into(),
    }
}

impl HostProfile {
    /// Parse `[user@]host[:port]` (IPv6 hosts in brackets: `[fd00::1]:22`).
    pub fn parse_target(target: &str) -> Result<(Option<String>, String, Option<u16>)> {
        let (user, rest) = match target.rsplit_once('@') {
            Some((u, r)) => (Some(u.to_owned()), r),
            None => (None, target),
        };
        let (host, port) = if let Some(inner) = rest.strip_prefix('[') {
            let (h, after) = inner
                .split_once(']')
                .ok_or_else(|| bad("host", target, "[ipv6]:port"))?;
            let port = after
                .strip_prefix(':')
                .map(|p| p.parse::<u16>())
                .transpose()
                .map_err(|_| bad("port", after, "1–65535"))?;
            (h.to_owned(), port)
        } else if rest.matches(':').count() == 1 {
            let (h, p) = rest.split_once(':').expect("one colon");
            (
                h.to_owned(),
                Some(p.parse::<u16>().map_err(|_| bad("port", p, "1–65535"))?),
            )
        } else {
            (rest.to_owned(), None)
        };
        Ok((user, host, port))
    }

    /// Check every field. Called before saving and before any use.
    pub fn validate(&self) -> Result<()> {
        let name_ok = !self.name.is_empty()
            && self.name.len() <= 32
            && self
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !self.name.starts_with('-');
        if !name_ok {
            return Err(bad(
                "name",
                &self.name,
                "1–32 of a-z, 0-9 and -, not starting with -",
            ));
        }
        let host_ok = !self.host.is_empty()
            && self.host.len() <= 253
            && !self.host.starts_with('-')
            && self
                .host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'));
        if !host_ok {
            return Err(bad("host", &self.host, "a hostname or IP address"));
        }
        if self.port == 0 {
            return Err(bad("port", "0", "1–65535"));
        }
        if let Some(u) = &self.user {
            let ok = !u.is_empty()
                && u.len() <= 64
                && !u.starts_with('-')
                && u.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
            if !ok {
                return Err(bad("user", u, "a user name (letters, digits, . _ -)"));
            }
        }
        if let Some(w) = &self.web {
            check_web_url(w)?;
        }
        if let Some(id) = &self.identity {
            if id.contains("-----BEGIN") || id.contains('\n') {
                return Err(bad(
                    "identity",
                    "(key contents)",
                    "the PATH of a key file — ECU never stores keys",
                ));
            }
            if id.starts_with('-') {
                return Err(bad("identity", id, "a file path"));
            }
        }
        if let Some(n) = &self.note
            && n.len() > 500
        {
            return Err(bad("note", "(too long)", "at most 500 characters"));
        }
        Ok(())
    }

    /// `user@host` or `host`.
    pub fn destination(&self) -> String {
        match &self.user {
            Some(u) => format!("{u}@{}", self.host),
            None => self.host.clone(),
        }
    }

    /// Arguments for `ssh`: options, then `--`, then the destination, then an
    /// optional remote command. Never passed through a shell.
    pub fn ssh_args(&self, remote_command: &[String]) -> Vec<String> {
        let mut args = vec![];
        if self.port != 22 {
            args.push("-p".into());
            args.push(self.port.to_string());
        }
        if let Some(id) = &self.identity {
            args.push("-i".into());
            args.push(id.clone());
        }
        args.push("--".into());
        args.push(self.destination());
        args.extend(remote_command.iter().cloned());
        args
    }

    /// Web URL: explicit, or the kind's default (Proxmox → https://host:8006).
    pub fn web_url(&self) -> Option<String> {
        self.web.clone().or_else(|| {
            self.kind
                .default_web_port()
                .map(|p| format!("https://{}:{p}", host_for_url(&self.host)))
        })
    }

    /// TCP ports worth checking: (label, port).
    pub fn check_ports(&self) -> Vec<(String, u16)> {
        let mut ports = vec![("ssh".to_owned(), self.port)];
        if let Some(url) = self.web_url()
            && let Some(port) = url_port(&url)
        {
            ports.push(("web".into(), port));
        }
        if let Some((label, port)) = self.kind.service_port() {
            ports.push((label.into(), port));
        }
        ports.dedup_by_key(|p| p.1);
        ports
    }
}

/// Query parameter names that carry credentials.
const SECRET_PARAMS: &[&str] = &[
    "password",
    "passwd",
    "pass",
    "pwd",
    "token",
    "access_token",
    "api_key",
    "apikey",
    "key",
    "secret",
    "auth",
    "authorization",
    "session",
    "sid",
    "ticket",
    "csrf",
    "csrfpreventiontoken",
];

/// A dashboard URL: http(s), a strict character set, and no credentials —
/// neither `user:password@` nor secret-looking query parameters.
fn check_web_url(w: &str) -> Result<()> {
    let refuse = |why: &str| -> Result<()> { Err(bad("web", "(not shown)", why)) };
    let rest = match w
        .strip_prefix("https://")
        .or_else(|| w.strip_prefix("http://"))
    {
        Some(r) => r,
        None => return refuse("an http:// or https:// URL"),
    };
    if w.len() > 300
        || !w
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~:/?#[]=&%".contains(c))
    {
        return refuse("a plain URL (letters, digits and - . _ ~ : / ? # [ ] = & %)");
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return refuse("a URL with a host");
    }
    if authority.contains('@') {
        return refuse("a URL without user:password@ — ECU never stores credentials");
    }
    if let Some(query) = rest
        .split_once('?')
        .map(|(_, q)| q.split('#').next().unwrap_or(""))
    {
        for pair in query.split('&') {
            let name = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            if SECRET_PARAMS.contains(&name.as_str()) {
                return refuse(
                    "a URL without passwords or tokens in it — ECU never stores credentials",
                );
            }
        }
    }
    Ok(())
}

fn host_for_url(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

/// Port of an http(s) URL (explicit, or 443/80).
pub fn url_port(url: &str) -> Option<u16> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let hostport = authority.rsplit('@').next()?;
    let explicit = if let Some(after) = hostport.strip_prefix('[') {
        after.split_once("]:").map(|(_, p)| p)
    } else {
        hostport.rsplit_once(':').map(|(_, p)| p)
    };
    match explicit {
        Some(p) => p.parse().ok(),
        None => match scheme {
            "https" => Some(443),
            "http" => Some(80),
            _ => None,
        },
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct LabFile {
    #[serde(default, rename = "host")]
    hosts: Vec<HostProfile>,
}

/// Keys that must never appear in homelab.toml.
const SECRET_KEYS: &[&str] = &[
    "password",
    "pass",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "private_key",
    "key",
];

/// The profiles file.
pub struct HomeLab {
    path: Option<PathBuf>,
    pub hosts: Vec<HostProfile>,
}

impl HomeLab {
    /// Load `<home>/data/homelab.toml` (empty if missing; empty and
    /// read-only in ephemeral mode).
    pub fn load(home: &Home) -> Result<Self> {
        let Some(path) = home.data_dir().map(|d| d.join("homelab.toml")) else {
            return Ok(Self {
                path: None,
                hosts: vec![],
            });
        };
        if !path.exists() {
            return Ok(Self {
                path: Some(path),
                hosts: vec![],
            });
        }
        refuse_link(&path).map_err(|e| CoreError::io(&path, e))?;
        let text = fs::read_to_string(&path).map_err(|e| CoreError::io(&path, e))?;
        let hosts = Self::parse(&text).map_err(|message| CoreError::ConfigParse {
            path: path.clone(),
            message,
        })?;
        Ok(Self {
            path: Some(path),
            hosts,
        })
    }

    /// Parse the file text, refusing secrets and invalid profiles.
    pub fn parse(text: &str) -> std::result::Result<Vec<HostProfile>, String> {
        let raw: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(toml::Value::Array(hosts)) = raw.get("host") {
            for h in hosts {
                if let Some(t) = h.as_table()
                    && let Some(k) = t
                        .keys()
                        .find(|k| SECRET_KEYS.contains(&k.to_ascii_lowercase().as_str()))
                {
                    return Err(format!(
                        "`{k}` is not allowed: ECU never stores passwords or keys. Use SSH keys (set `identity` to the key's path) or an SSH agent"
                    ));
                }
            }
        }
        let file: LabFile = toml::from_str(text).map_err(|e| e.to_string())?;
        for h in &file.hosts {
            h.validate()
                .map_err(|e| format!("host `{}`: {e}", h.name))?;
        }
        let mut names: Vec<&str> = file.hosts.iter().map(|h| h.name.as_str()).collect();
        names.sort_unstable();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err("duplicate host names".into());
        }
        Ok(file.hosts)
    }

    pub fn get(&self, name: &str) -> Option<&HostProfile> {
        self.hosts.iter().find(|h| h.name == name)
    }

    pub fn add(&mut self, profile: HostProfile) -> Result<()> {
        profile.validate()?;
        if self.get(&profile.name).is_some() {
            return Err(bad(
                "name",
                &profile.name,
                "a name not already in use (ecu home rm it first)",
            ));
        }
        self.hosts.push(profile);
        self.hosts.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Result<HostProfile> {
        let i = self
            .hosts
            .iter()
            .position(|h| h.name == name)
            .ok_or_else(|| bad("name", name, "a saved host (see ecu home list)"))?;
        Ok(self.hosts.remove(i))
    }

    /// Save atomically to the drive. Errors in ephemeral mode.
    pub fn save(&self, home: &Home) -> Result<()> {
        let path = self.path.clone().ok_or(CoreError::Ephemeral)?;
        home.ensure_data_dir()
            .map_err(|e| CoreError::io(&path, e))?;
        refuse_link(&path).map_err(|e| CoreError::io(&path, e))?;
        let body = toml::to_string(&LabFile {
            hosts: self.hosts.clone(),
        })
        .expect("profiles serialize");
        let text = format!(
            "# ECU Pocket OS home lab profiles. Edit freely or use `ecu home add`.\n\
             # Never put passwords or keys here: only the PATH of an SSH key (identity).\n\n{body}"
        );
        let tmp = path.with_extension("toml.tmp");
        let _ = fs::remove_file(&tmp);
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| CoreError::io(&tmp, e))?;
        f.write_all(text.as_bytes())
            .map_err(|e| CoreError::io(&tmp, e))?;
        drop(f);
        fs::rename(&tmp, &path).map_err(|e| CoreError::io(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecu_platform::home::ResolveInputs;

    fn profile(name: &str, host: &str) -> HostProfile {
        HostProfile {
            name: name.into(),
            host: host.into(),
            port: 22,
            user: None,
            kind: HostKind::Other,
            web: None,
            identity: None,
            note: None,
        }
    }

    #[test]
    fn targets() {
        assert_eq!(
            HostProfile::parse_target("root@192.168.1.10").unwrap(),
            (Some("root".into()), "192.168.1.10".into(), None)
        );
        assert_eq!(
            HostProfile::parse_target("pve:2222").unwrap(),
            (None, "pve".into(), Some(2222))
        );
        assert_eq!(
            HostProfile::parse_target("me@[fd00::1]:22").unwrap(),
            (Some("me".into()), "fd00::1".into(), Some(22))
        );
        assert_eq!(
            HostProfile::parse_target("fd00::1").unwrap(),
            (None, "fd00::1".into(), None)
        );
        assert!(HostProfile::parse_target("pve:99999").is_err());
    }

    #[test]
    fn option_injection_is_impossible() {
        for (field, mut p) in [
            ("host", profile("x", "-oProxyCommand=calc")),
            ("host", profile("x", "pve;rm -rf")),
            ("name", profile("-x", "pve")),
            ("name", profile("Bad Name", "pve")),
        ] {
            let _ = &mut p;
            assert!(p.validate().is_err(), "{field} accepted: {p:?}");
        }
        let mut p = profile("x", "pve");
        p.user = Some("-oProxyCommand=x".into());
        assert!(p.validate().is_err());
        p.user = Some("root".into());
        p.identity = Some("-F/tmp/evil".into());
        assert!(p.validate().is_err());
    }

    #[test]
    fn ssh_args_put_destination_after_double_dash() {
        let mut p = profile("pve", "192.168.1.10");
        p.user = Some("root".into());
        assert_eq!(p.ssh_args(&[]), vec!["--", "root@192.168.1.10"]);
        p.port = 2222;
        p.identity = Some("C:\\Users\\me\\.ssh\\id_ed25519".into());
        assert_eq!(
            p.ssh_args(&["uptime".into()]),
            vec![
                "-p",
                "2222",
                "-i",
                "C:\\Users\\me\\.ssh\\id_ed25519",
                "--",
                "root@192.168.1.10",
                "uptime"
            ]
        );
    }

    #[test]
    fn secrets_are_refused() {
        let err = HomeLab::parse(
            "[[host]]\nname = \"pve\"\nhost = \"10.0.0.1\"\npassword = \"hunter2\"\n",
        )
        .unwrap_err();
        assert!(err.contains("never stores passwords"), "{err}");
        let mut p = profile("pve", "pve");
        p.identity = Some("-----BEGIN OPENSSH PRIVATE KEY-----\nabc".into());
        assert!(p.validate().is_err());
        assert!(
            HomeLab::parse("[[host]]\nname = \"pve\"\nhost = \"pve\"\nunknown = 1\n").is_err(),
            "unknown keys rejected"
        );
    }

    #[test]
    fn web_and_ports() {
        let mut p = profile("pve", "192.168.1.10");
        p.kind = HostKind::Proxmox;
        assert_eq!(p.web_url().as_deref(), Some("https://192.168.1.10:8006"));
        assert_eq!(
            p.check_ports(),
            vec![("ssh".into(), 22), ("web".into(), 8006)]
        );
        let mut mc = profile("mc", "mc.lan");
        mc.kind = HostKind::Minecraft;
        assert_eq!(
            mc.check_ports(),
            vec![("ssh".into(), 22), ("minecraft".into(), 25565)]
        );
        assert_eq!(url_port("https://nas.local/ui"), Some(443));
        assert_eq!(url_port("http://[fd00::1]:8080/"), Some(8080));
        let mut bad_web = profile("x", "h");
        for url in [
            "javascript:alert(1)",
            "https://root:hunter2@192.168.1.10:8006",
            "https://pve:8006/?token=abc",
            "https://pve:8006/#/?ticket=PVE:root",
            "https://pve:8006/a,b",
            "https://pve:8006/a^b",
            "https://",
        ] {
            bad_web.web = Some(url.into());
            assert!(bad_web.validate().is_err(), "{url} accepted");
        }
        for url in [
            "https://192.168.1.10:8006",
            "http://[fd00::1]:8080/ui?view=nodes#top",
            "https://nas.local/",
        ] {
            bad_web.web = Some(url.into());
            assert!(bad_web.validate().is_ok(), "{url} refused");
        }
        // The refusal message never echoes the URL (it may contain a password).
        bad_web.web = Some("https://root:hunter2@pve".into());
        assert!(
            !bad_web
                .validate()
                .unwrap_err()
                .to_string()
                .contains("hunter2")
        );
    }

    #[test]
    fn add_save_load_remove_on_the_drive() {
        let d = tempfile::tempdir().unwrap();
        let home = Home::resolve(&ResolveInputs {
            flag: Some(d.path().to_path_buf()),
            ..Default::default()
        });
        let mut lab = HomeLab::load(&home).unwrap();
        assert!(lab.hosts.is_empty());
        let mut pve = profile("pve", "192.168.1.10");
        pve.user = Some("root".into());
        pve.kind = HostKind::Proxmox;
        lab.add(pve.clone()).unwrap();
        lab.add(profile("mc", "192.168.1.11")).unwrap();
        assert!(
            lab.add(profile("pve", "x")).is_err(),
            "duplicate names refused"
        );
        lab.save(&home).unwrap();
        let text = fs::read_to_string(d.path().join("data/homelab.toml")).unwrap();
        assert!(text.contains("Never put passwords"));
        let again = HomeLab::load(&home).unwrap();
        assert_eq!(again.get("pve"), Some(&pve));
        let mut again = again;
        again.remove("mc").unwrap();
        again.save(&home).unwrap();
        assert_eq!(HomeLab::load(&home).unwrap().hosts.len(), 1);
        assert!(
            HomeLab::load(&Home::ephemeral())
                .unwrap()
                .save(&Home::ephemeral())
                .is_err()
        );
    }
}
