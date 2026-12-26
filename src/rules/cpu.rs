use super::{Ctx, Hit, Rule, Severity::*};
use crate::apps::{App, Kind};
use crate::fix::{self, Fix};
use crate::fmt;
use crate::snapshot::*;

pub const RULES: &[Rule] = &[
    Rule {
        id: "build-running",
        title: "Your computer is compiling",
        meaning: "A code build is running. Compilers use every processor core they can get, which is good for the build and bad for everything else. This ends by itself.",
        detects: "Compilers and build tools (cargo, rustc, clang, make, gradle, tsc, webpack...) together using 1.5 CPU cores or more.",
        advice: "Wait, get a coffee, or give the build fewer cores (for example `cargo build -j 4`).",
        roast: "It's not slow, it's compiling. The oldest excuse in the industry, and today it's true.",
        hides: &["cpu-saturated", "load-high"],
        check: build_running,
    },
    Rule {
        id: "runaway-process",
        title: "A program is stuck at full speed",
        meaning: "This program has kept a processor core fully busy for most of its life. Programs that work normally take breaks. This one is probably stuck in a loop, wasting power and making heat.",
        detects: "A single process above 90% of a core now, that also averaged more than 60% of a core over at least 10 minutes of life. Builds, virtual machines and system services have their own rules.",
        advice: "Restart the program. If you do not recognise it, look up its name before you quit it.",
        roast: "{app} has been running in circles for ages. Somebody should tell it the race is over.",
        hides: &["cpu-hog", "single-core-limit"],
        check: runaway,
    },
    Rule {
        id: "cpu-hog",
        title: "One app takes most of the processor",
        meaning: "A single app is doing so much work that others have to queue for their turn.",
        detects: "One app, with all its helpers, using at least 40% of the whole processor.",
        advice: "If you asked for that work (an export, a game, a video call), let it finish. Otherwise quit the app.",
        roast: "{app} is the coworker who books every meeting room.",
        hides: &["cpu-saturated", "load-high"],
        check: cpu_hog,
    },
    Rule {
        id: "cpu-saturated",
        title: "The processor is maxed out",
        meaning: "Many programs want the processor at the same moment and there is not enough to go around. Every click has to wait in line.",
        detects: "The whole processor above thresholds.cpu_percent (default 85%) with no single app responsible for most of it.",
        advice: "Quit a few of the busiest apps in the evidence.",
        roast: "Every program is talking at once. It's a group chat in there.",
        hides: &["load-high"],
        check: cpu_saturated,
    },
    Rule {
        id: "single-core-limit",
        title: "One app is waiting for one core",
        meaning: "Most of your processor is idle, but this program can only use one core at a time and that core is full. A task manager says \"12% busy\" while the app cannot go any faster.",
        detects: "One process between 90% and 115% of a core, now and at least half of the time since it started, while the whole processor is under half busy. Needs 4 or more cores.",
        advice: "Nothing is broken. Check whether the app has a setting for threads or workers, or a lighter mode.",
        roast: "One core does all the work while the others watch. Like a real team.",
        hides: &[],
        check: single_core,
    },
    Rule {
        id: "load-high",
        title: "Programs are queueing up",
        meaning: "Far more programs want to run than your processor has cores, although the processor itself is not that busy. They are usually waiting for a slow disk or network drive.",
        detects: "Linux only: a 1 minute load average of at least twice the number of cores while the processor is under 70% busy.",
        advice: "Look for a failing disk, a full disk, or a network share that went away.",
        roast: "There's a queue for the processor and nobody remembers what they're queueing for.",
        hides: &[],
        check: load_high,
    },
    Rule {
        id: "compositor-busy",
        title: "Drawing the screen is hard work",
        meaning: "The part of the system that draws windows is busy. Many open windows, high-resolution external screens, animated wallpapers and one constantly redrawing app can all cause it.",
        detects: "The window manager (WindowServer, GNOME Shell, KWin, Xorg, dwm.exe...) above 60% of a core.",
        advice: "Close or minimise windows, turn on \"Reduce transparency\" and \"Reduce motion\", and try unplugging an external screen.",
        roast: "Your computer spends its day drawing shadows around windows you aren't looking at.",
        hides: &[],
        check: compositor,
    },
    Rule {
        id: "gpu-busy",
        title: "The graphics chip is maxed out",
        meaning: "The graphics chip draws everything you see. When an app keeps it busy, windows, scrolling and video stutter, even if the processor has nothing to do.",
        detects: "The graphics chip is busy more than thresholds.gpu_percent (default 85%) of the time. macOS also says which app does it. On Linux this needs an AMD or Nvidia chip.",
        advice: "Close games, 3D tools, local AI models, or browser tabs with heavy animations.",
        roast: "Your graphics chip has seen things. All of them, sixty times a second.",
        hides: &[],
        check: gpu,
    },
    Rule {
        id: "process-storm",
        title: "Something keeps starting programs",
        meaning: "A script or tool starts new programs all the time. Each one is gone in a blink, so no task manager shows it, but starting them costs more than running them.",
        detects: "macOS and Linux: more than thresholds.new_processes_per_s (default 100) new programs per second, while nothing is being compiled.",
        advice: "Look for a script without a pause in its loop, or a status bar or prompt that runs many small commands.",
        roast: "Somewhere in there, a loop forgot to sleep. So now nobody sleeps.",
        hides: &["load-high"],
        check: process_storm,
    },
    Rule {
        id: "intel-app",
        title: "An app is made for another processor",
        meaning: "This app was built for Intel Macs. Yours has an Apple chip, so its code gets translated before it can run. It works, but it costs speed and battery.",
        detects: "macOS on Apple silicon: an app running through Rosetta uses 20% of a core or more.",
        advice: "Install the Apple silicon or Universal version of the app.",
        roast: "It needs an interpreter. For arithmetic.",
        hides: &[],
        check: translated,
    },
];

