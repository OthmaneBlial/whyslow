//! Looks at the machine twice, a moment apart, and turns the difference into a `Snapshot`.
//!
//! Everything here is read-only and works without admin rights. Anything a platform
//! will not tell us becomes a line in `Snapshot::gaps` instead of an error.

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(windows)]
pub(crate) use platform::STARTUP_APPROVED;
#[cfg(all(windows, test))]
pub(crate) use platform::startup;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
#[path = "other.rs"]
mod platform;

use crate::apps;
use crate::config::Config;
use crate::snapshot::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Networks, System};

/// Traffic below this is not worth finding a culprit for.
const NOTABLE_TRAFFIC: f64 = 500.0 * 1024.0;

/// One process at one instant, with counters that only ever go up.
#[derive(Debug, Clone, Default)]
pub(crate) struct Raw {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub exe: String,
    pub script: Option<String>,
    pub renderer: bool,
    /// The executable of the app this one works for, when the system knows better than its name.
    pub owner: Option<String>,
    pub mem: u64,
    /// Part of `mem` that is probably shared with sibling processes.
    pub shared: u64,
    pub cpu_time_s: f64,
    pub gpu_ns: u64,
    pub translated: bool,
    pub age_s: u64,
    pub read: u64,
    pub written: u64,
    pub state: State,
    pub mine: bool,
}

/// One look at one mounted drive.
#[derive(Debug, Clone, Default)]
pub(crate) struct Drive {
    pub mount: PathBuf,
    /// Its name in `Counters::disk_io`.
    pub device: String,
    pub fs: String,
    pub total: u64,
    pub free: u64,
    pub read_only: bool,
    pub spinning: Option<bool>,
    pub inodes_used: Option<f32>,
    /// Bytes read and written since the computer started, for systems without `Counters::disk_io`.
    pub traffic: (u64, u64),
    pub silent: bool,
}

/// Machine-wide counters that only ever go up. `None` when the platform has no such counter.
#[derive(Debug, Clone, Default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct Counters {
    pub swap_in: Option<u64>,
    pub swap_out: Option<u64>,
    /// (time waiting for I/O, all CPU time), in ticks.
    pub iowait: Option<(u64, u64)>,
    /// Microseconds stalled on CPU, memory.
    pub cpu_stall: Option<u64>,
    pub mem_stall: Option<u64>,
    pub throttle_ms: Option<u64>,
    /// (periods, throttled periods) of our own cgroup.
    pub cgroup: Option<(u64, u64)>,
    /// Programs started since the computer did. Linux adds threads.
    pub spawned: Option<u64>,
    /// The part of `spawned` that has ended, where the system tells.
    pub ended: Option<u64>,
    /// Memory that counts as used, but is given back as soon as a program needs it.
    pub reclaimable: u64,
    /// How busy the graphics chip is at this moment, in percent.
    pub gpu: Option<f32>,
    /// Per kernel disk name: milliseconds busy, bytes read, bytes written.
    pub disk_io: HashMap<String, [u64; 3]>,
}

/// Slow-changing facts, gathered before the measuring window so they do not disturb it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub thermal: Thermal,
    pub power: Power,
    pub pressure: Option<Pressure>,
    pub compressed: Option<u64>,
    pub zram: bool,
    pub clock_cap: Option<f32>,
    pub container: Option<Container>,
    pub gpu: Option<f32>,
    pub wifi_dbm: Option<f32>,
    pub startup: Vec<StartupItem>,
    pub gaps: Vec<String>,
}

/// Everything that is compared with a later look.
struct Sample {
    at: Instant,
    procs: Vec<Raw>,
    counters: Counters,
    drives: Vec<Drive>,
    net: Option<Vec<NetRaw>>,
}

/// Keeps handles open so repeated snapshots (`--watch`) stay cheap.
pub struct Collector {
    sys: System,
    /// Listing the drives took forever once, so don't try again.
    drives_hang: bool,
    nets: Networks,
    facts: Facts,
    facts_at: Instant,
    /// The end of the previous look is the start of the next one.
    last: Option<Sample>,
    caches: Option<(Instant, Vec<Cache>)>,
    /// Look for caches to clean when the disk is fuller than this, or has fewer bytes left.
    disk_percent: f64,
    disk_free: u64,
}

