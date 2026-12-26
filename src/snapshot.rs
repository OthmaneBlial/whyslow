//! Everything whyslow knows about a machine at one moment.
//!
//! Rules only ever read a `Snapshot`, so any slow computer can be replayed from a JSON file.

use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 1;
pub const KB: u64 = 1024;
pub const MB: u64 = 1024 * KB;
pub const GB: u64 = 1024 * MB;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub schema: u32,
    /// Unix seconds.
    pub taken_at: u64,
    pub os: Os,
    pub os_name: String,
    pub cpu_brand: String,
    pub uptime_s: u64,
    /// How long CPU, disk and network counters were watched.
    pub window_s: f64,
    pub cpu: Cpu,
    /// Percent of time the graphics chip was busy.
    pub gpu: Option<f32>,
    /// Programs started per second, however short they lived.
    pub spawned: Option<f32>,
    pub thermal: Thermal,
    pub memory: Memory,
    pub disks: Vec<Disk>,
    pub power: Power,
    pub network: Network,
    pub startup: Vec<StartupItem>,
    pub container: Option<Container>,
    pub caches: Vec<Cache>,
    pub processes: Vec<Proc>,
    /// Apps whyslow itself runs inside: the shell, the terminal, an SSH server.
    pub host_apps: Vec<String>,
    /// Things this machine would not tell us, in plain English.
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    #[default]
    Linux,
    Macos,
    Windows,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cpu {
    /// Percent busy, one entry per logical core.
    pub cores: Vec<f32>,
    /// Percent busy, whole machine.
    pub total: f32,
    /// 1, 5 and 15 minute load averages (absent on Windows).
    pub load: Option<[f64; 3]>,
    /// Percent of time spent waiting for the disk (Linux).
    pub iowait: Option<f32>,
    /// Pressure stall: percent of time some task waited for a CPU (Linux).
    pub stalled: Option<f32>,
    /// Highest clock the system currently allows, as a percent of the chip's maximum.
    pub clock_cap: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Thermal {
    /// 0 nominal, 1 fair, 2 serious, 3 critical, 4 sleeping.
    pub level: Option<u8>,
    /// Percent of the window spent throttled by heat.
    pub throttled: Option<f32>,
    pub hottest_c: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pressure {
    Normal,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    /// Bytes per second read back from swap.
    pub swap_in: Option<f64>,
    pub swap_out: Option<f64>,
    /// Swap is a compressed corner of RAM and never touches a disk (Linux with zram).
    pub zram: bool,
    /// RAM spent holding compressed pages (macOS).
    pub compressed: Option<u64>,
    pub pressure: Option<Pressure>,
    /// Pressure stall: percent of time some task waited for memory (Linux).
    pub stalled: Option<f32>,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
    pub fn used_pct(&self) -> f32 {
        pct(self.used(), self.total)
    }
    pub fn swap_rate(&self) -> f64 {
        self.swap_in.unwrap_or(0.0) + self.swap_out.unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Disk {
    pub mount: String,
    pub fs: String,
    pub total: u64,
    pub free: u64,
    /// `Some(true)` for a spinning hard drive.
    pub spinning: Option<bool>,
    /// Holds the operating system or the user's home.
    pub system: bool,
    pub read: f64,
    pub write: f64,
    /// Percent of the window with at least one request in flight (Linux).
    pub busy: Option<f32>,
    pub inodes_used: Option<f32>,
    /// A network drive that did not answer for the whole measurement. Nothing else is known about it.
    pub silent: bool,
}

impl Disk {
    /// This full, and without much room left. 90% of a 4 TB drive still leaves plenty.
    pub fn crowded(&self, percent: f64) -> bool {
        self.used_pct() as f64 >= percent && self.free < 100_000_000_000
    }
    pub fn used_pct(&self) -> f32 {
        pct(self.total.saturating_sub(self.free), self.total)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Power {
    pub on_battery: Option<bool>,
    /// The battery empties although a charger is connected.
    pub draining: Option<bool>,
    pub battery: Option<f32>,
    pub saver: Option<bool>,
    /// Name of the active power profile, e.g. "power-saver" or "powersave governor".
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    pub rx: f64,
    pub tx: f64,
    /// Signal strength in dBm: -50 is great, -80 is poor (Linux).
    pub wifi_dbm: Option<f32>,
    pub procs: Vec<NetProc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetProc {
    pub pid: u32,
    pub name: String,
    pub rx: f64,
    pub tx: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StartupItem {
    pub name: String,
    pub kind: StartupKind,
    /// File, unit or registry value that starts it.
    pub source: String,
    /// Owned by the user, so it can be disabled without admin rights.
    pub mine: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupKind {
    #[default]
    Autostart,
    LaunchAgent,
    LaunchDaemon,
    SystemdUser,
    Registry,
    StartupFolder,
}

/// Limits placed on us by a container runtime or systemd slice (Linux).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Container {
    pub cpu_limit: Option<f32>,
    /// Percent of scheduler periods in the window that hit the CPU limit.
    pub throttled: Option<f32>,
    pub mem_limit: Option<u64>,
    pub mem_used: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cache {
    /// Key into the cache allowlist in `fix.rs`.
    pub id: String,
    pub path: String,
    pub bytes: u64,
    /// Counting stopped early, so there is at least this much.
    pub partial: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Normal,
    /// Stuck in the kernel, usually waiting for a disk or network share.
    Blocked,
    Zombie,
    Stopped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub exe: String,
    /// The app a person would recognise: every Chrome helper says "Chrome".
    pub app: String,
    pub mem: u64,
    /// Percent of one core, so 200 means two full cores.
    pub cpu: f32,
    pub cpu_time_s: f64,
    /// Percent of the graphics chip (macOS).
    pub gpu: f32,
    /// Built for another processor and translated while it runs (Rosetta).
    pub translated: bool,
    pub age_s: u64,
    pub read: f64,
    pub write: f64,
    pub state: State,
    /// Runs as the current user.
    pub mine: bool,
    pub growth: Option<Growth>,
}

/// Memory gained by one process between two looks at it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub bytes: i64,
    pub over_s: f64,
}

impl Snapshot {
    pub fn cores(&self) -> usize {
        self.cpu.cores.len().max(1)
    }
    pub fn system_disk(&self) -> Option<&Disk> {
        self.disks.iter().find(|d| d.system)
    }
    pub fn disk_rate(&self) -> f64 {
        self.disks.iter().map(|d| d.read + d.write).sum()
    }

    /// Anybody can name a program or a folder. Escape codes in a name could redraw the terminal and fake a question.
    pub(crate) fn make_printable(&mut self) {
        let texts = [&mut self.os_name, &mut self.cpu_brand]
            .into_iter()
            .chain(&mut self.host_apps)
            .chain(&mut self.gaps)
            .chain(&mut self.power.profile)
            .chain(self.disks.iter_mut().flat_map(|d| [&mut d.mount, &mut d.fs]))
            .chain(self.startup.iter_mut().flat_map(|i| [&mut i.name, &mut i.source]))
            .chain(self.caches.iter_mut().flat_map(|c| [&mut c.id, &mut c.path]))
            .chain(self.network.procs.iter_mut().map(|n| &mut n.name))
            .chain(self.processes.iter_mut().flat_map(|p| [&mut p.name, &mut p.exe, &mut p.app]));
        for text in texts.filter(|t| t.contains(unprintable)) {
            *text = text.replace(unprintable, "?");
        }
    }
}

/// Control characters, and the ones that change the direction of the text after them.
pub(crate) fn unprintable(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub fn pct(part: u64, whole: u64) -> f32 {
    if whole == 0 { 0.0 } else { (part as f64 / whole as f64 * 100.0) as f32 }
}
