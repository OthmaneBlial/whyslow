//! macOS: small system tools for global state, `ps` for every process (it may read root's too),
//! and `proc_pid_rusage` for the memory number Activity Monitor shows.

use super::{Counters, Facts, NetRaw, Raw, home_dir, run};
use crate::apps;
use crate::snapshot::*;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sysinfo::System;

pub(crate) fn facts() -> Facts {
    std::thread::scope(|s| {
        let thermal = s.spawn(|| run("/usr/bin/notifyutil", &["-g", "com.apple.system.thermalpressurelevel"]));
        let settings = s.spawn(|| run("/usr/bin/pmset", &["-g"]));
        let battery = s.spawn(|| run("/usr/bin/pmset", &["-g", "batt"]));
        let vm = s.spawn(|| run("/usr/bin/vm_stat", &[]));
        let startup = s.spawn(startup);
        let pressure = run("/usr/sbin/sysctl", &["-n", "kern.memorystatus_vm_pressure_level"]);

        let level = thermal.join().ok().flatten().and_then(|t| t.split_whitespace().last()?.parse().ok());
        let battery = battery.join().ok().flatten().map(|b| parse_battery(&b)).unwrap_or_default();
        let settings = settings.join().ok().flatten().unwrap_or_default();
        let setting = |key: &str| settings.lines().find_map(|l| l.trim().strip_prefix(key)?.split_whitespace().next().map(str::to_string));
        let saver = setting("lowpowermode").map(|v| v == "1").or_else(|| setting("powermode").map(|v| v == "1"));
        let mut gaps = vec![];
        if level.is_none() {
            gaps.push("macOS did not report a thermal state.".into());
        }
        Facts {
            thermal: Thermal { level, ..Default::default() },
            power: Power { saver, profile: saver.filter(|s| *s).map(|_| "Low Power Mode".into()), ..battery },
            pressure: pressure.and_then(|p| match p.trim() {
                "1" => Some(Pressure::Normal),
                "2" => Some(Pressure::Warn),
                "4" => Some(Pressure::Critical),
                _ => None,
            }),
            compressed: vm.join().ok().flatten().and_then(|v| vm_stat(&v, "Pages occupied by compressor")),
            startup: startup.join().unwrap_or_default(),
            gaps,
            ..Default::default()
        }
    })
}

fn parse_battery(text: &str) -> Power {
    let battery: Option<f32> = text.split_whitespace().find_map(|w| w.strip_suffix("%;")?.parse().ok());
    // Desktops have no battery line at all.
    let Some(battery) = battery else { return Power::default() };
    let on_battery = text.contains("Battery Power");
    let draining = !on_battery && text.contains("; discharging");
    Power { on_battery: Some(on_battery), battery: Some(battery), draining: Some(draining), ..Default::default() }
}

fn vm_stat(text: &str, key: &str) -> Option<u64> {
    let page: u64 = text.split("page size of ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let line = text.lines().find(|l| l.trim_matches('"').starts_with(key))?;
    let pages: u64 = line.rsplit(':').next()?.trim().trim_end_matches('.').parse().ok()?;
    Some(pages * page)
}

/// Third-party background jobs that start by themselves: user agents, login items and system daemons.
fn startup() -> Vec<StartupItem> {
    let loaded = run("/bin/launchctl", &["list"]).unwrap_or_default();
    let agents = loaded.lines().skip(1).filter_map(|l| l.split('\t').nth(2)).map(|label| (label.to_string(), true));
    let daemons = std::fs::read_dir("/Library/LaunchDaemons").into_iter().flatten().flatten();
    let daemons = daemons.filter_map(|e| Some((e.file_name().to_str()?.strip_suffix(".plist")?.to_string(), false)));
    let ours = |label: &str| ["com.apple.", "application.", "0x", "[0x"].iter().any(|p| label.starts_with(p));
    let jobs: Vec<(String, bool)> = agents.chain(daemons).filter(|(label, _)| !ours(label)).collect();
    // SAFETY: getuid cannot fail.
    let gui = format!("gui/{}", unsafe { libc::getuid() });
    let agents = home_dir().map(|h| h.join("Library/LaunchAgents"));
    let look = |(label, agent): (String, bool)| {
        let text = run("/bin/launchctl", &["print", &format!("{}/{label}", if agent { &gui } else { "system" })])?;
        starts_by_itself(&text).then(|| StartupItem {
            name: job_name(&text, &label),
            kind: if agent { StartupKind::LaunchAgent } else { StartupKind::LaunchDaemon },
            mine: agent && agents.as_ref().is_some_and(|d| d.join(format!("{label}.plist")).exists()),
            source: label,
        })
    };
    let mut items: Vec<StartupItem> = std::thread::scope(|s| {
        let looks: Vec<_> = jobs.into_iter().map(|job| s.spawn(|| look(job))).collect();
        looks.into_iter().filter_map(|l| l.join().ok()?).collect()
    });
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}

fn job_field<'a>(text: &'a str, name: &str) -> &'a str {
    text.lines().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix(" = ")).unwrap_or("")
}

