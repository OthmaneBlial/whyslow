//! Linux: everything comes from /proc and /sys, plus `ss` and `systemctl --user` when present.

use super::{Counters, Drive, Facts, NetRaw, Raw, home_dir, run};
use crate::apps;
use crate::snapshot::*;
use std::collections::HashMap;
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{LazyLock, Mutex};
use sysinfo::{Components, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

pub(crate) fn facts() -> Facts {
    let mut gaps = vec![];
    if !Path::new("/proc/pressure/memory").exists() {
        gaps.push("This kernel has no pressure stall information, so memory and CPU waits are estimated.".into());
    }
    if !Path::new("/sys/devices/system/cpu/cpu0/thermal_throttle").exists() {
        gaps.push("This CPU does not report thermal throttling to Linux.".into());
    }
    let hottest_c = Components::new_with_refreshed_list()
        .ok()
        .and_then(|c| c.iter().filter_map(|c| c.temperature()).filter(|t| (1.0..150.0).contains(t)).max_by(f32::total_cmp));
    Facts {
        thermal: Thermal { hottest_c, ..Default::default() },
        power: power(),
        clock_cap: clock_cap(),
        container: container(),
        gpu: nvidia_gpu(),
        wifi_dbm: read("/proc/net/wireless").and_then(|t| parse_wireless(&t)),
        zram: read("/proc/swaps").is_some_and(|s| only_zram(&s)),
        startup: startup(),
        gaps,
        ..Default::default()
    }
}

fn read(path: impl AsRef<Path>) -> Option<String> {
    read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn number(path: impl AsRef<Path>) -> Option<u64> {
    read(path)?.parse().ok()
}

/// AMD's driver tells how busy the chip is.
fn amd_gpu() -> Option<f32> {
    let cards = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    cards.filter_map(|c| number(c.path().join("device/gpu_busy_percent"))).max().map(|busy| busy as f32)
}

/// For Nvidia's we have to ask its own tool.
fn nvidia_gpu() -> Option<f32> {
    // A sleeping laptop chip would need seconds, and power, to wake up for the question.
    let mut nvidia = std::fs::read_dir("/sys/bus/pci/drivers/nvidia").ok()?.flatten().map(|d| d.path().join("power/runtime_status"));
    nvidia.any(|status| read(status).as_deref() == Some("active")).then_some(())?;
    run("nvidia-smi", &["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])?
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .max_by(f32::total_cmp)
}

/// "wlan0: 0000   52.  -58.  -256 ...": status, link quality, signal level, noise.
fn parse_wireless(text: &str) -> Option<f32> {
    let levels = text.lines().skip(2).filter_map(|l| l.split_whitespace().nth(3)?.trim_end_matches('.').parse::<f32>().ok());
    levels.filter(|dbm| (-120.0..0.0).contains(dbm)).max_by(f32::total_cmp)
}

fn supplies(dir: &Path) -> Power {
    let (mut p, mut plugged_in, mut discharging) = (Power::default(), false, None);
    for supply in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        match read(supply.join("type")).as_deref() {
            Some("Mains") => plugged_in |= number(supply.join("online")) == Some(1),
            // Wireless mice and keyboards also show up here, with scope "Device".
            Some("Battery") if read(supply.join("scope")).as_deref() != Some("Device") => {
                p.battery = number(supply.join("capacity")).map(|c| c as f32);
                // Laptops with two batteries empty one after the other.
                discharging = Some(discharging == Some(true) || read(supply.join("status")).as_deref() == Some("Discharging"));
            }
            _ => {}
        }
    }
    p.on_battery = discharging.map(|d| d && !plugged_in);
    p.draining = discharging.map(|d| d && plugged_in);
    p
}

fn power() -> Power {
    let mut p = supplies(Path::new("/sys/class/power_supply"));
    let policy = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
    let driver = read(policy.join("scaling_driver")).unwrap_or_default();
    let governor = read(policy.join("scaling_governor")).unwrap_or_default();
    let preference = read(policy.join("energy_performance_preference")).unwrap_or_default();
    let profile = read("/sys/firmware/acpi/platform_profile").unwrap_or_default();
    if matches!(profile.as_str(), "low-power" | "quiet") {
        p.profile = Some(format!("{profile} platform profile"));
    } else if preference == "power" {
        p.profile = Some("power-saver CPU preference".into());
    } else if governor == "powersave" && !driver.contains("pstate") {
        // With the pstate drivers "powersave" is the normal, fully dynamic mode.
        p.profile = Some("powersave CPU governor".into());
    }
    p.saver = (!profile.is_empty() || !governor.is_empty()).then_some(p.profile.is_some());
    p
}

/// The best core decides: laptops often cap only their efficiency cores.
fn clock_cap() -> Option<f32> {
    let cpus = std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten().map(|e| e.path().join("cpufreq"));
    let caps = cpus.filter_map(|p| Some((number(p.join("scaling_max_freq"))?, number(p.join("cpuinfo_max_freq"))?)));
    let (allowed, possible) = caps.fold((0, 0), |(a, b), (x, y)| (a.max(x), b.max(y)));
    (possible > 0).then(|| pct(allowed, possible))
}

/// `cpu.max` exists at this path only when we are inside a container or a delegated slice.
fn container() -> Option<Container> {
    let cg = Path::new("/sys/fs/cgroup");
    let cpu_limit = read(cg.join("cpu.max")).and_then(|m| {
        let (quota, period) = m.split_once(' ')?;
        Some(quota.parse::<f32>().ok()? / period.parse::<f32>().ok()?)
    });
    let mem_limit = number(cg.join("memory.max"));
    let mem_stat = read(cg.join("memory.stat")).unwrap_or_default();
    let mem_used = number(cg.join("memory.current")).map(|used| used.saturating_sub(file_cache(&mem_stat)));
    (cpu_limit.is_some() || mem_limit.is_some()).then_some(Container { cpu_limit, mem_limit, mem_used, throttled: None })
}

/// Files a container has read stay in its memory until something else needs the room.
fn file_cache(memory_stat: &str) -> u64 {
    let value = |key: &str| memory_stat.lines().find_map(|l| l.strip_prefix(key)?.trim().parse::<u64>().ok()).unwrap_or(0);
    value("active_file ") + value("inactive_file ")
}

/// The same for ZFS, which keeps files in a cache that Linux counts as used memory.
fn zfs_cache(arcstats: &str) -> u64 {
    let value = |key: &str| arcstats.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0);
    value("size ").saturating_sub(value("c_min "))
}

fn startup() -> Vec<StartupItem> {
    let config: Option<PathBuf> = std::env::var_os("XDG_CONFIG_HOME").map(Into::into).or_else(|| home_dir().map(|h| h.join(".config")));
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let mut entries: HashMap<String, StartupItem> = HashMap::new();
    // A user file with the same name replaces the system one, so read the user's folder last.
    let dirs = [Some("/etc/xdg/autostart".into()), config.as_ref().map(|c| c.join("autostart"))];
    for (mine, dir) in dirs.into_iter().enumerate().filter_map(|(i, d)| Some((i == 1, d?))) {
        for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
            let Some(file) = path.file_name().and_then(|f| f.to_str()).filter(|f| f.ends_with(".desktop")) else { continue };
            match read(&path).and_then(|text| desktop_entry(&text, &desktop)) {
                Some(name) => {
                    let item = StartupItem { name, kind: StartupKind::Autostart, source: path.display().to_string(), mine };
                    entries.insert(file.to_string(), item);
                }
                None => {
                    entries.remove(file);
                }
            }
        }
    }
    let mut items: Vec<StartupItem> = entries.into_values().collect();
    items.extend(config.map(|c| user_units(&c.join("systemd/user"))).unwrap_or_default());
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}

/// Services this user switched on. System-wide ones are part of the distribution, and need root to turn off.
fn user_units(dir: &Path) -> Vec<StartupItem> {
    let list = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let wants = list(dir).into_iter().filter(|p| p.extension().is_some_and(|e| e == "wants"));
    let units = wants.flat_map(|w| list(&w)).filter(|u| u.extension().is_some_and(|e| e == "service"));
    units
        .filter_map(|u| {
            Some(StartupItem {
                name: u.file_stem()?.to_str()?.to_string(),
                kind: StartupKind::SystemdUser,
                source: u.file_name()?.to_str()?.to_string(),
                mine: true,
            })
        })
        .collect()
}

/// The app's name if this autostart entry is active on the current desktop.
fn desktop_entry(text: &str, desktop: &str) -> Option<String> {
    let main = text.split("\n[").next()?;
    let get = |key: &str| main.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(str::trim));
    let listed = |v: &str| v.split(';').any(|d| !d.is_empty() && desktop.split(':').any(|c| c.eq_ignore_ascii_case(d)));
    // NoDisplay marks the desktop's own parts, which its settings do not list either.
    let off = ["Hidden", "NoDisplay", "X-GNOME-HiddenUnderSystemd"].iter().any(|k| get(k) == Some("true"))
        || get("X-GNOME-Autostart-enabled") == Some("false")
        || get("OnlyShowIn").is_some_and(|v| !listed(v))
        || get("NotShowIn").is_some_and(listed);
    if off { None } else { get("Name").map(str::to_string) }
}