impl Collector {
    pub fn new(cfg: &Config) -> Self {
        let facts = std::thread::spawn(platform::facts);
        let mut sys = System::new().unwrap_or_else(|_| unreachable!("sysinfo supports every platform we compile for"));
        sys.refresh_cpu_list(CpuRefreshKind::nothing().with_usage());
        let nets = Networks::new_with_refreshed_list().unwrap_or_else(|_| Networks::new().expect("empty network list"));
        Collector {
            sys,
            drives_hang: false,
            nets,
            facts: facts.join().unwrap_or_default(),
            facts_at: Instant::now(),
            last: None,
            caches: None,
            disk_percent: cfg.thresholds.disk_percent.min(85.0),
            disk_free: (cfg.thresholds.disk_free_gb.max(20.0) * 1e9) as u64,
        }
    }

    fn sample(&mut self) -> Sample {
        let drives = if self.drives_hang { None } else { in_time(platform::drives) };
        self.drives_hang = drives.is_none();
        let procs = platform::processes(&mut self.sys);
        let drives = drives.unwrap_or_default();
        Sample { at: Instant::now(), procs, counters: platform::counters(), drives, net: platform::net_counters() }
    }

    /// Watches the computer for `window`, or for what is left of it since the previous snapshot.
    pub fn snapshot(&mut self, window: Duration) -> Snapshot {
        if self.facts_at.elapsed() > Duration::from_secs(30) {
            self.facts = platform::facts();
            self.facts_at = Instant::now();
        }
        let first = self.last.take().filter(|s| s.at.elapsed() < window * 2).unwrap_or_else(|| {
            self.sys.refresh_cpu_usage();
            self.nets.refresh(true);
            self.sample()
        });
        std::thread::sleep(window.saturating_sub(first.at.elapsed()));
        let second = self.sample();
        let window = (second.at - first.at).as_secs_f64();
        let (c0, c1) = (&first.counters, &second.counters);
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory_specifics(MemoryRefreshKind::everything());
        self.nets.refresh(true);

        let mut snap = Snapshot {
            schema: SCHEMA,
            taken_at: now(),
            os: Os::current(),
            os_name: System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into()),
            cpu_brand: self.sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
            uptime_s: System::uptime().unwrap_or(0),
            window_s: window,
            // Single readings jump around, so both have to be high.
            gpu: c0.gpu.zip(c1.gpu).map(|(a, b)| a.min(b)).or(self.facts.gpu),
            // An app that opens or quits moves only one of the two. Programs that come and go move both.
            spawned: rate(c0.spawned, c1.spawned, window).map(|r| r.min(rate(c0.ended, c1.ended, window).unwrap_or(r)) as f32),
            thermal: self.facts.thermal.clone(),
            power: self.facts.power.clone(),
            startup: self.facts.startup.clone(),
            container: self.facts.container.clone(),
            gaps: self.facts.gaps.clone(),
            ..Default::default()
        };
        snap.cpu = Cpu {
            cores: self.sys.cpus().iter().map(|c| c.usage()).collect(),
            total: self.sys.global_cpu_usage(),
            load: System::load_average().ok().map(|l| [l.one, l.five, l.fifteen]).filter(|_| !cfg!(windows)),
            iowait: delta_pair(c0.iowait, c1.iowait),
            stalled: stall(c0.cpu_stall, c1.cpu_stall, window),
            clock_cap: self.facts.clock_cap,
        };
        if let (Some(a), Some(b)) = (c0.throttle_ms, c1.throttle_ms) {
            snap.thermal.throttled = Some((b.saturating_sub(a) as f64 / (window * 10.0)).min(100.0) as f32);
        }
        if let Some(c) = snap.container.as_mut() {
            c.throttled = delta_pair(c0.cgroup.map(|(p, t)| (t, p)), c1.cgroup.map(|(p, t)| (t, p)));
        }
        snap.memory = Memory {
            total: self.sys.total_memory(),
            // What sysinfo calls available on macOS includes memory that is in use but could be compressed.
            // Its used memory is the number Activity Monitor shows.
            available: self.sys.total_memory().saturating_sub(self.sys.used_memory().saturating_sub(c1.reclaimable)),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
            swap_in: rate(c0.swap_in, c1.swap_in, window),
            swap_out: rate(c0.swap_out, c1.swap_out, window),
            zram: self.facts.zram,
            compressed: self.facts.compressed,
            pressure: self.facts.pressure,
            stalled: stall(c0.mem_stall, c1.mem_stall, window),
        };
        snap.disks = disk_list(&first, &second, window);
        if self.drives_hang {
            snap.gaps.push("The drives of this computer took too long to answer, so whyslow left them out.".into());
        }
        snap.network = self.network(window, first.net.as_deref(), second.net.as_deref());
        (snap.processes, snap.host_apps) = processes(&first.procs, second.procs.clone(), window);
        let gpu: f32 = snap.processes.iter().map(|p| p.gpu).sum();
        if gpu > 0.0 || cfg!(target_os = "macos") {
            snap.gpu = Some(gpu.min(100.0));
        }
        let low = snap.system_disk().is_some_and(|d| d.crowded(self.disk_percent) || d.free < self.disk_free);
        if low {
            // Walking through big folders is real work, so the live view does it rarely.
            if self.caches.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(120)) {
                self.caches = Some((Instant::now(), crate::fix::measure_caches(Duration::from_millis(700))));
            }
            snap.caches = self.caches.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
        }
        self.last = Some(second);
        snap.make_printable();
        snap
    }

    fn network(&self, window: f64, before: Option<&[NetRaw]>, after: Option<&[NetRaw]>) -> Network {
        // Virtual interfaces repeat traffic already counted on the real one.
        let real = |n: &str| {
            !["lo", "utun", "bridge", "docker", "veth", "br-", "virbr", "tun", "tap", "vmenet", "awdl", "llw"]
                .iter()
                .any(|p| n.starts_with(p))
        };
        let sum = |f: fn(&sysinfo::NetworkData) -> u64| {
            self.nets.iter().filter(|(n, _)| real(&n.to_string_lossy())).map(|(_, d)| f(d)).sum::<u64>() as f64 / window
        };
        let mut net = Network { rx: sum(|d| d.received()), tx: sum(|d| d.transmitted()), wifi_dbm: self.facts.wifi_dbm, procs: vec![] };
        net.procs = match (before, after) {
            (Some(a), Some(b)) => net_rates(a, b, window),
            // Finding the culprit costs an extra second on some systems, so only do it when there is one.
            _ if net.rx + net.tx > NOTABLE_TRAFFIC => platform::net_probe().map(|(a, b, secs)| net_rates(&a, &b, secs)).unwrap_or_default(),
            _ => vec![],
        };
        net
    }
}