/// The app a job belongs to. Its label, like "com.example.helper", only if there is nothing better.
fn job_name(text: &str, label: &str) -> String {
    let app = apps::bundle_name(job_field(text, "program")).or_else(|| job_field(text, "parent bundle identifier").rsplit('.').next());
    app.filter(|a| !a.is_empty()).unwrap_or(label).to_string()
}

/// Reads `launchctl print`. Many jobs are only registered, and run when something asks for them.
fn starts_by_itself(text: &str) -> bool {
    let field = |name: &str| job_field(text, name);
    let login_item = field("managed_by") == "com.apple.xpc.ServiceManagement" && field("type") == "Submitted";
    let always = field("properties").split(" | ").any(|p| matches!(p, "runatload" | "keepalive"));
    !field("path").starts_with("/System/") && (login_item || always)
}

pub(crate) fn processes(_: &mut System) -> Vec<Raw> {
    let me = unsafe { libc::getuid() };
    let graphics = std::thread::spawn(|| run("/usr/sbin/ioreg", &["-r", "-l", "-w0", "-c", "IOAccelerator"]));
    let Some(out) = run("/bin/ps", &["-Axo", "pid=,ppid=,uid=,flags=,stat=,etime=,time=,rss=,comm="]) else { return vec![] };
    let graphics = graphics.join().ok().flatten().map(|t| gpu_time(&t)).unwrap_or_default();
    let mut procs: Vec<Raw> = out.lines().filter_map(|l| parse_ps(l, me)).collect();
    for p in procs.iter_mut().filter(|p| p.mine) {
        if let Some(usage) = rusage(p.pid) {
            p.mem = usage.ri_phys_footprint;
            p.read = usage.ri_diskio_bytesread;
            p.written = usage.ri_diskio_byteswritten;
        }
    }
    for p in &mut procs {
        p.gpu_ns = graphics.get(&p.pid).copied().unwrap_or(0);
    }
    name_scripts(&mut procs);
    find_owners(&mut procs);
    procs
}

/// Mail, App Store and many others show web pages with the same helpers as Safari.
fn find_owners(procs: &mut [Raw]) {
    type Responsible = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
    // This function isn't documented, so whyslow must run without it too.
    // SAFETY: the name is a valid C string, and the function takes and returns a pid.
    let responsible: Option<Responsible> =
        unsafe { std::mem::transmute(libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr())) };
    let Some(responsible) = responsible else { return };
    let programs: HashMap<u32, String> = procs.iter().map(|p| (p.pid, p.exe.clone())).collect();
    for p in procs.iter_mut().filter(|p| p.name.starts_with("com.apple.WebKit.")) {
        // SAFETY: it only reads, and returns an error for a pid that is gone.
        let owner = unsafe { responsible(p.pid as libc::pid_t) };
        p.owner = u32::try_from(owner).ok().filter(|o| *o != p.pid).and_then(|o| programs.get(&o).cloned());
        // macOS doesn't tell for other users. The update service is one, and must not count as this user's Safari.
        if p.owner.is_none() && !p.mine {
            p.owner = Some("web pages of another user".into());
        }
    }
}

/// Nanoseconds of graphics work per process, from the driver's list of its clients.
fn gpu_time(ioreg: &str) -> HashMap<u32, u64> {
    let mut times = HashMap::new();
    for client in ioreg.split("+-o ") {
        let pid = client.split_once("\"IOUserClientCreator\" = \"pid ").and_then(|(_, rest)| rest.split_once(',')?.0.parse().ok());
        let Some(pid) = pid else { continue };
        let used = client.split("\"accumulatedGPUTime\"=").skip(1);
        *times.entry(pid).or_default() +=
            used.filter_map(|u| u.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u64>().ok()).sum::<u64>();
    }
    times
}

