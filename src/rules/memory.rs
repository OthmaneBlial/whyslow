use super::{Ctx, Hit, Rule, Severity::*};
use crate::apps::Kind;
use crate::fix::Fix;
use crate::fmt;
use crate::snapshot::*;

pub const RULES: &[Rule] = &[
    Rule {
        id: "swap-thrash",
        title: "Out of memory, using the disk instead",
        meaning: "Your apps want more memory than the computer has, so it keeps moving pieces of them to the disk and back. Even a fast SSD takes hundreds of times longer to answer than memory, so everything stutters.",
        detects: "Swap traffic above thresholds.swap_mb_per_s (default 5 MB/s) during the measuring window, or on Linux tasks stalled on memory for 10% of the time. Compressed swap in memory (zram) does not count. On systems that do not report swap traffic: more than a quarter of RAM swapped out while RAM is over 90% full.",
        advice: "Quit the biggest app you are not using. If this happens every day with your normal apps, more RAM is the only real cure.",
        roast: "Your memory is so full it's sleeping on the disk's couch.",
        hides: &["memory-full", "memory-hog", "swap-parked", "browser-bloat"],
        check: swap_thrash,
    },
    Rule {
        id: "memory-full",
        title: "Memory is almost full",
        meaning: "There is hardly any free memory left. The computer still copes by squeezing and reshuffling it, which costs time, and one more big app will push it over the edge.",
        detects: "RAM use above thresholds.ram_percent (default 90%), or, on Linux with compressed swap (zram), programs waiting for memory 10% of the time while at least 70% of it is in use. On macOS, which fills RAM on purpose, only the system's own memory pressure warning counts.",
        advice: "Quit an app you are not using, starting with the biggest one in the evidence.",
        roast: "There is less free memory in here than in a goldfish.",
        hides: &["memory-hog"],
        check: memory_full,
    },
    Rule {
        id: "leak-suspect",
        title: "An app keeps eating more memory",
        meaning: "This program's memory keeps growing and never shrinks. That is often a bug called a memory leak: the longer it runs, the slower everything gets.",
        detects: "One process growing faster than thresholds.leak_mb_per_min (default 120 MB/min) across a sample of 4 seconds or more (`whyslow --deep` or `--watch`), or by more than 1 GB, doubling its size, since your last run.",
        advice: "Restart the app. If it grows again, look for an update and report it to its developers.",
        roast: "{app} treats your memory like an open buffet and never leaves the table.",
        hides: &[],
        check: leak_suspect,
    },
    Rule {
        id: "browser-bloat",
        title: "Too many browser tabs",
        meaning: "Every open tab and extension is a small program of its own, and many keep working in the background even when you do not look at them.",
        detects: "A browser with more than thresholds.browser_pages page processes (default 40) and at least 15% of RAM, or any browser above 30% of RAM. Page processes are roughly tabs plus extensions; browsers may share one between tabs of the same site.",
        advice: "Close tabs you will never read (you know the ones), bookmark the rest, and switch on your browser's memory saver.",
        roast: "You don't have tabs, you have a museum. Nobody visits it either.",
        hides: &["memory-hog"],
        check: browser_bloat,
    },
    Rule {
        id: "electron-pile",
        title: "Several apps are secretly browsers",
        meaning: "Many desktop apps are web pages wrapped in their own private copy of Chrome. Each copy needs its own memory, so four chat apps cost as much as four browsers.",
        detects: "At least thresholds.electron_apps (default 4) running apps with their own Chromium page processes, together using 12% of RAM or more. Browsers do not count.",
        advice: "Quit the ones you are not using, or open them as tabs in the browser you already have running.",
        roast: "Congratulations, you run several copies of Chrome, each one convinced it's a chat app.",
        hides: &[],
        check: electron_pile,
    },
    Rule {
        id: "code-intelligence",
        title: "Your editor's helpers are heavy",
        meaning: "Code editors run helper programs that read your whole project to offer completions and spot errors. On big projects, or with many projects open, they can use more memory than the editor itself.",
        detects: "Language servers (rust-analyzer, tsserver, clangd, gopls, Pyright, SourceKit...) using 15% of RAM or a full CPU core.",
        advice: "Close editor windows for projects you are not working on, exclude build folders from analysis, or run your editor's \"restart language server\" command.",
        roast: "Your editor's helpers use more brain than the code they are reading.",
        hides: &["memory-hog"],
        check: code_intelligence,
    },
    Rule {
        id: "vm-overhead",
        title: "Containers or virtual machines are running",
        meaning: "Docker and virtual machines run a second computer inside yours. It keeps its share of memory and processor even when you are not using it.",
        detects: "Docker, Podman, WSL, or any virtual machine using more than thresholds.vm_ram_percent of RAM (default 25%) or at least one full CPU core.",
        advice: "Stop containers you do not need, quit Docker when you are done, or lower its memory and CPU limits in its settings.",
        roast: "There's a second computer inside your computer, and it isn't paying rent.",
        hides: &["memory-hog"],
        check: vm_overhead,
    },
    Rule {
        id: "memory-hog",
        title: "One app uses most of the memory",
        meaning: "A single app holds a big share of your memory, which leaves less for everything else.",
        detects: "One app, with all its helper processes, above thresholds.app_ram_percent of RAM (default 35%).",
        advice: "Close documents or windows in that app, or restart it.",
        roast: "{app} heard you had memory and took it personally.",
        hides: &[],
        check: memory_hog,
    },
    Rule {
        id: "swap-parked",
        title: "Sleeping apps were moved to the disk",
        meaning: "Earlier the computer ran short of memory and parked idle apps on the disk. Nothing is wrong right now, but those apps will hesitate for a moment when you go back to them.",
        detects: "Swap in use worth more than 40% of RAM, without heavy swap traffic at the moment.",
        advice: "Quit apps you have not touched today. Restarting the computer clears it completely.",
        roast: "Half your apps are in cryosleep. They'll need a minute.",
        hides: &[],
        check: swap_parked,
    },
];

