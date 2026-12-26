//! Every rule must stay quiet on a healthy machine and speak up on a machine with its problem.

use whyslow::apps::app_name;
use whyslow::config::Config;
use whyslow::demo::{add, add_app, healthy, rested, tired};
use whyslow::fix::Action;
use whyslow::rules::{self, Cause, Severity, diagnose};
use whyslow::snapshot::*;

type Break = fn(&mut Snapshot);

/// Rule id, operating system, and what breaks the healthy machine.
const CASES: &[(&str, Os, Break)] = &[
    ("swap-thrash", Os::Macos, |s| {
        s.memory.available = GB;
        s.memory.swap_used = 3 * GB;
        s.memory.swap_in = Some(30e6);
        s.memory.swap_out = Some(12e6);
        add_app(s, "Google Chrome", 6000, 12, 10.0);
    }),
    ("swap-thrash", Os::Windows, |s| {
        s.memory.available = GB;
        (s.memory.swap_in, s.memory.swap_out) = (None, Some(30e6));
    }),
    ("memory-full", Os::Linux, |s| s.memory.available = GB),
    ("memory-full", Os::Linux, |s| {
        s.memory.zram = true;
        s.memory.available = 2 * GB;
        s.memory.swap_used = 7 * GB;
        s.memory.swap_in = Some(900e6);
        s.memory.stalled = Some(22.0);
    }),
    ("memory-hog", Os::Linux, |s| {
        add(s, "blender", "/opt/blender/blender", 7000, 5.0);
    }),
    ("swap-parked", Os::Macos, |s| s.memory.swap_used = 7 * GB),
    ("leak-suspect", Os::Linux, |s| {
        s.window_s = 5.0;
        add(s, "leaky", "/opt/leaky", 900, 5.0).growth = Some(Growth { bytes: 40 * MB as i64, over_s: 5.0 });
    }),
    ("browser-bloat", Os::Macos, |s| add_app(s, "Google Chrome", 5200, 60, 10.0)),
    ("electron-pile", Os::Macos, |s| ["Slack", "Discord", "Notion", "Figma"].iter().for_each(|a| add_app(s, a, 600, 3, 1.0))),
    ("code-intelligence", Os::Linux, |s| {
        add(s, "rust-analyzer", "/usr/bin/rust-analyzer", 4200, 10.0);
    }),
    ("vm-overhead", Os::Macos, |s| {
        add(s, "com.docker.virtualization", "/Applications/Docker.app/Contents/MacOS/com.docker.virtualization", 2000, 210.0);
    }),
    ("build-running", Os::Linux, |s| (0..6).for_each(|_| add(s, "rustc", "/usr/bin/rustc", 300, 98.0).age_s = 9)),
    ("runaway-process", Os::Linux, |s| {
        let p = add(s, "node", "/usr/bin/node", 200, 99.0);
        (p.age_s, p.cpu_time_s) = (7200, 6900.0);
    }),
    ("cpu-hog", Os::Linux, |s| {
        s.cpu.total = 55.0;
        add(s, "ffmpeg", "/usr/bin/ffmpeg", 400, 420.0);
    }),
    ("cpu-saturated", Os::Windows, |s| {
        s.cpu.total = 97.0;
        for name in ["game.exe", "obs64.exe", "encoder.exe", "discord.exe"] {
            add(s, name, r"C:\Apps\x.exe", 300, 190.0);
        }
    }),
    ("single-core-limit", Os::Linux, |s| {
        s.cpu.total = 13.0;
        add(s, "gimp", "/usr/bin/gimp", 400, 99.0).cpu_time_s = 200.0;
    }),
    ("load-high", Os::Linux, |s| s.cpu.load = Some([31.0, 20.0, 9.0])),
    ("compositor-busy", Os::Macos, |s| {
        add(s, "WindowServer", "/System/Library/WindowServer", 300, 120.0).mine = false;
    }),
    ("gpu-busy", Os::Linux, |s| s.gpu = Some(97.0)),
    ("gpu-busy", Os::Macos, |s| {
        s.gpu = Some(99.0);
        add(s, "ollama", "/Applications/Ollama.app/Contents/Resources/ollama", 900, 20.0).gpu = 93.0;
    }),
    ("process-storm", Os::Linux, |s| {
        s.spawned = Some(310.0);
        let parent = add(s, "bash", "/bin/bash", 5, 20.0).pid;
        for _ in 0..3 {
            let child = add(s, "date", "/bin/date", 1, 0.0);
            (child.ppid, child.age_s) = (parent, 0);
        }
    }),
    ("intel-app", Os::Macos, |s| {
        add(s, "Oldie", "/Applications/Oldie.app/Contents/MacOS/Oldie", 300, 45.0).translated = true;
    }),
    ("log-flood", Os::Linux, |s| {
        add(s, "systemd-journal", "/usr/lib/systemd/systemd-journald", 90, 85.0).mine = false;
    }),
    ("weak-charger", Os::Linux, |s| (s.power.battery, s.power.draining) = (Some(43.0), Some(true))),
    ("weak-wifi", Os::Linux, |s| s.network.wifi_dbm = Some(-84.0)),
    ("indexer-running", Os::Macos, |s| {
        add(s, "mds_stores", "/System/Library/mds_stores", 200, 130.0).mine = false;
    }),
    ("antivirus-scan", Os::Windows, |s| {
        add(s, "MsMpEng.exe", r"C:\ProgramData\MsMpEng.exe", 300, 160.0).mine = false;
    }),
    ("backup-running", Os::Linux, |s| add(s, "restic", "/usr/bin/restic", 200, 30.0).read = 90e6),
    ("cloud-sync", Os::Macos, |s| add_app(s, "Dropbox", 500, 0, 240.0)),
    ("photo-analysis", Os::Macos, |s| {
        add(s, "photoanalysisd", "/System/Library/photoanalysisd", 300, 95.0);
    }),
    ("software-update", Os::Linux, |s| {
        add(s, "unattended-upgr", "/usr/bin/python3", 200, 99.0).mine = false;
    }),
    ("disk-full", Os::Macos, |s| s.disks[0].free = 20_000_000_000),
    ("disk-busy", Os::Linux, |s| s.cpu.iowait = Some(35.0)),
    ("spinning-disk", Os::Windows, |s| s.disks[0].spinning = Some(true)),
    ("inodes-full", Os::Linux, |s| s.disks[0].inodes_used = Some(99.5)),
    ("stuck-io", Os::Linux, |s| (0..4).for_each(|_| add(s, "cp", "/bin/cp", 1, 0.0).state = State::Blocked)),
    ("stuck-io", Os::Linux, |s| s.disks.push(Disk { mount: "/mnt/nas".into(), fs: "nfs4".into(), silent: true, ..Default::default() })),
    ("thermal-throttle", Os::Macos, |s| s.thermal.level = Some(2)),
    ("container-limits", Os::Linux, |s| {
        s.container = Some(Container { cpu_limit: Some(0.5), throttled: Some(80.0), ..Default::default() });
    }),
    ("cpu-capped", Os::Linux, |s| s.cpu.clock_cap = Some(22.0)),
    ("power-saver", Os::Linux, |s| s.power.saver = Some(true)),
    ("low-battery", Os::Macos, |s| (s.power.on_battery, s.power.battery) = (Some(true), Some(6.0))),
    ("network-hog", Os::Linux, |s| {
        s.network.tx = 9e6;
        let pid = add(s, "qbittorrent", "/usr/bin/qbittorrent", 200, 5.0).pid;
        s.network.procs = vec![NetProc { pid, name: "qbittorrent".into(), rx: 0.0, tx: 8.8e6 }];
    }),
    ("startup-bloat", Os::Macos, |s| s.startup = vec![StartupItem { mine: true, ..Default::default() }; 18]),
    ("zombies", Os::Linux, |s| (0..30).for_each(|_| add(s, "defunct", "", 0, 0.0).state = State::Zombie)),
    ("long-uptime", Os::Linux, |s| s.uptime_s = 40 * 86_400),
];