fn parse_ps(line: &str, me: u32) -> Option<Raw> {
    let mut rest = line;
    let mut next = || {
        rest = rest.trim_start();
        let (word, tail) = rest.split_once(' ')?;
        rest = tail;
        Some(word)
    };
    let pid = next()?.parse().ok()?;
    let ppid = next()?.parse().ok()?;
    let uid: u32 = next()?.parse().ok()?;
    // P_TRANSLATED from sys/proc.h: Rosetta runs this one.
    let translated = u32::from_str_radix(next()?, 16).ok()? & 0x2_0000 != 0;
    let stat = next()?;
    let age_s = clock(next()?)? as u64;
    let cpu_time_s = clock(next()?)?;
    let rss: u64 = next()?.parse().ok()?;
    let exe = rest.trim().to_string();
    let state = match stat.as_bytes().first()? {
        b'Z' => State::Zombie,
        b'U' => State::Blocked,
        b'T' => State::Stopped,
        _ => State::Normal,
    };
    let name = exe.rsplit('/').next()?.to_string();
    Some(Raw { pid, ppid, name, exe, mem: rss * KB, cpu_time_s, translated, age_s, state, mine: uid == me, ..Default::default() })
}

/// "72:34.13", "01:02:03" and "3-01:02:03" in seconds.
fn clock(text: &str) -> Option<f64> {
    let (days, time) = text.split_once('-').map_or((0.0, text), |(d, t)| (d.parse().unwrap_or(0.0), t));
    let secs = time.split(':').try_fold(0.0, |acc, part| part.parse::<f64>().ok().map(|v| acc * 60.0 + v))?;
    Some(days * 86_400.0 + secs)
}

/// `ps` shows "node" for every Node program and "plugin-container" for everything in Firefox.
/// Only those are asked for their arguments, only to name them.
fn name_scripts(procs: &mut [Raw]) {
    let pids: Vec<String> = procs
        .iter()
        .filter(|p| p.mine && (apps::is_interpreter(&p.name) || p.name == "plugin-container"))
        .map(|p| p.pid.to_string())
        .collect();
    if pids.is_empty() {
        return;
    }
    let Some(out) = run("/bin/ps", &["-ww", "-o", "pid=,args=", "-p", &pids.join(",")]) else { return };
    let mut arguments: HashMap<u32, Vec<String>> = out
        .lines()
        .filter_map(|l| {
            let (pid, args) = l.trim_start().split_once(' ')?;
            Some((pid.parse().ok()?, args.split_whitespace().map(str::to_string).collect()))
        })
        .collect();
    for p in procs {
        let Some(args) = arguments.remove(&p.pid) else { continue };
        p.renderer = apps::is_tab(&args);
        p.script = apps::is_interpreter(&p.name).then(|| apps::script_name(&args)).flatten();
    }
}

fn rusage(pid: u32) -> Option<libc::rusage_info_v2> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    // SAFETY: the flavor matches the struct we pass, and every field is a plain integer.
    let ok = unsafe { libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, info.as_mut_ptr().cast()) };
    (ok == 0).then(|| unsafe { info.assume_init() })
}

pub(crate) fn counters() -> Counters {
    // Process numbers are handed out one after the other, so our own newest child tells how many there were.
    let child = Command::new("/usr/bin/vm_stat").stdin(Stdio::null()).stdout(Stdio::piped()).spawn().ok();
    let spawned = child.as_ref().map(|c| c.id() as u64);
    let vm = child.and_then(|c| Some(String::from_utf8_lossy(&c.wait_with_output().ok()?.stdout).into_owned())).unwrap_or_default();
    Counters { spawned, swap_in: vm_stat(&vm, "Swapins"), swap_out: vm_stat(&vm, "Swapouts"), ..Default::default() }
}

pub(crate) fn net_counters() -> Option<Vec<NetRaw>> {
    None
}

pub(crate) fn net_probe() -> Option<(Vec<NetRaw>, Vec<NetRaw>, f64)> {
    let look = || run("/usr/bin/nettop", &["-P", "-L", "1", "-x", "-J", "bytes_in,bytes_out"]).map(|o| parse_nettop(&o));
    let start = Instant::now();
    let before = look()?;
    std::thread::sleep(Duration::from_millis(400));
    let after = look()?;
    Some((before, after, start.elapsed().as_secs_f64()))
}