/// Kinds of apps whose CPU use is explained better by another rule.
fn has_own_rule(kind: Kind) -> bool {
    !matches!(kind, Kind::Other | Kind::Browser)
}

fn build_running(c: &Ctx) -> Option<Hit> {
    let app = c.kind(Kind::Build).next().filter(|a| a.cpu >= 150.0)?;
    let mut tools: Vec<String> = vec![];
    for p in &app.procs {
        if p.cpu >= 5.0 && !tools.contains(&p.name) {
            tools.push(p.name.clone());
        }
    }
    tools.truncate(4);
    let share = app.cpu / c.snap.cores() as f32;
    Some(
        Hit::new(
            if share >= 60.0 { High } else { Medium },
            95,
            format!("You're not slow, you're compiling: a code build uses {}", fmt::cores(app.cpu)),
        )
        .app(app)
        .proof(format!("{} build processes: {}", app.procs.len(), fmt::list(&tools)))
        .proof(format!("{share:.0}% of all processor power"))
        .fix(fix::lower_priority(app, c.snap))
        .fix(Fix::guide(
            "Give the build fewer cores",
            "leaves room for everything else",
            &["For example: cargo build -j 4, make -j4, or ninja -j 4."],
        )),
    )
}

/// Percent of a core since the process started.
fn average(p: &Proc) -> f64 {
    p.cpu_time_s / p.age_s.max(1) as f64 * 100.0
}

fn runaway(c: &Ctx) -> Option<Hit> {
    let (app, p) = c
        .apps
        .iter()
        .filter(|a| !has_own_rule(a.kind))
        .flat_map(|a| a.procs.iter().map(move |p| (a, p)))
        .filter(|(_, p)| p.cpu >= 90.0 && p.age_s >= 600 && average(p) >= 60.0)
        .max_by(|a, b| a.1.cpu.total_cmp(&b.1.cpu))?;
    let age = fmt::duration(p.age_s);
    Some(
        Hit::new(
            if p.cpu >= 200.0 { High } else { Medium },
            80,
            format!("{} has been burning {} for {age}", fmt::capital(app.name), fmt::cores(p.cpu)),
        )
        .app(app)
        .proof(format!("{} (pid {}) averaged {:.0}% of a core since it started {age} ago", p.name, p.pid, average(p)))
        .fix(c.quit(app)),
    )
}

