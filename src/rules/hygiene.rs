use super::{Ctx, Hit, Rule, Severity::*};
use crate::fix::{Action, Fix};
use crate::fmt;
use crate::snapshot::*;
use std::collections::HashMap;

pub const RULES: &[Rule] = &[
    Rule {
        id: "network-hog",
        title: "Something is using your internet connection",
        meaning: "One program moves a lot of data right now. If websites feel slow while the computer itself is fine, this is why.",
        detects: "Network traffic above thresholds.network_mb_per_s (default 5 MB/s). macOS and Linux also name the program; Linux only sees your own programs.",
        advice: "Pause the download or upload, or limit its speed in the app's settings.",
        roast: "{app} is moving house and taking your whole internet with it.",
        hides: &[],
        check: network,
    },
    Rule {
        id: "weak-wifi",
        title: "The Wi-Fi signal is weak",
        meaning: "Your computer can barely hear the router, so everything that comes from the internet takes longer. Pages that load slowly are easy to mistake for a slow computer.",
        detects: "Linux only: a signal of thresholds.wifi_dbm (default -75 dBm) or lower. macOS and Windows take too long to answer this question.",
        advice: "Move closer to the router, or use a cable.",
        roast: "Your laptop and your router are in a long-distance relationship.",
        hides: &[],
        check: weak_wifi,
    },
    Rule {
        id: "startup-bloat",
        title: "Too many things start with the computer",
        meaning: "Every one of these programs starts when you log in and stays in the background. Each costs a little; together they slow down every start and every day.",
        detects: "More than thresholds.startup_items (default 15) third-party programs that start by themselves: launch agents, login items and daemons (macOS), autostart entries and the services you switched on (Linux), Run keys and the Startup folder (Windows).",
        advice: "Turn off updaters and helpers of apps you rarely use. The apps still work when you open them.",
        roast: "Your login opens more programs than you do all week.",
        hides: &[],
        check: startup,
    },
    Rule {
        id: "zombies",
        title: "Dead processes are piling up",
        meaning: "These programs have finished, but the program that started them never cleaned up. They use no memory or processor, but thousands of them can stop new programs from starting.",
        detects: "More than thresholds.zombies (default 20) processes in the zombie state.",
        advice: "Restart the parent program named in the evidence. Zombies cannot be killed; they are already dead.",
        roast: "There are actual zombies in here, and the parent isn't returning calls.",
        hides: &[],
        check: zombies,
    },
    Rule {
        id: "long-uptime",
        title: "It hasn't been restarted in weeks",
        meaning: "Programs slowly collect leftovers the longer they run, and updates wait for a restart. Turning it off and on again really does help.",
        detects: "More than thresholds.uptime_days (default 21) since the last start.",
        advice: "Restart when it suits you.",
        roast: "Have you tried turning it off and on again? No. You haven't. For weeks.",
        hides: &[],
        check: uptime,
    },
];

fn network(c: &Ctx) -> Option<Hit> {
    let n = &c.snap.network;
    if n.rx + n.tx < c.cfg.thresholds.network_mb_per_s * 1e6 {
        return None;
    }
    let (verb, rate) = if n.tx > n.rx { ("uploading", n.tx) } else { ("downloading", n.rx) };
    let top = n.procs.first().filter(|p| p.rx + p.tx >= (n.rx + n.tx) * 0.3);
    let app = top.and_then(|p| c.apps.iter().find(|a| a.procs.iter().any(|q| q.pid == p.pid)));
    let name = app.map(|a| a.name.to_string()).or_else(|| top.map(|p| p.name.clone()));
    let headline = match &name {
        Some(name) => format!("{} is {verb} at {}", fmt::capital(name), fmt::rate(rate)),
        None => format!("Something is {verb} at {}", fmt::rate(rate)),
    };
    let hit = Hit::new(Low, if name.is_some() { 80 } else { 60 }, headline)
        .proof(format!("Download {}, upload {}", fmt::rate(n.rx), fmt::rate(n.tx)))
        .proof("Slows down the internet, not the computer");
    Some(match app {
        Some(a) => hit.app(a).fix(c.quit(a).map(|f| Fix { effect: format!("stops the {}", verb.trim_end_matches("ing")), ..f })),
        None => hit,
    })
}

