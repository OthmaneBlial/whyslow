//! Any other system: only what sysinfo can tell us.

use super::{Counters, Facts, NetRaw, Raw};
use std::ffi::OsStr;
use std::path::Path;
use sysinfo::{ProcessesToUpdate, System};

pub(crate) fn facts() -> Facts {
    Facts { gaps: vec!["whyslow has no dedicated support for this operating system yet.".into()], ..Default::default() }
}

pub(crate) fn processes(sys: &mut System) -> Vec<Raw> {
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| Raw {
            pid: p.pid().as_u32(),
            ppid: p.parent().map_or(0, |p| p.as_u32()),
            name: p.name().to_string_lossy().into_owned(),
            exe: p.exe().map(|e| e.display().to_string()).unwrap_or_default(),
            mem: p.memory(),
            cpu_time_s: p.accumulated_cpu_time() as f64 / 1000.0,
            age_s: p.run_time(),
            ..Default::default()
        })
        .collect()
}

pub(crate) fn counters() -> Counters {
    Counters::default()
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
