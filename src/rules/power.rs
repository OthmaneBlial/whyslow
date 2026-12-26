use super::{Ctx, Hit, Rule, Severity::*};
use crate::fix::{Action, Fix};
use crate::fmt;
use crate::snapshot::*;

pub const RULES: &[Rule] = &[
    Rule {
        id: "thermal-throttle",
        title: "Too hot to run at full speed",
        meaning: "Your computer is so hot that it slows its own processor down to protect itself. Until it cools off, everything takes longer, however little you run.",
        detects: "macOS thermal pressure \"serious\" or higher, Linux reporting throttled time during the measurement, or a sensor above thresholds.temperature_c (default 95 °C, low confidence).",
        advice: "Lift it off the bed or sofa, clear the vents, quit what keeps the processor busy, and unplug the charger for a few minutes if it is hot.",
        roast: "This is no longer a laptop. It's a stove with a keyboard.",
        hides: &["cpu-capped"],
        check: thermal,
    },
    Rule {
        id: "container-limits",
        title: "Your container is hitting its limits",
        meaning: "This shell runs inside a container that may only use part of the machine, and it is using all of that part. The machine itself may be fine.",
        detects: "Linux only: our cgroup was throttled in 10% or more of the scheduler periods, or uses 90% or more of its memory limit.",
        advice: "Raise the container's CPU or memory limit, or give it less to do.",
        roast: "You put it in a tiny box and now you're surprised it can't stretch.",
        hides: &[],
        check: container,
    },
    Rule {
        id: "cpu-capped",
        title: "The processor isn't allowed to go fast",
        meaning: "Something tells your processor to stay far below its real speed. Common reasons are a weak or unofficial charger, a power profile, or firmware that got stuck after sleep.",
        detects: "Linux and Windows: the highest clock speed allowed is 70% or less of what the chip can do, while no power saver is active.",
        advice: "Use the original charger, check the power profile, then shut down completely (not restart) and start again.",
        roast: "You bought a sports car and something is holding the handbrake.",
        hides: &[],
        check: capped,
    },
    Rule {
        id: "power-saver",
        title: "Power saving is on",
        meaning: "Your computer is deliberately running slower to save energy. Good on a train, not so good when you wonder why it is slow.",
        detects: "Low Power Mode (macOS), Battery saver or the Power saver plan (Windows), or a power-saver profile, governor or CPU preference (Linux).",
        advice: "Turn it off when you are plugged in.",
        roast: "You asked it to be slow. It's being slow. Communication works.",
        hides: &[],
        check: saver,
    },
    Rule {
        id: "weak-charger",
        title: "The charger is too weak",
        meaning: "The charger delivers less power than your computer needs, so the battery empties although it is plugged in. Many laptops then slow the processor down to make up for it.",
        detects: "macOS and Linux: a charger is connected, but the battery reports that it is discharging.",
        advice: "Use the charger that came with the computer. Phone chargers, monitors and hubs often deliver too little.",
        roast: "You're trying to fill a bathtub with a teaspoon. While it drains.",
        hides: &[],
        check: weak_charger,
    },
    Rule {
        id: "low-battery",
        title: "The battery is almost empty",
        meaning: "With this little battery left, many laptops slow themselves down so they last until you find a plug.",
        detects: "Running on battery with 10% or less remaining.",
        advice: "Plug it in.",
        roast: "It's running on three electrons and optimism.",
        hides: &[],
        check: low_battery,
    },
];

fn thermal(c: &Ctx) -> Option<Hit> {
    let t = &c.snap.thermal;
    let level = t.level.unwrap_or(0);
    let throttled = t.throttled.unwrap_or(0.0);
    let hot = t.hottest_c.unwrap_or(0.0);
    let (severity, confidence) = if level >= 3 || throttled >= 50.0 {
        (Critical, 95)
    } else if level == 2 || throttled >= 5.0 {
        (High, 90)
    } else if t.level.is_none() && hot as f64 >= c.cfg.thresholds.temperature_c {
        (Medium, 50)
    } else {
        return None;
    };
    let proof = match level {
        3.. => Some("macOS reports its thermal state as critical".to_string()),
        2 => Some("macOS reports its thermal state as serious".to_string()),
        _ => None,
    };
    let busy = c.busiest().filter(|a| a.cpu >= 50.0);
    Some(
        Hit::new(severity, confidence, "It's too hot, so the processor slowed itself down")
            .proof_if(proof)
            .proof_if((throttled >= 1.0).then(|| format!("Throttled by heat {throttled:.0}% of the time")))
            .proof_if((hot >= 60.0).then(|| format!("Hottest sensor: {hot:.0} °C")))
            .proof_if(busy.map(|a| format!("Making most of the heat: {} with {}", a.name, fmt::cores(a.cpu))))
            .fix(busy.and_then(|a| c.quit(a)))
            .fix(Fix::guide(
                "Cool it down",
                "full speed returns within minutes",
                &["Put it on a hard, flat surface and clear the vents.", "Quit the apps that keep the processor busy."],
            )),
    )
}