pub(crate) fn processes(sys: &mut System) -> Vec<Raw> {
    let what = ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .without_tasks();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
    // SAFETY: getuid and sysconf cannot fail for these arguments.
    let (me, page) = unsafe { (libc::getuid(), libc::sysconf(libc::_SC_PAGESIZE) as u64) };
    let meminfo = read("/proc/meminfo").unwrap_or_default();
    let swapping = kilobytes(&meminfo, "SwapFree:") < kilobytes(&meminfo, "SwapTotal:");
    sys.processes()
        .values()
        .filter(|p| p.thread_kind().is_none())
        .map(|p| {
            let pid = p.pid().as_u32();
            let name = p.name().to_string_lossy().into_owned();
            let cmd: Vec<String> = p.cmd().iter().map(|a| a.to_string_lossy().into_owned()).collect();
            let statm = read_to_string(format!("/proc/{pid}/statm")).unwrap_or_default();
            let shared = statm.split(' ').nth(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * page;
            // What an app has in swap comes back too when it quits, and the biggest app may be mostly there.
            let status = if swapping { read_to_string(format!("/proc/{pid}/status")).unwrap_or_default() } else { String::new() };
            let disk = p.disk_usage();
            Raw {
                pid,
                ppid: p.parent().map_or(0, |p| p.as_u32()),
                exe: p.exe().map(|e| e.display().to_string()).unwrap_or_default(),
                script: apps::is_interpreter(&name).then(|| apps::script_name(&cmd)).flatten(),
                renderer: is_renderer(&cmd),
                name,
                mem: p.memory() + kilobytes(&status, "VmSwap:"),
                shared,
                cpu_time_s: p.accumulated_cpu_time() as f64 / 1000.0,
                age_s: p.run_time(),
                read: disk.total_read_bytes,
                written: disk.total_written_bytes,
                state: match p.status() {
                    ProcessStatus::Zombie => State::Zombie,
                    ProcessStatus::UninterruptibleDiskSleep => State::Blocked,
                    ProcessStatus::Stop => State::Stopped,
                    _ => State::Normal,
                },
                gpu_ns: 0,
                translated: false,
                mine: std::fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == me),
            }
        })
        .collect()
}