fn run(s: &Snapshot) -> Vec<Cause> {
    diagnose(s, &Config::default())
}

fn ids(causes: &[Cause]) -> Vec<&str> {
    causes.iter().map(|c| c.id).collect()
}

#[test]
fn healthy_machines_get_no_complaints() {
    for os in [Os::Macos, Os::Linux, Os::Windows] {
        assert_eq!(ids(&run(&healthy(os))), Vec::<&str>::new(), "{os:?}");
    }
}

#[test]
fn windows_writing_out_pages_is_fine_with_memory_to_spare() {
    let mut s = healthy(Os::Windows);
    (s.memory.swap_in, s.memory.swap_out) = (None, Some(30e6));
    assert_eq!(ids(&run(&s)), Vec::<&str>::new());
}

#[test]
fn one_busy_second_is_no_single_core_limit() {
    let mut s = healthy(Os::Linux);
    add(&mut s, "gimp", "/usr/bin/gimp", 400, 99.0).cpu_time_s = 9.0;
    assert_eq!(ids(&run(&s)), Vec::<&str>::new());
}

/// The whole text of one cause, for checks on the wording.
fn text(s: &Snapshot, id: &str) -> String {
    let causes = run(s);
    let cause = causes.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id} in {:?}", ids(&causes)));
    whyslow::report::cause_block(1, cause, &whyslow::style::Style::plain(200), false).join("\n")
}