fn weak_wifi(c: &Ctx) -> Option<Hit> {
    let dbm = c.snap.network.wifi_dbm.filter(|d| *d as f64 <= c.cfg.thresholds.wifi_dbm)?;
    Some(
        Hit::new(if dbm <= -82.0 { Medium } else { Low }, 75, "Your Wi-Fi signal is weak")
            .proof(format!("Signal: {dbm:.0} dBm (-50 is great, -80 is poor)"))
            .proof("Slows down the internet, not the computer")
            .fix(Fix::guide(
                "Get a better signal",
                "faster pages and calls",
                &["Move closer to the router, or take away what is in between.", "A network cable beats any Wi-Fi."],
            )),
    )
}

fn startup(c: &Ctx) -> Option<Hit> {
    let items = &c.snap.startup;
    if items.len() as f64 <= c.cfg.thresholds.startup_items {
        return None;
    }
    let mine: Vec<StartupItem> = items.iter().filter(|i| i.mine).cloned().collect();
    let mut names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    names.dedup();
    names.truncate(4);
    let steps = match c.snap.os {
        Os::Macos => &["System Settings > General > Login Items & Extensions lists the rest."][..],
        Os::Windows => &["Settings > Apps > Startup lists them all, with their impact."][..],
        Os::Linux => &["Your desktop's Startup Applications settings list them all."][..],
    };
    let guide = Fix::guide("Choose what starts with the computer", "faster logins", steps);
    let fix = if mine.is_empty() {
        guide
    } else {
        Fix { label: "Choose startup items to turn off".into(), action: Action::DisableStartup { items: mine }, ..guide }
    };
    let severity = if items.len() as f64 >= c.cfg.thresholds.startup_items * 2.0 { Medium } else { Low };
    Some(
        Hit::new(severity, 70, format!("{} programs start with your computer", items.len()))
            .proof(format!("Including {}", names.join(", ")))
            .fix(fix),
    )
}

fn zombies(c: &Ctx) -> Option<Hit> {
    let dead: Vec<&Proc> = c.snap.processes.iter().filter(|p| p.state == State::Zombie).collect();
    if dead.len() as f64 <= c.cfg.thresholds.zombies {
        return None;
    }
    let mut parents: HashMap<u32, usize> = HashMap::new();
    for p in &dead {
        *parents.entry(p.ppid).or_default() += 1;
    }
    let (pid, count) = parents.into_iter().max_by_key(|(pid, n)| (*n, *pid))?;
    let parent = c.snap.processes.iter().find(|p| p.pid == pid).map_or("an unknown program", |p| p.app.as_str());
    // Process 1 runs everything else, so restarting it means starting over.
    let restart = match pid {
        0 | 1 if c.snap.container.is_some() => "the container",
        0 | 1 => "the computer",
        _ => parent,
    };
    let step = format!("Restart {restart}. That clears them all at once.");
    Some(
        Hit::new(if dead.len() >= 500 { Medium } else { Low }, 90, format!("{} dead processes were never cleaned up", dead.len()))
            .proof(format!("{count} of them were started by {parent} (pid {pid})"))
            .fix(Fix::guide(format!("Restart {restart}"), "clears the leftovers", &[&step])),
    )
}

fn uptime(c: &Ctx) -> Option<Hit> {
    if (c.snap.uptime_s as f64) < c.cfg.thresholds.uptime_days * 86_400.0 {
        return None;
    }
    let tired = c.snap.memory.swap_used * 4 >= c.snap.memory.total && c.snap.memory.total > 0;
    Some(
        Hit::new(
            if tired { Medium } else { Low },
            if tired { 65 } else { 50 },
            format!("It hasn't been restarted in {}", fmt::duration(c.snap.uptime_s)),
        )
        .proof("Small memory leaks and pending updates add up between restarts")
        .proof_if(tired.then(|| format!("{} of leftovers sit in swap", fmt::mem(c.snap.memory.swap_used))))
        .fix(Fix::guide("Restart the computer", "a clean start", &["Save your work and restart when it suits you."])),
    )
}