/// Is this a browser tab or extension? Chrome's processes replace their arguments with one long string.
fn is_renderer(cmd: &[String]) -> bool {
    let mut words = cmd.iter().flat_map(|a| a.split(' '));
    // Chrome also draws its own toolbar and menus this way.
    words.clone().any(|w| w == "--type=renderer") && !words.any(|w| w == "--top-chrome-webui")
}

/// The value of a line like "VmSwap:     1234 kB", in bytes. Zero if there is none.
fn kilobytes(text: &str, key: &str) -> u64 {
    text.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * KB
}

pub(crate) fn counters() -> Counters {
    let vmstat = read("/proc/vmstat").unwrap_or_default();
    // SAFETY: sysconf cannot fail for this argument.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) as u64 };
    let stat = read("/proc/stat").unwrap_or_default();
    let pages = |key: &str| vmstat.lines().find_map(|l| l.strip_prefix(key)?.trim().parse::<u64>().ok()).map(|n| n * page);
    let throttle = std::fs::read_dir("/sys/devices/system/cpu").into_iter().flatten().flatten();
    let throttle_ms = throttle.filter_map(|e| number(e.path().join("thermal_throttle/package_throttle_total_time_ms"))).max();
    let cpu_stat = read("/sys/fs/cgroup/cpu.stat").unwrap_or_default();
    let cg = |key: &str| cpu_stat.lines().find_map(|l| l.strip_prefix(key)?.trim().parse::<u64>().ok());
    let spawned = stat.lines().find_map(|l| l.strip_prefix("processes ")?.trim().parse::<u64>().ok());
    let alive = read("/proc/loadavg").and_then(|t| parse_tasks(&t));
    Counters {
        ended: spawned.zip(alive).map(|(all, alive)| all.saturating_sub(alive)),
        swap_in: pages("pswpin "),
        swap_out: pages("pswpout "),
        iowait: parse_iowait(&stat),
        spawned,
        cpu_stall: read("/proc/pressure/cpu").and_then(|t| parse_stall(&t)),
        mem_stall: read("/proc/pressure/memory").and_then(|t| parse_stall(&t)),
        throttle_ms,
        reclaimable: read("/proc/spl/kstat/zfs/arcstats").map_or(0, |t| zfs_cache(&t)),
        gpu: amd_gpu(),
        cgroup: cg("nr_periods ").zip(cg("nr_throttled ")),
        disk_io: read("/proc/diskstats").unwrap_or_default().lines().filter_map(parse_diskstat).collect(),
    }
}