/// Runs a job that a dead drive could block forever, and gives up on it after two seconds.
fn in_time<T: Send + 'static>(job: fn() -> T) -> Option<T> {
    let (done, result) = mpsc::channel();
    std::thread::spawn(move || done.send(job()));
    result.recv_timeout(Duration::from_secs(2)).ok()
}

/// The drive that holds this folder: the one with the longest matching path.
fn drive_of<'a>(drives: &'a [Drive], folder: &Path) -> Option<&'a Drive> {
    drives.iter().filter(|d| folder.starts_with(&d.mount)).max_by_key(|d| d.mount.components().count())
}

pub(crate) fn free_space(folder: &Path) -> u64 {
    in_time(platform::drives).and_then(|drives| drive_of(&drives, folder).map(|d| d.free)).unwrap_or(0)
}

fn disk_list(first: &Sample, second: &Sample, window: f64) -> Vec<Disk> {
    let system_mount = drive_of(&second.drives, &home_dir().unwrap_or_default()).map(|d| &d.mount);
    let mut disks: Vec<Disk> = Vec::new();
    for d in &second.drives {
        let system = Some(&d.mount) == system_mount;
        let minor = d.read_only || d.total < GB || platform::ignore_mount(&d.mount);
        if minor && !system && !d.silent {
            continue;
        }
        let per_second = |a: u64, b: u64| b.saturating_sub(a) as f64 / window;
        let (busy, read, write) = match (first.counters.disk_io.get(&d.device), second.counters.disk_io.get(&d.device)) {
            (Some(a), Some(b)) => (Some((per_second(a[0], b[0]) / 10.0).min(100.0) as f32), per_second(a[1], b[1]), per_second(a[2], b[2])),
            _ => {
                let before = first.drives.iter().find(|p| p.mount == d.mount).map_or(d.traffic, |p| p.traffic);
                (None, per_second(before.0, d.traffic.0), per_second(before.1, d.traffic.1))
            }
        };
        disks.push(Disk {
            mount: d.mount.display().to_string(),
            fs: d.fs.clone(),
            total: d.total,
            free: d.free,
            spinning: d.spinning,
            system,
            read,
            write,
            busy,
            inodes_used: d.inodes_used,
            silent: d.silent,
        });
    }
    disks.sort_by_key(|d| !d.system);
    disks
}