/// Lines look like `Google Chrome H.71461,23446566,1908615,`.
fn parse_nettop(out: &str) -> Vec<NetRaw> {
    out.lines()
        .filter_map(|l| {
            let mut cols = l.split(',');
            let (name, pid) = cols.next()?.rsplit_once('.')?;
            Some(NetRaw { pid: pid.parse().ok()?, name: name.into(), rx: cols.next()?.parse().ok()?, tx: cols.next()?.parse().ok()? })
        })
        .collect()
}

pub(crate) use super::listed_drives as drives;

pub(crate) fn ignore_mount(mount: &Path) -> bool {
    // APFS shows one disk as many volumes that share the same free space.
    mount == Path::new("/") || !mount.starts_with("/Volumes")
}

pub(crate) fn device_name(name: &OsStr, _: &Path) -> String {
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_demand_jobs_are_not_startup_items() {
        let job = |path: &str, kind: &str, more: &str| format!("gui/501/x = {{\n\tpath = {path}\n\ttype = {kind}\n{more}\n}}\n");
        assert!(starts_by_itself(&job(
            "/Library/LaunchAgents/x.plist",
            "LaunchAgent",
            "\tproperties = keepalive | runatload | inferred program"
        )));
        assert_eq!(job_name("\tprogram = /Applications/One.app/Contents/Two.app/x\n", "a.b.c"), "One");
        assert_eq!(job_name("\tparent bundle identifier = com.example.Drive\n", "a.b.c"), "Drive");
        assert_eq!(job_name("\tprogram = /opt/homebrew/bin/node\n", "a.b.c"), "a.b.c");
        assert!(starts_by_itself(&job("(submitted by smd.342)", "Submitted", "\tmanaged_by = com.apple.xpc.ServiceManagement")));
        assert!(!starts_by_itself(&job("/Library/LaunchDaemons/x.plist", "LaunchDaemon", "\tproperties = managed LWCR | has LWCR")));
        assert!(!starts_by_itself(&job("/System/Library/LaunchAgents/x.plist", "LaunchAgent", "\tproperties = runatload")));
    }

    #[test]
    fn reads_ps_lines() {
        let line = "  415     1    88  34004 Ss   05-07:12:09 256:28.17  85056 /System/Library/PrivateFrameworks/SkyLight.framework/Resources/Window Server";
        let p = parse_ps(line, 501).unwrap();
        assert_eq!((p.pid, p.ppid, p.mine, p.mem), (415, 1, false, 85056 * KB));
        assert!(p.translated && !parse_ps(&line.replace(" 34004 ", "  4004 "), 501).unwrap().translated);
        assert_eq!(p.name, "Window Server");
        assert_eq!(p.age_s, 5 * 86_400 + 7 * 3600 + 12 * 60 + 9);
        assert!((p.cpu_time_s - 15_388.17).abs() < 0.001);
    }

    #[test]
    fn adds_up_graphics_time() {
        let client = |pid: u32, usage: &str| {
            format!(
                "  +-o AGXDeviceUserClient  <class x>\n    {{\n      \"AppUsage\" = ({usage})\n      \"IOUserClientCreator\" = \"pid {pid}, Some App\"\n    }}\n"
            )
        };
        let two = r#"{"API"="Metal","lastSubmittedTime"=9,"accumulatedGPUTime"=500},{"API"="Metal","accumulatedGPUTime"=42}"#;
        let text = format!("+-o AGXAccelerator <x>\n{}{}{}", client(7, two), client(8, ""), client(7, r#"{"accumulatedGPUTime"=8}"#));
        assert_eq!(gpu_time(&text), HashMap::from([(7, 550), (8, 0)]));
    }

    #[test]
    fn reads_vm_stat_and_battery() {
        let vm =
            "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:   10.\nSwapins:     198749.\nSwapouts:    391050.\n";
        assert_eq!(vm_stat(vm, "Swapins"), Some(198_749 * 16384));
        let batt = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t17%; discharging; 1:02 remaining present: true";
        let state = |text: &str| {
            let p = parse_battery(text);
            (p.on_battery, p.battery, p.draining)
        };
        assert_eq!(state(batt), (Some(true), Some(17.0), Some(false)));
        assert_eq!(state(&batt.replace("Battery Power", "AC Power")), (Some(false), Some(17.0), Some(true)));
        assert_eq!(state("Now drawing from 'AC Power'\n"), (None, None, None));
    }

    #[test]
    fn reads_nettop() {
        let n = parse_nettop(",bytes_in,bytes_out,\nGoogle Chrome H.71461,23446566,1908615,\n");
        assert_eq!((n.len(), n[0].pid, n[0].rx), (1, 71461, 23_446_566));
    }
}