/// A line of /proc/diskstats: major minor name, then counters. Sectors are always 512 bytes here.
fn parse_diskstat(line: &str) -> Option<(String, [u64; 3])> {
    let f: Vec<&str> = line.split_whitespace().collect();
    let n = |i: usize| f.get(i)?.parse::<u64>().ok();
    Some((f.get(2)?.to_string(), [n(12)?, n(5)? * 512, n(9)? * 512]))
}

/// /proc/swaps: a header, then device, type, size, used and priority. Idle swap files don't count.
fn only_zram(swaps: &str) -> bool {
    let mut used = swaps.lines().skip(1).filter(|l| l.split_whitespace().nth(3).is_some_and(|used| used != "0")).peekable();
    used.peek().is_some() && used.all(|l| l.starts_with("/dev/zram"))
}

/// /proc/loadavg: "0.20 0.18 0.12 1/523 11206", where 523 is how many processes and threads exist.
fn parse_tasks(loadavg: &str) -> Option<u64> {
    loadavg.split_whitespace().nth(3)?.split_once('/')?.1.parse().ok()
}

/// First line of /proc/stat: user nice system idle iowait irq softirq steal...
fn parse_iowait(stat: &str) -> Option<(u64, u64)> {
    let ticks: Vec<u64> = stat.lines().next()?.split_whitespace().skip(1).take(8).filter_map(|t| t.parse().ok()).collect();
    Some((*ticks.get(4)?, ticks.iter().sum()))
}

/// "some avg10=0.00 avg60=0.00 avg300=0.00 total=12345", total in microseconds.
fn parse_stall(text: &str) -> Option<u64> {
    text.lines().find(|l| l.starts_with("some"))?.rsplit("total=").next()?.trim().parse().ok()
}

/// `ss` shows byte counters for our own TCP connections without root.
pub(crate) fn net_counters() -> Option<Vec<NetRaw>> {
    run("ss", &["-tinpH", "state", "established"]).map(|o| parse_ss(&o))
}

pub(crate) fn net_probe() -> Option<(Vec<NetRaw>, Vec<NetRaw>, f64)> {
    None
}