/// The drives as sysinfo sees them.
#[cfg(not(target_os = "linux"))]
pub(crate) fn listed_drives() -> Vec<Drive> {
    use sysinfo::DiskKind;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let drive = |d: &sysinfo::Disk| Drive {
        mount: d.mount_point().into(),
        device: platform::device_name(d.name(), d.mount_point()),
        fs: d.file_system().to_string_lossy().into_owned(),
        total: d.total_space(),
        free: d.available_space(),
        read_only: d.is_read_only(),
        spinning: match d.kind() {
            DiskKind::HDD => Some(true),
            DiskKind::SSD => Some(false),
            DiskKind::Unknown(_) => None,
        },
        traffic: (d.usage().total_read_bytes, d.usage().total_written_bytes),
        ..Default::default()
    };
    disks.iter().flat_map(|d| d.iter()).map(drive).collect()
}

/// Bytes moved so far by one process.
#[derive(Debug, Clone, Default)]
pub(crate) struct NetRaw {
    pub pid: u32,
    pub name: String,
    pub rx: u64,
    pub tx: u64,
}

fn net_rates(before: &[NetRaw], after: &[NetRaw], secs: f64) -> Vec<NetProc> {
    let old: HashMap<u32, (u64, u64)> = before.iter().map(|n| (n.pid, (n.rx, n.tx))).collect();
    let mut procs: Vec<NetProc> = after
        .iter()
        .filter_map(|n| {
            // A process that appeared mid-window reports its lifetime total, which is not a rate.
            let (rx, tx) = *old.get(&n.pid)?;
            let p = NetProc {
                pid: n.pid,
                name: n.name.clone(),
                rx: n.rx.saturating_sub(rx) as f64 / secs,
                tx: n.tx.saturating_sub(tx) as f64 / secs,
            };
            (p.rx + p.tx > 1024.0).then_some(p)
        })
        .collect();
    procs.sort_by(|a, b| (b.rx + b.tx).total_cmp(&(a.rx + a.tx)));
    procs.truncate(10);
    procs
}

/// The processes, and the apps we are running inside.
fn processes(before: &[Raw], after: Vec<Raw>, window: f64) -> (Vec<Proc>, Vec<String>) {
    let me = std::process::id();
    let parent = after.iter().find(|r| r.pid == me).map(|r| r.ppid);
    let old: HashMap<u32, &Raw> = before.iter().map(|r| (r.pid, r)).collect();
    let mut shared: HashMap<u32, u64> = HashMap::new();
    let mut procs: Vec<Proc> = after
        .into_iter()
        .filter(|r| r.pid != me && r.ppid != me)
        .map(|r| {
            let prev = old.get(&r.pid).filter(|p| p.name == r.name && p.cpu_time_s <= r.cpu_time_s);
            let cpu = match prev {
                Some(p) => (r.cpu_time_s - p.cpu_time_s) / window * 100.0,
                None => r.cpu_time_s.min(window) / window * 100.0,
            };
            shared.insert(r.pid, r.shared.min(r.mem));
            let app = match &r.owner {
                Some(exe) => apps::app_name(exe.rsplit('/').next().unwrap_or(exe), exe, None),
                None => apps::app_name(&r.name, &r.exe, r.script.as_deref()),
            };
            Proc {
                pid: r.pid,
                ppid: r.ppid,
                app,
                name: if r.renderer && !r.name.contains('(') { format!("{} (Renderer)", r.name) } else { r.name },
                exe: r.exe,
                mem: r.mem,
                cpu: cpu as f32,
                cpu_time_s: r.cpu_time_s,
                gpu: prev.map_or(0.0, |p| r.gpu_ns.saturating_sub(p.gpu_ns) as f64 / 1e7 / window) as f32,
                translated: r.translated,
                age_s: r.age_s,
                read: prev.map_or(0.0, |p| r.read.saturating_sub(p.read) as f64 / window),
                write: prev.map_or(0.0, |p| r.written.saturating_sub(p.written) as f64 / window),
                // Everything waits for a disk now and then. Only without any progress is it stuck.
                state: match (r.state, prev) {
                    (State::Blocked, Some(p))
                        if p.state == State::Blocked && (p.cpu_time_s, p.read, p.written) == (r.cpu_time_s, r.read, r.written) =>
                    {
                        State::Blocked
                    }
                    (State::Blocked, _) => State::Normal,
                    (state, _) => state,
                },
                mine: r.mine,
                growth: prev.filter(|_| window >= 4.0).map(|p| Growth { bytes: r.mem as i64 - p.mem as i64, over_s: window }),
            }
        })
        .collect();
    inherit_apps(&mut procs);
    count_shared_memory_once(&mut procs, &shared);
    procs.sort_by_key(|p| std::cmp::Reverse(p.mem));
    let host_apps = parent.map(|p| ancestors(&procs, p)).unwrap_or_default();
    (procs, host_apps)
}