fn swap_thrash(c: &Ctx) -> Option<Hit> {
    let m = &c.snap.memory;
    if m.zram {
        return None; // No disk involved. The memory-full rule covers it.
    }
    let (rate, stalled) = (m.swap_rate(), m.stalled.unwrap_or(0.0));
    let limit = c.cfg.thresholds.swap_mb_per_s * 1e6;
    // Windows only tells what goes out, and some of that is the system tidying up while there is plenty of room.
    let believable = m.swap_in.is_some() || m.used_pct() >= 80.0;
    let measured = (rate >= limit && believable) || (stalled >= 10.0 && m.swap_used > 0);
    let inferred = m.swap_in.is_none() && m.used_pct() >= 90.0 && m.swap_used * 4 >= m.total;
    if !(measured || inferred) {
        return None;
    }
    // One-way traffic can be a single app being parked. Both ways at once is thrashing.
    let both_ways = m.swap_in.unwrap_or(0.0) > limit / 4.0 && m.swap_out.unwrap_or(0.0) > limit / 4.0;
    let severity = if rate >= limit * 10.0 || stalled >= 40.0 { Critical } else { High };
    let confidence = if both_ways || stalled >= 10.0 {
        95
    } else if measured {
        80
    } else {
        60
    };
    let swap = fmt::mem(m.swap_used);
    let amount = if m.swap_used >= 100 * MB { swap.clone() } else { fmt::rate(rate) };
    // Blame an app only when it holds enough to make a difference.
    let headline = match c.apps.first().filter(|a| c.ram_share(a.mem) >= 5.0) {
        Some(a) => format!("{} uses {} and you're swapping {amount}", fmt::capital(a.name), fmt::mem(a.mem)),
        None => format!("Memory is full and you're swapping {amount}"),
    };
    let mut hit = Hit::new(severity, confidence, headline);
    hit = match (rate > 0.0, stalled) {
        (true, _) => hit.proof(format!("Swap: {swap} used, {} moving between memory and disk right now", fmt::rate(rate))),
        _ => hit.proof(format!("Swap: {swap} used")),
    };
    if stalled >= 1.0 {
        hit = hit.proof(format!("Programs spent {stalled:.0}% of the time waiting for memory"));
    }
    let tabs = c.apps.first().filter(|a| a.renderers >= 10);
    let hit = hit
        .proof(format!("RAM: {} of {} in use", fmt::mem(m.used()), fmt::mem(m.total)))
        .proof(format!("Biggest apps: {}", c.biggest_apps(3)))
        .proof_if(tabs.map(|a| format!("{} has {} tabs and extensions running", a.name, a.renderers)))
        .fix(c.quit_biggest())
        .fix(Fix::guide("Free some memory", "stops the swapping", &["Quit the biggest app you are not using."]));
    Some(match c.apps.first() {
        Some(a) => hit.app(a),
        None => hit,
    })
}