fn parse_ss(out: &str) -> Vec<NetRaw> {
    let mut procs: HashMap<u32, NetRaw> = HashMap::new();
    let mut owner: Option<(u32, String)> = None;
    for line in out.lines() {
        if !line.starts_with(char::is_whitespace) {
            owner = line.split_once("users:((\"").and_then(|(_, rest)| {
                let (name, rest) = rest.split_once('"')?;
                let pid = rest.split_once("pid=")?.1.split(',').next()?.parse().ok()?;
                Some((pid, name.to_string()))
            });
        }
        let Some((pid, name)) = &owner else { continue };
        let field = |key: &str| line.split_whitespace().find_map(|w| w.strip_prefix(key)?.parse::<u64>().ok()).unwrap_or(0);
        let entry = procs.entry(*pid).or_insert_with(|| NetRaw { pid: *pid, name: name.clone(), ..Default::default() });
        entry.rx += field("bytes_received:");
        entry.tx += field("bytes_sent:");
    }
    procs.into_values().collect()
}

pub(crate) fn ignore_mount(mount: &Path) -> bool {
    ["/boot", "/snap", "/var/lib/docker", "/run", "/etc", "/proc", "/sys", "/dev"].iter().any(|p| mount.starts_with(p))
}

/// What /proc/mounts says about one mount.
struct Mount {
    device: String,
    path: PathBuf,
    fs: String,
}

fn parse_mounts(text: &str) -> Vec<Mount> {
    let plain = |s: &str| s.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\");
    let mount = |l: &str| {
        let mut words = l.split_whitespace().map(plain);
        Some(Mount { device: words.next()?, path: words.next()?.into(), fs: words.next()? })
    };
    text.lines().filter_map(mount).collect()
}

/// Lives on another computer, or in a program that may hang. "fuseblk" is a local disk, usually from Windows.
fn is_remote(fs: &str) -> bool {
    ["nfs", "nfs4", "cifs", "smb3", "9p", "ceph", "glusterfs", "afs", "fuse"].contains(&fs) || fs.starts_with("fuse.")
}

/// Local drives, and the network drives that stopped answering.
pub(crate) fn drives() -> Vec<Drive> {
    // Kept in memory, read-only by design, or (autofs) mounted by the mere question.
    const SKIPPED: &[&str] = &["tmpfs", "devtmpfs", "ramfs", "squashfs", "iso9660", "autofs"];
    let mounts = parse_mounts(&read("/proc/mounts").unwrap_or_default());
    let (remote, local): (Vec<Mount>, Vec<Mount>) = mounts.into_iter().partition(|m| is_remote(&m.fs));
    let look = |m: Mount| {
        let space = statvfs(&m.path).filter(|s| s.f_blocks > 0)?;
        let block_device = block_device(&m);
        // For a partition, the file is one folder up.
        let queue = |dir: &Path| number(dir.join("queue/rotational"));
        #[allow(clippy::unnecessary_cast)] // These are 32 bits on some targets.
        let (size, files, free_files) = (space.f_frsize as u64, space.f_files as u64, space.f_ffree as u64);
        #[allow(clippy::unnecessary_cast)]
        let (blocks, free) = (space.f_blocks as u64, space.f_bavail as u64);
        Some(Drive {
            device: block_device.as_deref().unwrap_or(Path::new(&m.device)).file_name()?.to_string_lossy().into_owned(),
            total: blocks * size,
            free: free * size,
            read_only: space.f_flag & libc::ST_RDONLY != 0,
            spinning: block_device
                .and_then(|d| queue(&d).or_else(|| queue(d.parent()?)))
                .filter(|r| *r == 0 || !virtual_machine())
                .map(|r| r == 1),
            inodes_used: (files > 0).then(|| pct(files.saturating_sub(free_files), files)),
            mount: m.path,
            fs: m.fs,
            ..Default::default()
        })
    };
    let local = local.into_iter().filter(|m| !SKIPPED.contains(&m.fs.as_str())).filter_map(look);
    local.chain(silent(remote).into_iter().map(|m| Drive { mount: m.path, fs: m.fs, silent: true, ..Default::default() })).collect()
}

/// Virtual disks claim to spin, whatever they are made of.
fn virtual_machine() -> bool {
    read("/proc/cpuinfo").is_some_and(|t| t.lines().find(|l| l.starts_with("flags")).is_some_and(|l| l.contains(" hypervisor")))
}

