//! Windows: sysinfo for processes, the registry for startup apps, performance counters for the rest.

use super::{Counters, Facts, NetRaw, Raw, home_dir, run};
use crate::apps;
use crate::snapshot::*;
use std::ffi::OsStr;
use std::path::Path;
use std::sync::OnceLock;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[repr(C)]
#[derive(Default)]
struct SystemPowerStatus {
    ac_line: u8,
    battery_flag: u8,
    battery_percent: u8,
    saver: u8,
    life_time: u32,
    full_life_time: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetRawCounterValue(counter: isize, kind: *mut u32, value: *mut RawCounter) -> u32;
}

#[repr(C)]
#[derive(Default)]
struct RawCounter {
    status: u32,
    time: [u32; 2],
    first: i64,
    second: i64,
    count: u32,
}

/// Performance counters, which need no admin rights. All but the last only ever grow.
#[derive(Default)]
struct Performance {
    pages_out: Option<u64>,
    /// Milliseconds the system disk was busy, bytes read, bytes written.
    disk: Option<[u64; 3]>,
    /// Highest processor speed the firmware allows right now, in percent.
    limit: Option<f32>,
}

fn performance() -> Performance {
    static QUERY: OnceLock<(isize, [isize; 5])> = OnceLock::new();
    let (query, counters) = QUERY.get_or_init(|| {
        let disk = format!(r"\LogicalDisk({})", system_drive());
        let paths = [
            r"\Memory\Pages Output/sec".to_string(),
            format!(r"{disk}\% Idle Time"),
            format!(r"{disk}\Disk Read Bytes/sec"),
            format!(r"{disk}\Disk Write Bytes/sec"),
            r"\Processor Information(_Total)\% Performance Limit".to_string(),
        ];
        let mut query = 0;
        // SAFETY: the paths end with a zero, and every pointer outlives its call. A failed call leaves a zero handle.
        unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut query);
            let counters = paths.map(|path| {
                let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
                let mut counter = 0;
                PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter);
                counter
            });
            (query, counters)
        }
    });
    // SAFETY: Windows checks the handles, and `RawCounter` has the layout it documents.
    if unsafe { PdhCollectQueryData(*query) } != 0 {
        return Performance::default();
    }
    let [pages, idle, read, written, limit] = counters.map(|counter| {
        let mut raw = RawCounter::default();
        let known = counter != 0 && unsafe { PdhGetRawCounterValue(counter, std::ptr::null_mut(), &mut raw) } == 0 && raw.status <= 1;
        known.then_some(raw)
    });
    let total = |c: Option<RawCounter>| c.map(|c| c.first.max(0) as u64);
    // Idle time comes with the time it was measured at, both in units of 100 nanoseconds.
    let busy = idle.map(|c| c.second.saturating_sub(c.first).max(0) as u64 / 10_000);
    Performance {
        pages_out: total(pages).map(|p| p * 4096),
        disk: busy.map(|b| [b, total(read).unwrap_or(0), total(written).unwrap_or(0)]),
        limit: total(limit).filter(|l| (1..=100).contains(l)).map(|l| l as f32),
    }
}

/// "C:"
fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

pub(crate) fn facts() -> Facts {
    Facts {
        clock_cap: performance().limit,
        power: power(),
        startup: startup(),
        gaps: vec![
            "Windows does not report temperatures without admin rights.".into(),
            "Windows only reports network use for the whole machine, not per app.".into(),
        ],
        ..Default::default()
    }
}

fn power() -> Power {
    let mut status = SystemPowerStatus::default();
    // SAFETY: `status` has the exact layout Win32 documents and outlives the call.
    let known = unsafe { GetSystemPowerStatus(&mut status) } != 0;
    let has_battery = known && status.battery_flag & 128 == 0 && status.battery_percent <= 100;
    let scheme = run("powercfg", &["/getactivescheme"]).unwrap_or_default().to_lowercase();
    let profile = if known && status.saver == 1 {
        Some("Battery saver".to_string())
    } else if scheme.contains(POWER_SAVER) {
        Some("Power saver plan".to_string())
    } else {
        None
    };
    Power {
        on_battery: has_battery.then_some(status.ac_line == 0),
        battery: has_battery.then_some(status.battery_percent as f32),
        saver: (known || scheme.contains(BALANCED)).then_some(profile.is_some()),
        profile,
        draining: None,
    }
}

/// Where Task Manager remembers which startup apps are turned off.
pub(crate) const STARTUP_APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