fn memory_full(c: &Ctx) -> Option<Hit> {
    let m = &c.snap.memory;
    let used = m.used_pct();
    // Compressing memory is fast, so only the waiting counts. With plenty of free memory, it is one program
    // waiting at a limit of its own, like a container.
    let stalled = m.stalled.filter(|_| m.zram && used >= 70.0).unwrap_or(0.0);
    let severity = match m.pressure {
        _ if stalled >= 40.0 => Critical,
        _ if stalled >= 10.0 => High,
        Some(Pressure::Critical) => High,
        Some(Pressure::Warn) => Medium,
        Some(Pressure::Normal) => return None,
        None if used as f64 >= c.cfg.thresholds.ram_percent.max(96.0) => High,
        None if used as f64 >= c.cfg.thresholds.ram_percent => Medium,
        None => return None,
    };
    let free = fmt::mem(m.available);
    Some(
        Hit::new(severity, 85, format!("Memory is {used:.0}% full, only {free} left"))
            .proof(format!("RAM: {} of {} in use", fmt::mem(m.used()), fmt::mem(m.total)))
            .proof_if((m.zram && m.swap_used > GB).then(|| format!("{} more is compressed to make things fit", fmt::mem(m.swap_used))))
            .proof_if((stalled >= 1.0).then(|| format!("Programs spent {stalled:.0}% of the time waiting for memory")))
            .proof_if(m.compressed.filter(|b| *b > GB).map(|b| format!("{} of that is compressed to make things fit", fmt::mem(b))))
            .proof_if(
                m.pressure
                    .map(|p| format!("macOS reports memory pressure: {}", if p == Pressure::Critical { "critical" } else { "warning" })),
            )
            .proof(format!("Biggest apps: {}", c.biggest_apps(3)))
            .fix(c.quit_biggest()),
    )
}

fn memory_hog(c: &Ctx) -> Option<Hit> {
    let app = c.apps.first()?;
    let share = c.ram_share(app.mem);
    if share < c.cfg.thresholds.app_ram_percent {
        return None;
    }
    let tight = c.snap.memory.used_pct() >= 80.0;
    let n = app.procs.len();
    Some(
        Hit::new(
            if tight { Medium } else { Low },
            75,
            format!("{} uses {} of your {} of memory", fmt::capital(app.name), fmt::mem(app.mem), fmt::mem(c.snap.memory.total)),
        )
        .app(app)
        .proof(format!("{share:.0}% of all RAM, in {n} process{}", if n == 1 { "" } else { "es" }))
        .proof(format!("{} still available for everything else", fmt::mem(c.snap.memory.available)))
        .fix(c.quit(app)),
    )
}

fn swap_parked(c: &Ctx) -> Option<Hit> {
    let m = &c.snap.memory;
    if m.total == 0 || m.zram || m.swap_used * 5 < m.total * 2 {
        return None;
    }
    Some(
        Hit::new(Low, 70, format!("{} of sleeping apps is parked on the disk", fmt::mem(m.swap_used)))
            .proof(format!("Swap: {} of {} used, almost no traffic right now", fmt::mem(m.swap_used), fmt::mem(m.swap_total)))
            .fix(Fix::guide(
                "Clear it with a restart",
                "apps respond instantly again",
                &["Restart the computer when it suits you, or quit apps you have not used today."],
            )),
    )
}

fn leak_suspect(c: &Ctx) -> Option<Hit> {
    let limit = c.cfg.thresholds.leak_mb_per_min * MB as f64 / 60.0;
    let grows = |p: &&Proc| {
        p.growth.is_some_and(|g| {
            let per_s = g.bytes as f64 / g.over_s.max(1.0);
            if g.over_s < 120.0 {
                // A short look: ignore small steps, which are normal allocation noise.
                per_s >= limit && g.bytes >= 10 * MB as i64
            } else {
                g.bytes >= GB as i64 && g.bytes as u64 * 2 >= p.mem
            }
        })
    };
    let (app, p) = c
        .apps
        .iter()
        .flat_map(|a| a.procs.iter().map(move |p| (a, p)))
        .filter(|(_, p)| grows(p))
        .max_by_key(|(_, p)| p.growth.map_or(0, |g| g.bytes))?;
    let g = p.growth?;
    let short = g.over_s < 120.0;
    let gained = fmt::mem(g.bytes as u64);
    let over = fmt::duration(g.over_s.round() as u64);
    let severity = if c.ram_share(p.mem) >= 25.0 { High } else { Medium };
    let mut hit =
        Hit::new(severity, if short { 55 } else { 70 }, format!("{} keeps growing: {gained} more in {over}", fmt::capital(app.name)))
            .app(app)
            .proof(format!("{} (pid {}) now uses {}, up {gained} in {over}", p.name, p.pid, fmt::mem(p.mem)));
    if short && g.bytes > 0 && c.snap.memory.available > 0 {
        let secs = c.snap.memory.available as f64 / (g.bytes as f64 / g.over_s);
        hit = hit.proof(format!("At this speed the free memory is gone in {}", fmt::duration(secs as u64)));
    }
    Some(hit.fix(c.quit(app)))
}