/// The network drives that have not answered since the last call. A dead one blocks whoever asks, maybe
/// forever, so each question gets a thread of its own, and there is no second question before the first answer.
fn silent(mounts: Vec<Mount>) -> Vec<Mount> {
    static ASKED: LazyLock<Mutex<HashMap<PathBuf, Receiver<()>>>> = LazyLock::new(Default::default);
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked.retain(|path, _| mounts.iter().any(|m| m.path == *path));
    let is_silent = |m: &Mount| {
        if asked.get(&m.path).is_some_and(|answer| answer.try_recv() == Err(TryRecvError::Empty)) {
            return true;
        }
        let (answer, wait) = channel();
        let path = m.path.clone();
        std::thread::spawn(move || {
            statvfs(&path);
            let _ = answer.send(());
        });
        asked.insert(m.path.clone(), wait);
        false
    };
    mounts.into_iter().filter(is_silent).collect()
}

/// Its folder in /sys. The device can be named anything ("/dev/root", "/dev/mapper/home",
/// "/dev/disk/by-uuid/..."), so the number decides. Some mounts name a device that isn't there.
fn block_device(m: &Mount) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let numbers = [std::fs::metadata(&m.device).map(|m| m.rdev()), std::fs::metadata(&m.path).map(|m| m.dev())];
    let by_number = |dev: u64| std::fs::canonicalize(format!("/sys/dev/block/{}:{}", libc::major(dev), libc::minor(dev))).ok();
    numbers.into_iter().flatten().filter(|dev| *dev != 0).find_map(by_number)
}