pub(crate) fn startup() -> Vec<StartupItem> {
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let turned_off = |key: String| -> Vec<String> {
        let approved = run("reg", &["query", &key]).unwrap_or_default();
        values(&approved).into_iter().filter(|(_, v)| disabled(v)).map(|(n, _)| n).collect()
    };
    let mut items = vec![];
    for (hive, mine) in [("HKCU", true), ("HKLM", false)] {
        let key = format!(r"{hive}\{RUN}");
        let off = turned_off(format!(r"{hive}\{STARTUP_APPROVED}\Run"));
        for (name, _) in values(&run("reg", &["query", &key]).unwrap_or_default()) {
            if !off.contains(&name) {
                items.push(StartupItem { name, kind: StartupKind::Registry, source: key.clone(), mine });
            }
        }
    }
    let folder = home_dir().map(|h| h.join(r"AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup"));
    let off = turned_off(format!(r"HKCU\{STARTUP_APPROVED}\StartupFolder"));
    for path in folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !name.eq_ignore_ascii_case("desktop") && !off.contains(&file) {
            items.push(StartupItem { name, kind: StartupKind::StartupFolder, source: path.display().to_string(), mine: true });
        }
    }
    items
}

/// `reg query` prints "    Name    REG_SZ    value", four spaces between columns.
fn values(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let mut cols = l.strip_prefix("    ")?.split("    ");
            let name = cols.next()?.to_string();
            cols.next()?.starts_with("REG_").then(|| (name, cols.next().unwrap_or("").to_string()))
        })
        .collect()
}

/// Task Manager stores an odd first byte (03) for startup apps the user turned off.
fn disabled(value: &str) -> bool {
    u8::from_str_radix(value.get(..2).unwrap_or(""), 16).is_ok_and(|b| b % 2 == 1)
}

pub(crate) fn processes(sys: &mut System) -> Vec<Raw> {
    let what = ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_user(UpdateKind::OnlyIfNotSet)
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .without_tasks();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
    let me = sysinfo::get_current_pid().ok().and_then(|pid| sys.process(pid)?.user_id().cloned());
    sys.processes()
        .values()
        // Pid 0 is "System Idle Process": its CPU time is the time nothing ran.
        .filter(|p| p.pid().as_u32() != 0)
        .map(|p| {
            let name = p.name().to_string_lossy().into_owned();
            let cmd: Vec<String> = p.cmd().iter().map(|a| a.to_string_lossy().into_owned()).collect();
            let disk = p.disk_usage();
            Raw {
                pid: p.pid().as_u32(),
                ppid: p.parent().map_or(0, |p| p.as_u32()),
                exe: p.exe().map(|e| e.display().to_string()).unwrap_or_default(),
                script: apps::is_interpreter(&name).then(|| apps::script_name(&cmd)).flatten(),
                renderer: cmd.iter().any(|a| a == "--type=renderer"),
                name,
                // The working set repeats shared pages in every helper; private bytes do not.
                mem: p.memory().min(p.virtual_memory()),
                shared: 0,
                cpu_time_s: p.accumulated_cpu_time() as f64 / 1000.0,
                age_s: p.run_time(),
                read: disk.total_read_bytes,
                written: disk.total_written_bytes,
                gpu_ns: 0,
                translated: false,
                state: State::Normal,
                mine: me.is_some() && p.user_id() == me.as_ref(),
            }
        })
        .collect()
}

pub(crate) fn counters() -> Counters {
    let now = performance();
    // The counter for pages coming in also counts programs being started, so only the way out is used.
    Counters { swap_out: now.pages_out, disk_io: now.disk.map(|d| (system_drive(), d)).into_iter().collect(), ..Default::default() }
}

pub(crate) fn net_counters() -> Option<Vec<NetRaw>> {
    None
}

pub(crate) fn net_probe() -> Option<(Vec<NetRaw>, Vec<NetRaw>, f64)> {
    None
}

pub(crate) fn ignore_mount(_: &Path) -> bool {
    false
}

/// "C:\\" is "C:" in the performance counters.
pub(crate) fn device_name(_: &OsStr, mount: &Path) -> String {
    mount.display().to_string().trim_end_matches('\\').to_string()
}

pub(crate) fn inodes_used(_: &Path) -> Option<f32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_reg_query() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Run\r\n    One Drive    REG_SZ    \"C:\\x.exe\" /b\r\n    Steam    REG_BINARY    030000AA\r\n";
        let v = values(out);
        assert_eq!(v[0].0, "One Drive");
        assert!(disabled(&v[1].1) && !disabled("020000") && !disabled(""));
    }
}