fn ancestors(procs: &[Proc], mut pid: u32) -> Vec<String> {
    let mut apps = vec![];
    // Bounded, because parent links read at slightly different moments can form a loop.
    for _ in 0..32 {
        let Some(p) = procs.iter().find(|p| p.pid == pid) else { break };
        apps.push(p.app.clone());
        pid = p.ppid;
    }
    apps
}

/// A helper with its own name that lives in its parent's install folder belongs to that parent.
fn inherit_apps(procs: &mut [Proc]) {
    let parents: HashMap<u32, (String, String)> = procs.iter().map(|p| (p.pid, (p.exe.clone(), p.app.clone()))).collect();
    for p in procs.iter_mut() {
        if apps::is_public_name(&p.app) || apps::is_interpreter(&p.name) {
            continue;
        }
        let Some((exe, app)) = parents.get(&p.ppid) else { continue };
        let folder = |e: &str| e.rfind(['/', '\\']).map(|i| e[..i].to_string());
        const SHARED: &[&str] = &["/bin", "/usr/bin", "/usr/local/bin", "/usr/sbin", "/sbin", "/usr/libexec", "/opt/homebrew/bin"];
        if let (Some(theirs), Some(mine)) = (folder(exe), folder(&p.exe))
            && theirs.len() > 1
            && !SHARED.contains(&theirs.as_str())
            && !theirs.to_lowercase().ends_with("system32")
            && mine.starts_with(&theirs)
        {
            p.app = app.clone();
        }
    }
}

/// Forty browser processes share one copy of the browser. Count it for the biggest one only.
fn count_shared_memory_once(procs: &mut [Proc], shared: &HashMap<u32, u64>) {
    let mut biggest: HashMap<String, (u32, u64)> = HashMap::new();
    for p in procs.iter() {
        let e = biggest.entry(p.app.clone()).or_insert((p.pid, p.mem));
        if p.mem > e.1 {
            *e = (p.pid, p.mem);
        }
    }
    for p in procs.iter_mut() {
        if biggest[&p.app].0 != p.pid {
            p.mem -= shared.get(&p.pid).copied().unwrap_or(0).min(p.mem);
        }
    }
}

fn rate(a: Option<u64>, b: Option<u64>, window: f64) -> Option<f64> {
    Some(b?.saturating_sub(a?) as f64 / window)
}

/// Pressure counters are in microseconds: percent of the window spent stalled.
fn stall(a: Option<u64>, b: Option<u64>, window: f64) -> Option<f32> {
    Some((b?.saturating_sub(a?) as f64 / (window * 10_000.0)).min(100.0) as f32)
}

fn delta_pair(a: Option<(u64, u64)>, b: Option<(u64, u64)>) -> Option<f32> {
    let ((part0, all0), (part1, all1)) = (a?, b?);
    Some(pct(part1.saturating_sub(part0), all1.saturating_sub(all0)))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::home_dir().filter(|h| h.is_absolute())
}

/// Runs a read-only system tool in the C locale and returns what it printed.
pub(crate) fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