fn statvfs(path: &Path) -> Option<libc::statvfs> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut space = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `path` is a valid C string and `space` is large enough for the result.
    (unsafe { libc::statvfs(path.as_ptr(), space.as_mut_ptr()) } == 0).then(|| unsafe { space.assume_init() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_are_recognised() {
        let chrome = |args: &str| is_renderer(&[format!("/opt/google/chrome/chrome {args}")]);
        assert!(chrome("--type=renderer --crashpad-handler-pid=2701 --lang=en-US"));
        assert!(!chrome("--type=renderer --top-chrome-webui --crashpad-handler-pid=2701"));
        assert!(!chrome("--type=gpu-process --crashpad-handler-pid=2701"));
        assert!(is_renderer(&["/usr/share/code/code".into(), "--type=renderer".into()]));
    }

    #[test]
    fn mounts_are_sorted() {
        let mounts = parse_mounts("/dev/sda2 / ext4 rw 0 0\nnas:/data /mnt/my\\040nas nfs4 rw 0 0\nbroken\n");
        assert_eq!(mounts.len(), 2);
        assert_eq!(mounts[1].path, Path::new("/mnt/my nas"));
        assert!(!is_remote(&mounts[0].fs) && is_remote(&mounts[1].fs) && is_remote("fuse.sshfs") && !is_remote("fuseblk"));
    }

    #[test]
    fn tasks_are_counted() {
        assert_eq!(parse_tasks("0.20 0.18 0.12 1/523 11206"), Some(523));
        assert_eq!(parse_tasks("broken"), None);
    }

    #[test]
    fn caches_are_not_used_memory() {
        assert_eq!(file_cache("anon 9000\nfile 700\nshmem 100\ninactive_file 400\nactive_file 200\n"), 600);
        let arc = "13 1 0x01 147 39984 5 9\nname                            type data\nhits                            4    8\nc_min                           4    1000\nsize                            4    9000\n";
        assert_eq!((zfs_cache(arc), zfs_cache("")), (8000, 0));
    }

    #[test]
    fn reads_proc_files() {
        assert_eq!(kilobytes("VmRSS:\t    2048 kB\nVmSwap:\t    1024 kB\n", "VmSwap:"), MB);
        assert_eq!(kilobytes("", "VmSwap:"), 0);
        let line = " 259       2 nvme0n1p2 100 0 2000 30 50 0 1000 20 0 440 50 0 0 0 0";
        assert_eq!(parse_diskstat(line), Some(("nvme0n1p2".into(), [440, 1_024_000, 512_000])));
        assert_eq!(parse_iowait("cpu  10 0 10 60 20 0 0 0 0 0\ncpu0 1 1 1"), Some((20, 100)));
        assert_eq!(parse_stall("some avg10=1.00 avg60=0.10 avg300=0.00 total=4242\nfull avg10=0 total=1"), Some(4242));
    }

    #[test]
    fn notices_a_charger_that_is_too_weak() {
        let dir = std::env::temp_dir().join(format!("whyslow-power-{}", std::process::id()));
        let write = |file: &str, text: &str| {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        };
        let state = || {
            let p = supplies(&dir);
            (p.battery, p.on_battery, p.draining)
        };
        for (file, text) in [("AC/type", "Mains"), ("AC/online", "1"), ("BAT0/type", "Battery"), ("BAT0/capacity", "43")] {
            write(file, text);
        }
        for (file, text) in [("mouse/type", "Battery"), ("mouse/scope", "Device"), ("mouse/capacity", "3")] {
            write(file, text);
        }
        write("BAT0/status", "Discharging\n");
        let weak = state();
        write("AC/online", "0");
        let unplugged = state();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(weak, (Some(43.0), Some(false), Some(true)));
        assert_eq!(unplugged, (Some(43.0), Some(true), Some(false)));
        assert_eq!(state(), (None, None, None));
    }

    #[test]
    fn reads_the_wifi_signal() {
        let head = "Inter-| sta-|   Quality        |   Discarded packets\n face | tus | link level noise |  nwid  crypt\n";
        assert_eq!(parse_wireless(&format!("{head}wlp1s0: 0000   29.  -81.  -256        0      0\n")), Some(-81.0));
        assert_eq!(parse_wireless(head), None);
    }

    #[test]
    fn tells_compressed_swap_from_swap_on_disk() {
        let swaps = |rows: &str| format!("Filename\tType\tSize\tUsed\tPriority\n{rows}");
        assert!(only_zram(&swaps("/dev/zram0 partition 8388604 2048 100\n/swapfile file 4194300 0 -2\n")));
        assert!(!only_zram(&swaps("/dev/zram0 partition 8388604 2048 100\n/swapfile file 4194300 512 -2\n")));
        assert!(!only_zram(&swaps("/dev/zram0 partition 8388604 0 100\n")));
    }

    #[test]
    fn reads_ss() {
        let out = "0 0 10.0.0.2:51 1.1.1.1:443 users:((\"firefox\",pid=42,fd=9))\n\t cubic bytes_sent:100 bytes_acked:90 bytes_received:5000 segs\n0 0 10.0.0.2:52 1.1.1.1:443\n\t cubic bytes_sent:7 bytes_received:7\n";
        let n = parse_ss(out);
        assert_eq!((n.len(), n[0].pid, n[0].rx, n[0].tx), (1, 42, 5000, 100));
    }

    #[test]
    fn finds_services_the_user_switched_on() {
        let dir = std::env::temp_dir().join(format!("whyslow-units-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("default.target.wants")).unwrap();
        for file in ["written-but-off.service", "default.target.wants/syncthing.service", "default.target.wants/some.timer"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let units = user_units(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(units.iter().map(|u| (u.name.as_str(), u.source.as_str())).collect::<Vec<_>>(), [("syncthing", "syncthing.service")]);
    }

    #[test]
    fn respects_autostart_rules() {
        let entry = "[Desktop Entry]\nName=Slack\nExec=slack\n[Desktop Action x]\nHidden=true\n";
        assert_eq!(desktop_entry(entry, "GNOME").as_deref(), Some("Slack"));
        assert_eq!(desktop_entry("[Desktop Entry]\nName=A\nHidden=true\n", "GNOME"), None);
        assert_eq!(desktop_entry("[Desktop Entry]\nName=A\nNoDisplay=true\n", "GNOME"), None);
        assert_eq!(desktop_entry("[Desktop Entry]\nName=A\nOnlyShowIn=KDE;\n", "ubuntu:GNOME"), None);
        assert_eq!(desktop_entry("[Desktop Entry]\nName=A\nOnlyShowIn=GNOME;\n", "ubuntu:GNOME").as_deref(), Some("A"));
    }
}
