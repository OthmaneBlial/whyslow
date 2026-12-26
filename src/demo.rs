//! An invented, very tired laptop. `--demo`, the tests, the video and the website all use it,
//! so no screenshot ever shows a real person's computer.

use crate::apps::app_name;
use crate::snapshot::*;

/// A calm 8-core, 16 GB machine with nothing wrong.
pub fn healthy(os: Os) -> Snapshot {
    let mut s = Snapshot {
        schema: SCHEMA,
        taken_at: 1_767_000_000,
        os,
        os_name: match os {
            Os::Macos => "macOS 26.1 Tahoe",
            Os::Linux => "Linux (Ubuntu 26.04)",
            Os::Windows => "Windows 11 Pro",
        }
        .into(),
        cpu_brand: if os == Os::Macos { "Apple M2" } else { "AMD Ryzen 7 7840U" }.into(),
        uptime_s: 3 * 86_400,
        window_s: 1.0,
        cpu: Cpu { cores: vec![9.0, 7.0, 5.0, 4.0, 3.0, 2.0, 1.0, 1.0], total: 4.0, load: Some([1.2, 1.4, 1.3]), ..Default::default() },
        memory: Memory {
            total: 16 * GB,
            available: 9 * GB,
            swap_total: 4 * GB,
            swap_in: Some(0.0),
            swap_out: Some(0.0),
            ..Default::default()
        },
        disks: vec![Disk {
            mount: if os == Os::Windows { r"C:\" } else { "/" }.into(),
            fs: "apfs".into(),
            total: 494_000_000_000,
            free: 260_000_000_000,
            spinning: Some(false),
            system: true,
            ..Default::default()
        }],
        power: Power { on_battery: Some(false), battery: Some(100.0), saver: Some(false), ..Default::default() },
        ..Default::default()
    };
    add(&mut s, "launchd", "/sbin/launchd", 20, 0.0);
    s.processes[0].mine = false;
    add(&mut s, "zsh", "/bin/zsh", 8, 0.0);
    s
}

/// Adds one process of the current user and returns it for further changes.
pub fn add<'a>(s: &'a mut Snapshot, name: &str, exe: &str, mem_mb: u64, cpu: f32) -> &'a mut Proc {
    let pid = if s.processes.is_empty() { 1 } else { 400 + s.processes.len() as u32 };
    s.processes.push(Proc {
        pid,
        ppid: 1,
        name: name.into(),
        exe: exe.into(),
        app: app_name(name, exe, None),
        mem: mem_mb * MB,
        cpu,
        age_s: 300,
        mine: true,
        ..Default::default()
    });
    s.processes.last_mut().expect("just pushed")
}

/// An app with one main process and `pages` page processes that share `mem_mb`.
pub fn add_app(s: &mut Snapshot, bundle: &str, mem_mb: u64, pages: u64, cpu: f32) {
    let base = format!("/Applications/{bundle}.app/Contents");
    let main = if pages == 0 { mem_mb } else { mem_mb / 8 };
    add(s, bundle, &format!("{base}/MacOS/{bundle}"), main, cpu * 0.4);
    let mut left = mem_mb - main;
    for i in 0..pages {
        // A few heavy tabs and a long tail, like in real life.
        let mem = if i + 1 == pages { left } else { (left / (pages - i)).max(1) * (if i % 6 == 0 { 9 } else { 5 }) / 6 };
        left = left.saturating_sub(mem);
        let helper = format!("{bundle} Helper (Renderer)");
        add(s, &helper, &format!("{base}/Frameworks/{helper}.app/Contents/MacOS/{helper}"), mem, cpu * 0.6 / pages as f32);
    }
}

