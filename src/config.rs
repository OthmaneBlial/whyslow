//! `~/.config/whyslow/config.toml`. Every key is optional.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Always use the humorous wording, as if `--roast` was passed.
    pub roast: bool,
    pub ignore: Ignore,
    pub history: History,
    pub thresholds: Thresholds,
    pub ai: Option<Ai>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ignore {
    /// Rule ids that never show up.
    pub rules: Vec<String>,
    /// Apps that are never blamed, by the name whyslow prints.
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct History {
    /// Remember the last run on this computer, for `--compare` and leak detection.
    pub save: bool,
}

impl Default for History {
    fn default() -> Self {
        History { save: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ai {
    /// Any OpenAI-compatible chat completions URL.
    pub url: String,
    pub model: String,
    /// Name of the environment variable that holds the key. The key itself never goes in this file.
    #[serde(default)]
    pub api_key_env: Option<String>,
}

macro_rules! thresholds {
    ($($(#[doc = $doc:literal])+ $name:ident = $default:literal,)+) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Thresholds { $($(#[doc = $doc])+ pub $name: f64,)+ }

        impl Default for Thresholds {
            fn default() -> Self { Thresholds { $($name: $default,)+ } }
        }

        /// Name, default and meaning of every threshold, for the generated config file.
        pub const THRESHOLDS: &[(&str, f64, &str)] = &[$((stringify!($name), $default, concat!($($doc),+)),)+];
    };
}

thresholds! {
    /// RAM in use before memory counts as full
    ram_percent = 90.0,
    /// swap traffic that counts as thrashing, in MB per second
    swap_mb_per_s = 5.0,
    /// share of RAM one app may use before it gets blamed
    app_ram_percent = 35.0,
    /// growth that looks like a memory leak, in MB per minute
    leak_mb_per_min = 120.0,
    /// browser page processes (roughly tabs plus extensions)
    browser_pages = 40.0,
    /// apps that each bring their own copy of Chromium
    electron_apps = 4.0,
    /// share of RAM virtual machines and containers may use
    vm_ram_percent = 25.0,
    /// whole-machine CPU use that counts as maxed out
    cpu_percent = 85.0,
    /// CPU use of a background service, in percent of one core
    background_cpu_percent = 40.0,
    /// how busy the graphics chip may be
    gpu_percent = 85.0,
    /// programs started per second that hint at a script gone wild
    new_processes_per_s = 100.0,
    /// how full the system disk may get, when less than 100 GB is free
    disk_percent = 90.0,
    /// free space that is always too little, in GB
    disk_free_gb = 10.0,
    /// disk traffic that counts as busy, in MB per second
    disk_mb_per_s = 200.0,
    /// temperature that suggests throttling, in degrees Celsius
    temperature_c = 95.0,
    /// programs that start with the computer
    startup_items = 15.0,
    /// dead processes waiting for their parent
    zombies = 20.0,
    /// days since the last restart
    uptime_days = 21.0,
    /// Wi-Fi signal that counts as weak, in dBm
    wifi_dbm = -75.0,
    /// network traffic that can make the internet feel slow, in MB per second
    network_mb_per_s = 5.0,
}

pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    base.or_else(|| crate::collect::home_dir().map(|h| h.join(".config"))).map(|b| b.join("whyslow"))
}

pub fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("config.toml"))
}

pub fn load() -> Result<Config> {
    let Some(path) = path() else { return Ok(Config::default()) };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).with_context(|| format!("could not use {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e).with_context(|| format!("could not read {}", path.display())),
    }
}

pub fn parse(text: &str) -> Result<Config> {
    let config: Config = toml::from_str(text)?;
    if let Some(unknown) = config.ignore.rules.iter().find(|id| crate::rules::find(id).is_none()) {
        anyhow::bail!("ignore.rules has no rule called \"{unknown}\". Run `whyslow --explain list` to see them all.");
    }
    Ok(config)
}

/// A commented config file with every default filled in.
pub fn template() -> String {
    let mut out = String::from(
        "# whyslow settings. Every line is optional; these are the defaults.\n\n\
         # Always use the humorous wording, as if --roast was passed.\n\
         roast = false\n\n\
         [ignore]\n\
         # Rules that never show up. See them all with: whyslow --explain list\n\
         rules = []\n\
         # Apps that are never blamed, by the name whyslow prints.\n\
         apps = []\n\n\
         [history]\n\
         # Remember the last run on this computer, for --compare and leak detection.\n\
         save = true\n\n\
         [thresholds]\n",
    );
    for (name, default, meaning) in THRESHOLDS {
        out += &format!("# {}\n{name} = {default:.1}\n", meaning.trim());
    }
    out += "\n# Only used by --ai, and only after you approve the exact text that is sent.\n\
            # Works with any OpenAI-compatible endpoint, including local ones like Ollama.\n\
            # [ai]\n\
            # url = \"http://localhost:11434/v1/chat/completions\"\n\
            # model = \"llama3.2\"\n\
            # api_key_env = \"MY_API_KEY\"\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_is_valid_and_equals_the_defaults() {
        let parsed = parse(&template()).unwrap();
        assert_eq!(serde_json::to_string(&parsed).unwrap(), serde_json::to_string(&Config::default()).unwrap());
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(parse("[thresholds]\ndisk_procent = 80").is_err());
        let err = parse("[ignore]\nrules = [\"nope\"]").unwrap_err().to_string();
        assert!(err.contains("nope") && err.contains("--explain list"));
        assert_eq!(parse("[thresholds]\ndisk_percent = 80").unwrap().thresholds.disk_percent, 80.0);
    }
}