fn browser_bloat(c: &Ctx) -> Option<Hit> {
    let app = c.kind(Kind::Browser).max_by_key(|a| a.mem)?;
    let share = c.ram_share(app.mem);
    let many = app.renderers as f64 >= c.cfg.thresholds.browser_pages && share >= 15.0;
    if !many && share < 30.0 {
        return None;
    }
    let tight = c.snap.memory.used_pct() >= 85.0;
    let pages = app.renderers;
    let headline = if pages > 1 {
        format!("{} holds {} across {pages} tabs and extensions", app.name, fmt::mem(app.mem))
    } else {
        format!("{} holds {} of memory", app.name, fmt::mem(app.mem))
    };
    let heaviest = app.procs.iter().max_by_key(|p| p.mem)?;
    Some(
        Hit::new(if tight { High } else { Medium }, if many { 85 } else { 70 }, headline)
            .app(app)
            .proof(format!("{} processes, {share:.0}% of all RAM", app.procs.len()))
            .proof(format!("The heaviest one alone uses {}", fmt::mem(heaviest.mem)))
            .proof_if((app.cpu >= 30.0).then(|| format!("They also keep {} busy", fmt::cores(app.cpu))))
            .fix(c.quit(app)),
    )
}

fn electron_pile(c: &Ctx) -> Option<Hit> {
    let apps: Vec<_> = c.apps.iter().filter(|a| a.is_electron()).collect();
    let total: u64 = apps.iter().map(|a| a.mem).sum();
    if (apps.len() as f64) < c.cfg.thresholds.electron_apps || c.ram_share(total) < 12.0 {
        return None;
    }
    let tight = c.snap.memory.used_pct() >= 80.0;
    let list: Vec<String> = apps.iter().take(5).map(|a| format!("{} {}", a.name, fmt::mem(a.mem))).collect();
    let extra = apps.len().saturating_sub(5);
    let more = if extra > 0 { format!(" and {extra} more") } else { String::new() };
    Some(
        Hit::new(if tight { Medium } else { Low }, 80, format!("{} apps are secretly browsers, {} in total", apps.len(), fmt::mem(total)))
            .proof(format!("{}{more}", list.join(", ")))
            .fix(apps.iter().find_map(|a| c.quit(a))),
    )
}

fn code_intelligence(c: &Ctx) -> Option<Hit> {
    let app = c.kind(Kind::LanguageServer).next()?;
    let share = c.ram_share(app.mem);
    if share < 15.0 && app.cpu < 100.0 {
        return None;
    }
    let n = app.procs.len();
    let big = app.procs.iter().max_by_key(|p| p.mem)?;
    let what = if app.cpu >= 100.0 { format!("{} and {}", fmt::mem(app.mem), fmt::cores(app.cpu)) } else { fmt::mem(app.mem) };
    Some(
        Hit::new(if share >= 25.0 || app.cpu >= 200.0 { Medium } else { Low }, 85, format!("Your code editor's helpers use {what}"))
            .app(app)
            .proof(match n {
                1 => format!("All of it is {}", big.name),
                _ => format!("{n} language server processes, the biggest is {} with {}", big.name, fmt::mem(big.mem)),
            })
            .fix(Fix::guide(
                "Trim your editor's helpers",
                format!("frees up to {}", fmt::mem(app.mem)),
                &[
                    "Close editor windows for projects you are not working on.",
                    "Run \"Restart language server\" from the editor's command palette.",
                    "Exclude folders like target, node_modules and build from analysis.",
                ],
            )),
    )
}

fn vm_overhead(c: &Ctx) -> Option<Hit> {
    let app = c.kind(Kind::Vm).max_by_key(|a| (a.mem / GB, a.cpu as u32))?;
    let share = c.ram_share(app.mem);
    if share < c.cfg.thresholds.vm_ram_percent && app.cpu < 100.0 {
        return None;
    }
    let mut uses = vec![];
    if app.cpu >= 95.0 {
        uses.push(fmt::cores(app.cpu));
    }
    uses.push(format!("{} of memory", fmt::mem(app.mem)));
    let squeezed = c.snap.cpu.total >= 80.0 || c.snap.memory.used_pct() >= 88.0;
    Some(
        Hit::new(if squeezed { High } else { Medium }, 80, format!("{} takes {}", fmt::capital(app.name), fmt::list(&uses)))
            .app(app)
            .proof(format!("{share:.0}% of all RAM, {:.0}% of all processor power", app.cpu / c.snap.cores() as f32))
            .fix(c.quit(app)),
    )
}