fn container(c: &Ctx) -> Option<Hit> {
    let k = c.snap.container.as_ref()?;
    let throttled = k.throttled.unwrap_or(0.0);
    let mem = k.mem_limit.zip(k.mem_used).map(|(limit, used)| (pct(used, limit), used, limit));
    let full = mem.filter(|(p, ..)| *p >= 90.0);
    if throttled < 10.0 && full.is_none() {
        return None;
    }
    let limit = k.cpu_limit.map(|l| format!("{l:.1}")).unwrap_or_default();
    let headline = if throttled >= 10.0 {
        format!("This container may only use {limit} CPUs, and it keeps hitting that limit")
    } else {
        "This container has used up its memory limit".to_string()
    };
    Some(
        Hit::new(High, 90, headline)
            .proof_if((throttled >= 1.0).then(|| format!("Paused by the CPU limit in {throttled:.0}% of all time slices")))
            .proof_if(mem.map(|(p, used, limit)| format!("Memory: {} of {} allowed ({p:.0}%)", fmt::mem(used), fmt::mem(limit))))
            .fix(Fix::guide(
                "Raise the container's limits",
                "the work inside gets its speed back",
                &[
                    "Docker: docker update --cpus 4 --memory 8g --memory-swap 8g <container>",
                    "Kubernetes: raise resources.limits for this pod.",
                ],
            )),
    )
}

fn capped(c: &Ctx) -> Option<Hit> {
    let cap = c.snap.cpu.clock_cap.filter(|p| *p <= 70.0)?;
    if c.snap.power.saver == Some(true) {
        return None;
    }
    // On Windows it is an average that also dips for harmless reasons.
    let (severity, confidence) = if c.snap.os == Os::Windows { (Medium, 60) } else { (High, 80) };
    Some(
        Hit::new(severity, confidence, format!("Your processor is held at {cap:.0}% of its full speed"))
            .proof("The highest speed the system allows is far below what the chip can do")
            .fix(Fix::guide(
                "Lift the speed limit",
                "up to full processor speed",
                &[
                    "Use the original charger, plugged in directly.",
                    "Shut down completely, wait ten seconds, and start again.",
                    match c.snap.os {
                        Os::Windows => "Check \"Maximum processor state\" in the advanced settings of your power plan.",
                        _ => "Check for a limit you set yourself, with TLP, auto-cpufreq or cpupower.",
                    },
                ],
            )),
    )
}

fn saver(c: &Ctx) -> Option<Hit> {
    let p = &c.snap.power;
    if p.saver != Some(true) {
        return None;
    }
    let name = p.profile.as_deref().unwrap_or("Power saving");
    let plugged_in = p.on_battery == Some(false);
    let needed = c.snap.cpu.total >= 40.0;
    let command = |run: &[&str], undo: &str| Fix {
        label: "Switch to normal power".into(),
        effect: "full processor speed".into(),
        action: Action::Command { run: run.iter().map(|s| s.to_string()).collect(), undo: undo.into() },
        steps: vec!["The battery drains a little faster.".into()],
    };
    let fix = match c.snap.os {
        Os::Macos => Fix::guide(
            "Turn off Low Power Mode",
            "full processor speed",
            &["System Settings > Battery > Low Power Mode: choose Never, or Only on Battery."],
        ),
        Os::Windows if name.contains("plan") => command(&["powercfg", "/setactive", "SCHEME_BALANCED"], "powercfg /setactive SCHEME_MAX"),
        Os::Windows => {
            Fix::guide("Turn off Battery saver", "full processor speed", &["Settings > System > Power & battery > Battery saver: off."])
        }
        Os::Linux => command(&["powerprofilesctl", "set", "balanced"], "powerprofilesctl set power-saver"),
    };
    let headline = match plugged_in {
        true => format!("{} is on although you're plugged in", fmt::capital(name)),
        false => format!("{} is holding the processor back", fmt::capital(name)),
    };
    Some(
        Hit::new(if needed || plugged_in { Medium } else { Low }, 85, headline)
            .proof(format!("Active: {name}"))
            .proof_if(
                p.battery.map(|b| format!("Battery at {b:.0}%, {}", if plugged_in { "charger connected" } else { "running on battery" })),
            )
            .fix(fix),
    )
}

fn weak_charger(c: &Ctx) -> Option<Hit> {
    let p = &c.snap.power;
    if p.draining != Some(true) {
        return None;
    }
    let level = p.battery.map(|b| format!(" at {b:.0}%")).unwrap_or_default();
    // Right after plugging in, some computers need a few seconds to notice.
    Some(
        Hit::new(Medium, 70, "The battery is emptying although the charger is connected")
            .proof(format!("Charger connected, battery{level} and discharging"))
            .fix(Fix::guide(
                "Use a stronger charger",
                "full processor speed, and a battery that fills up",
                &[
                    "Use the charger that came with the computer, plugged in directly and not through a monitor or hub.",
                    "Check the watts printed on it against what the manufacturer recommends.",
                ],
            )),
    )
}

fn low_battery(c: &Ctx) -> Option<Hit> {
    let level = c.snap.power.battery.filter(|b| *b <= 10.0 && c.snap.power.on_battery == Some(true))?;
    Some(Hit::new(Low, 60, format!("Only {level:.0}% battery left")).proof("Running on battery").fix(Fix::guide(
        "Plug it in",
        "full speed, and you keep your work",
        &["Connect the charger."],
    )))
}
