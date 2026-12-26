//! Windows: sysinfo for processes, the registry for startup apps, one Win32 call for power.

use super::{Counters, Facts, NetRaw, Raw, home_dir, run};
use crate::apps;
use crate::snapshot::*;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;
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

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

pub(crate) fn facts() -> Facts {
    Facts {
        power: power(),
        startup: startup(),
        gaps: vec![
            "Windows does not report thermal throttling or swap traffic without admin rights.".into(),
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

fn startup() -> Vec<StartupItem> {
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
    let mut items = vec![];
    for (hive, mine) in [("HKCU", true), ("HKLM", false)] {
        let key = format!(r"{hive}\{RUN}");
        let approved = run("reg", &["query", &format!(r"{hive}\{APPROVED}\Run")]).unwrap_or_default();
        let off: Vec<String> = values(&approved).into_iter().filter(|(_, v)| disabled(v)).map(|(n, _)| n).collect();
        for (name, _) in values(&run("reg", &["query", &key]).unwrap_or_default()) {
            if !off.contains(&name) {
                items.push(StartupItem { name, kind: StartupKind::Registry, source: key.clone(), mine });
            }
        }
    }
    let folder = home_dir().map(|h| h.join(r"AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup"));
    for path in folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if !name.eq_ignore_ascii_case("desktop") {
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
    Counters { disk_io: HashMap::new(), ..Default::default() }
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

pub(crate) fn device_name(name: &OsStr, _: &Path) -> String {
    name.to_string_lossy().into_owned()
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