fn cpu_hog(c: &Ctx) -> Option<Hit> {
    let app = c.busiest().filter(|a| !has_own_rule(a.kind))?;
    let share = app.cpu / c.snap.cores() as f32;
    if share < 40.0 {
        return None;
    }
    let maxed = c.snap.cpu.total as f64 >= c.cfg.thresholds.cpu_percent;
    let busiest = app.procs.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu))?;
    Some(
        Hit::new(
            if maxed { High } else { Medium },
            85,
            format!("{} uses {} of your {} cores", fmt::capital(app.name), fmt::cores(app.cpu).replace(" cores", ""), c.snap.cores()),
        )
        .app(app)
        .proof(format!("The whole processor is {:.0}% busy", c.snap.cpu.total))
        .proof(format!("Busiest process: {} (pid {}) at {}", busiest.name, busiest.pid, fmt::cores(busiest.cpu)))
        .fix(c.quit(app)),
    )
}

fn cpu_saturated(c: &Ctx) -> Option<Hit> {
    let total = c.snap.cpu.total;
    if (total as f64) < c.cfg.thresholds.cpu_percent {
        return None;
    }
    let capacity = c.snap.cores() as f32 * 100.0;
    let top = c.busiest()?;
    if top.cpu >= total / 100.0 * capacity * 0.6 {
        return None;
    }
    Some(
        Hit::new(if total >= 95.0 { Critical } else { High }, 85, format!("The processor is {total:.0}% busy with many things at once"))
            .proof(format!("Busiest: {}", c.busiest_apps(4)))
            .proof_if(
                c.snap
                    .cpu
                    .load
                    .filter(|l| l[0] > c.snap.cores() as f64)
                    .map(|l| format!("{:.0} programs want to run on {} cores (load average)", l[0], c.snap.cores())),
            )
            .proof_if(c.snap.cpu.stalled.filter(|s| *s >= 5.0).map(|s| format!("Programs waited for a free core {s:.0}% of the time")))
            .fix(c.apps.iter().filter(|a| a.cpu >= 50.0).find_map(|a| c.quit(a))),
    )
}

fn single_core(c: &Ctx) -> Option<Hit> {
    let cores = c.snap.cores();
    if cores < 4 || c.snap.cpu.total >= 50.0 {
        return None;
    }
    let (app, p) = c
        .apps
        .iter()
        // A browser can use every core. It just happens to have one busy page.
        .filter(|a| a.kind == Kind::Other)
        .flat_map(|a| a.procs.iter().map(move |p| (a, p)))
        // One busy second says little about a program that has been running for hours.
        .filter(|(_, p)| (90.0..115.0).contains(&p.cpu) && (average(p) >= 50.0 || c.snap.window_s >= 4.0))
        .max_by(|a, b| a.1.cpu.total_cmp(&b.1.cpu))?;
    Some(
        Hit::new(Low, 65, format!("{} can only use one core, and that one is full", fmt::capital(app.name)))
            .app(app)
            .proof(format!("{} (pid {}) sits at {:.0}% of one core", p.name, p.pid, p.cpu.min(100.0)))
            .proof(format!("The other {} cores are mostly idle ({:.0}% busy overall)", cores - 1, c.snap.cpu.total)),
    )
}

fn load_high(c: &Ctx) -> Option<Hit> {
    let load = c.snap.cpu.load?[0];
    let cores = c.snap.cores() as f64;
    if c.snap.os != Os::Linux || load < cores * 2.0 || c.snap.cpu.total >= 70.0 {
        return None;
    }
    Some(
        Hit::new(Medium, 60, format!("{load:.0} programs are queueing for {cores:.0} cores that aren't even busy"))
            .proof(format!("Load average {load:.1}, processor only {:.0}% busy", c.snap.cpu.total))
            .proof_if(c.snap.cpu.iowait.filter(|w| *w >= 2.0).map(|w| format!("{w:.0}% of the time was spent waiting for the disk"))),
    )
}

fn gpu(c: &Ctx) -> Option<Hit> {
    let busy = c.snap.gpu.filter(|b| *b as f64 >= c.cfg.thresholds.gpu_percent)?;
    let share = |a: &App| a.procs.iter().map(|p| p.gpu).sum::<f32>();
    let top = c.apps.iter().max_by(|a, b| share(a).total_cmp(&share(b))).filter(|a| share(a) >= busy * 0.5);
    let headline = match top {
        Some(a) => format!("{} keeps the graphics chip {busy:.0}% busy", fmt::capital(a.name)),
        None => format!("The graphics chip is {busy:.0}% busy"),
    };
    let hit = Hit::new(if busy >= 95.0 { High } else { Medium }, 80, headline);
    let hit = match top {
        Some(a) => hit
            .app(a)
            .proof(format!("{} alone uses {:.0}% of it", fmt::capital(a.name), share(a)))
            .fix(c.quit(a).map(|f| Fix { effect: format!("frees {:.0}% of the graphics chip", share(a)), ..f })),
        None => hit.proof("Measured by the graphics driver"),
    };
    Some(hit.proof("Windows, scrolling and video all wait for this chip").fix(Fix::guide(
        "Give the graphics chip a break",
        "smooth windows, scrolling and video",
        &["Close games, 3D tools, local AI models and tabs with heavy animations.", "In a video call, turn off background effects."],
    )))
}