#[test]
fn blame_is_fair() {
    // The biggest app is tiny, and nothing says how much is swapped.
    let mut s = healthy(Os::Windows);
    s.memory.available = GB;
    (s.memory.swap_in, s.memory.swap_out) = (None, Some(30e6));
    assert!(text(&s, "swap-thrash").contains("Memory is full and you're swapping 30 MB/s"), "{}", text(&s, "swap-thrash"));

    // Restarting process 1 is not something anyone can do.
    let mut s = healthy(Os::Linux);
    (0..30).for_each(|_| add(&mut s, "defunct", "", 0, 0.0).state = State::Zombie);
    s.processes.iter_mut().for_each(|p| p.ppid = 1);
    assert!(text(&s, "zombies").contains("-> Restart the computer"), "{}", text(&s, "zombies"));
    s.container = Some(Container::default());
    assert!(text(&s, "zombies").contains("-> Restart the container"), "{}", text(&s, "zombies"));

    // A flooded log does not end by itself.
    let mut s = healthy(Os::Linux);
    add(&mut s, "systemd-journal", "/usr/lib/systemd/systemd-journald", 100, 85.0).mine = false;
    assert!(!text(&s, "log-flood").contains("stops by itself"));
}

#[test]
fn one_program_at_its_own_limit_does_not_fill_the_memory() {
    let mut s = healthy(Os::Linux);
    (s.memory.zram, s.memory.swap_used, s.memory.stalled) = (true, GB, Some(56.0));
    assert_eq!(ids(&run(&s)), Vec::<&str>::new());
}

#[test]
fn a_huge_disk_has_room_at_ninety_percent() {
    let mut s = healthy(Os::Linux);
    (s.disks[0].total, s.disks[0].free) = (4_000_000_000_000, 300_000_000_000);
    assert_eq!(ids(&run(&s)), Vec::<&str>::new());
}

#[test]
fn every_rule_finds_its_problem() {
    for (id, os, break_it) in CASES {
        let mut s = healthy(*os);
        break_it(&mut s);
        let causes = run(&s);
        let cause = causes.iter().find(|c| c.id == *id).unwrap_or_else(|| panic!("{id} did not fire, got {:?}", ids(&causes)));
        assert!(!cause.evidence.is_empty(), "{id} has no evidence");
        assert!((40..=99).contains(&cause.confidence), "{id} confidence {}", cause.confidence);
        assert!(!cause.headline.ends_with('.'), "{id}: headlines are joined into a sentence");
        assert_eq!(causes[0].id, *id, "{id} should be the top cause of its own problem, got {:?}", ids(&causes));
    }
}

#[test]
fn every_rule_has_a_case_and_an_explanation() {
    let mut seen = vec![];
    for rule in rules::all() {
        assert!(CASES.iter().any(|(id, ..)| *id == rule.id), "{} has no test case", rule.id);
        assert!(!seen.contains(&rule.id), "duplicate id {}", rule.id);
        seen.push(rule.id);
        for text in [rule.meaning, rule.detects, rule.advice] {
            assert!(text.ends_with('.') || text.ends_with('`') || text.ends_with(')'), "{}: {text}", rule.id);
        }
        for hidden in rule.hides {
            assert!(rules::find(hidden).is_some(), "{} hides unknown rule {hidden}", rule.id);
        }
    }
    assert!(seen.len() >= 20);
}

#[test]
fn the_demo_laptop_has_three_big_problems() {
    let causes = run(&tired());
    assert_eq!(ids(&causes)[..3], ["swap-thrash", "disk-full", "vm-overhead"]);
    assert_eq!(causes[0].severity, Severity::Critical);
    assert!(causes[0].headline.contains("6.2 GB") && causes[0].headline.contains("3.1 GB"), "{}", causes[0].headline);
    let after = run(&rested());
    assert!(after.iter().all(|c| c.severity <= Severity::Medium), "{:?}", ids(&after));
}