/// The laptop from the README: 47 tabs, a forgotten Docker, and a full disk.
pub fn tired() -> Snapshot {
    let mut s = healthy(Os::Macos);
    s.uptime_s = 23 * 86_400;
    s.cpu =
        Cpu { cores: vec![91.0, 88.0, 74.0, 69.0, 55.0, 48.0, 37.0, 31.0], total: 61.6, load: Some([9.8, 8.1, 6.4]), ..Default::default() };
    s.memory = Memory {
        total: 16 * GB,
        available: 700 * MB,
        swap_total: 4 * GB,
        swap_used: 3 * GB + 100 * MB,
        swap_in: Some(38e6),
        swap_out: Some(23e6),
        zram: false,
        compressed: Some(3 * GB + 400 * MB),
        pressure: Some(Pressure::Warn),
        stalled: None,
    };
    s.disks[0].free = 28_400_000_000;
    s.disks[0].read = 48e6;
    s.disks[0].write = 31e6;
    s.thermal.level = Some(1);
    add_app(&mut s, "Google Chrome", 6349, 47, 92.0);
    let docker = "/Applications/Docker.app/Contents/MacOS";
    add(&mut s, "com.docker.backend", &format!("{docker}/com.docker.backend"), 210, 8.0);
    add(&mut s, "com.docker.virtualization", &format!("{docker}/com.docker.virtualization"), 2964, 203.0).age_s = 86_400;
    add_app(&mut s, "Slack", 940, 4, 11.0);
    add_app(&mut s, "Visual Studio Code", 1130, 5, 24.0);
    add_app(&mut s, "Discord", 610, 3, 9.0);
    add_app(&mut s, "Notion", 520, 3, 4.0);
    add_app(&mut s, "Spotify", 430, 2, 6.0);
    add(&mut s, "rust-analyzer", "/Users/demo/.cargo/bin/rust-analyzer", 1290, 21.0);
    add(&mut s, "mds_stores", "/System/Library/Frameworks/CoreServices.framework/mds_stores", 190, 46.0).mine = false;
    add(&mut s, "WindowServer", "/System/Library/PrivateFrameworks/SkyLight.framework/WindowServer", 240, 31.0).mine = false;
    let helpers = "GoogleUpdater,Dropbox,Docker,Spotify,Steam,Zoom,Teams,OneDrive,Creative Cloud,Logi Options,Adobe Updater,Grammarly,Discord,Slack,Notion,Figma Agent,Backblaze,Karabiner,Printer Helper";
    s.startup = helpers
        .split(',')
        .enumerate()
        .map(|(i, name)| StartupItem {
            name: name.into(),
            kind: StartupKind::LaunchAgent,
            source: format!("/Users/demo/Library/LaunchAgents/{}.plist", name.replace(' ', "")),
            mine: i % 3 != 0,
        })
        .collect();
    let cache = |id: &str, path: &str, gb: f64| Cache {
        id: id.into(),
        path: format!("/Users/demo/{path}"),
        bytes: (gb * 1e9) as u64,
        partial: false,
    };
    s.caches = vec![
        cache("xcode-derived-data", "Library/Developer/Xcode/DerivedData", 18.4),
        cache("npm", ".npm/_cacache", 3.2),
        cache("homebrew-mac", "Library/Caches/Homebrew", 2.1),
    ];
    s
}

/// The same laptop after the fixes for these causes.
pub fn after(fixed: &[&str]) -> Snapshot {
    let mut s = tired();
    s.taken_at += 60;
    let quit = |s: &mut Snapshot, app: &str, from_swap: u64| {
        let (mem, cpu) = s.processes.iter().filter(|p| p.app == app).fold((0, 0.0), |(m, c), p| (m + p.mem, c + p.cpu));
        s.processes.retain(|p| p.app != app);
        // Part of an app's memory was in swap, so quitting it empties both.
        s.memory.swap_used -= from_swap;
        s.memory.available += mem - from_swap;
        let share = cpu / s.cores() as f32;
        let left = (s.cpu.total - share) / s.cpu.total;
        s.cpu.total -= share;
        s.cpu.cores.iter_mut().for_each(|c| *c *= left);
    };
    if fixed.contains(&"swap-thrash") {
        quit(&mut s, "Chrome", 2700 * MB);
        (s.memory.swap_in, s.memory.swap_out) = (Some(0.0), Some(0.0));
        s.memory.pressure = Some(Pressure::Normal);
        (s.disks[0].read, s.disks[0].write) = (2e6, 1e6);
        s.thermal.level = Some(0);
    }
    if fixed.contains(&"vm-overhead") {
        quit(&mut s, "Docker", 0);
    }
    if fixed.contains(&"electron-pile") {
        quit(&mut s, "VS Code", 0);
    }
    if fixed.contains(&"disk-full") {
        s.disks[0].free += s.caches.iter().map(|c| c.bytes).sum::<u64>();
        s.caches.clear();
    }
    s
}

/// After fixing everything big.
pub fn rested() -> Snapshot {
    after(&["swap-thrash", "vm-overhead", "disk-full"])
}