fn process_storm(c: &Ctx) -> Option<Hit> {
    let rate = c.snap.spawned.filter(|r| *r as f64 >= c.cfg.thresholds.new_processes_per_s)?;
    if c.kind(Kind::Build).any(|a| a.cpu >= 50.0) {
        return None; // compiling starts a program per file
    }
    // The newborns live too short to be listed, but some are always caught in the act.
    let newborn = |a: &App| c.snap.processes.iter().filter(|p| p.age_s <= 1 && a.procs.iter().any(|q| q.pid == p.ppid)).count();
    let app = c.apps.iter().filter(|a| a.procs.iter().all(|p| p.pid > 1)).map(|a| (newborn(a), a)).max_by_key(|(n, _)| *n);
    let app = app.filter(|(n, _)| *n > 0).map(|(_, a)| a);
    // Linux counts threads too, so without a witness it may be a single program.
    let unsure = app.is_none() && c.snap.os == Os::Linux;
    let severity = if rate >= 400.0 { High } else { Medium };
    let hit = Hit::new(severity, if unsure { 60 } else { 80 }, format!("Something starts {rate:.0} programs per second"))
        .proof("A quiet computer starts a handful")
        .proof("They are gone too fast to show up in a task manager")
        .proof_if(unsure.then(|| "It could also be one program that starts many short-lived threads".into()));
    let hit = match app {
        Some(a) => hit.app(a).proof(format!("Caught in the act: {}", a.name)),
        None => hit,
    };
    Some(hit.fix(Fix::guide(
        "Find the script that never pauses",
        "gives the processor back",
        &[
            "Think of what runs in the background: a script in a loop, a status bar that calls commands, a file watcher.",
            "Stop them one by one and run whyslow again.",
        ],
    )))
}

fn translated(c: &Ctx) -> Option<Hit> {
    let busy = |a: &&App| a.main().translated && a.cpu >= 20.0;
    let app = c.apps.iter().filter(busy).max_by(|a, b| a.cpu.total_cmp(&b.cpu))?;
    Some(
        Hit::new(
            if app.cpu >= 100.0 { Medium } else { Low },
            90,
            format!("{} is made for Intel Macs, so yours has to translate it", fmt::capital(app.name)),
        )
        .app(app)
        .proof(format!("Running through Rosetta and using {}", fmt::cores(app.cpu)))
        .fix(Fix::guide(
            "Get the Apple silicon version",
            "the same app with less work",
            &[
                "Look for an Apple silicon or Universal download on the app's website.",
                "In Activity Monitor, the Kind column shows which apps are Intel.",
            ],
        )),
    )
}

fn compositor(c: &Ctx) -> Option<Hit> {
    let app = c.kind(Kind::Compositor).max_by(|a, b| a.cpu.total_cmp(&b.cpu)).filter(|a| a.cpu >= 60.0)?;
    let name = app.procs.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu)).map(|p| p.name.as_str())?;
    let mut steps = vec!["Close or minimise windows you don't need, especially ones with animations or video."];
    steps.push(match c.snap.os {
        Os::Macos => "System Settings > Accessibility > Display: turn on Reduce transparency.",
        Os::Windows => "Settings > Personalization > Colors: turn off Transparency effects.",
        Os::Linux => "Turn off desktop effects and extensions you don't need.",
    });
    Some(
        Hit::new(if app.cpu >= 100.0 { Medium } else { Low }, 70, format!("Drawing your windows takes {}", fmt::cores(app.cpu)))
            .app(app)
            .proof(format!("{name} is at {:.0}% of a core", app.cpu))
            .fix(Fix::guide("Lighten the screen work", "smoother scrolling and window switching", &steps)),
    )
}