#[test]
fn vague_rules_step_aside_for_specific_ones() {
    let mut s = healthy(Os::Macos);
    add_app(&mut s, "Google Chrome", 9000, 60, 10.0);
    let found = run(&s);
    assert_eq!(ids(&found), ["browser-bloat"], "memory-hog repeats the same news");
}

#[test]
fn system_processes_are_never_offered_for_quitting() {
    for (name, exe, app_mine) in [
        ("WindowServer", "/System/Library/PrivateFrameworks/SkyLight.framework/WindowServer", false),
        ("mds_stores", "/System/Library/Frameworks/mds_stores", true),
        ("explorer.exe", r"C:\Windows\explorer.exe", true),
        ("systemd", "/usr/lib/systemd/systemd", true),
        ("coreaudiod", "/usr/sbin/coreaudiod", true),
        ("postgres", "/usr/lib/postgresql/postgres", false),
    ] {
        let mut s = healthy(Os::Linux);
        s.cpu.total = 90.0;
        let p = add(&mut s, name, exe, 12_000, 700.0);
        p.mine = app_mine;
        (p.age_s, p.cpu_time_s) = (7200, 7000.0);
        let quits =
            run(&s).into_iter().filter_map(|c| c.fix).any(|f| matches!(f.action, Action::Quit { .. } | Action::LowerPriority { .. }));
        assert!(!quits, "{name} must be left alone");
    }
}

#[test]
fn terminals_and_sessions_are_never_offered_for_quitting() {
    // The last one is how Linux cuts off "gnome-session-binary".
    for name in ["Terminal", "WindowsTerminal.exe", "tmux: server", "zsh", "i3", "gnome-session-b"] {
        let mut s = healthy(Os::Macos);
        s.memory.available = GB / 2;
        s.memory.pressure = Some(Pressure::Critical);
        add(&mut s, name, "/opt/terminal", 9000, 5.0);
        assert!(run(&s).iter().all(|c| !matches!(&c.fix, Some(f) if matches!(f.action, Action::Quit { .. }))), "{name}");
    }
}

#[test]
fn the_terminal_we_run_in_is_never_offered_for_quitting() {
    let mut s = healthy(Os::Macos);
    add_app(&mut s, "Obscureterm", 9000, 0, 10.0);
    assert!(run(&s).iter().any(|c| matches!(c.fix.as_ref().map(|f| &f.action), Some(Action::Quit { .. }))));
    s.host_apps = vec![app_name("Obscureterm", "", None)];
    assert!(!run(&s).iter().any(|c| matches!(c.fix.as_ref().map(|f| &f.action), Some(Action::Quit { .. }))));
}

#[test]
fn safari_can_be_quit_although_it_lives_in_a_system_folder() {
    let mut s = healthy(Os::Macos);
    let page = "/System/Library/Frameworks/WebKit.framework/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent";
    let app = "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app/Contents/MacOS/Safari";
    add(&mut s, "Safari", app, 500, 1.0);
    (0..12).for_each(|_| {
        add(&mut s, "com.apple.WebKit.WebContent", page, 700, 1.0);
    });
    assert!(run(&s).iter().any(|c| c.fix.as_ref().is_some_and(|f| f.label == "Quit Safari")));
}

#[test]
fn a_path_cannot_add_commands_to_the_advice() {
    let mut s = healthy(Os::Linux);
    s.disks.push(Disk { mount: "/mnt/a'; reboot; '".into(), fs: "fuse.x".into(), silent: true, ..Default::default() });
    let causes = run(&s);
    let steps = &causes[0].fix.as_ref().unwrap().steps;
    assert!(steps.iter().any(|step| step.ends_with(r"umount -l '/mnt/a'\''; reboot; '\'''")), "{steps:?}");
}

#[test]
fn ignore_lists_and_thresholds_work() {
    let mut cfg = Config::default();
    cfg.ignore.apps = vec!["chrome".into()];
    cfg.ignore.rules = vec!["disk-full".into()];
    let causes = diagnose(&tired(), &cfg);
    assert!(causes.iter().all(|c| c.id != "disk-full" && c.app.as_deref() != Some("Chrome")));
    cfg.thresholds.disk_free_gb = 5000.0;
    cfg.ignore.rules.clear();
    assert!(diagnose(&healthy(Os::Linux), &cfg).iter().any(|c| c.id == "disk-full"));
}

#[test]
fn snapshots_survive_json() {
    let s = tired();
    let back: Snapshot = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(ids(&run(&back)), ids(&run(&s)));
    // Old or partial files still load.
    assert_eq!(run(&serde_json::from_str::<Snapshot>("{}").unwrap()).len(), 0);
}
