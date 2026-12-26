//! The report people see, and its JSON twin.

use crate::apps;
use crate::fix::Action;
use crate::fmt;
use crate::rules::{self, Cause, Rule, Severity};
use crate::score::{self, Diagnosis};
use crate::snapshot::*;
use crate::style::{Color, Style, wrap};
use serde_json::{Value, json};

/// More than this and people stop reading.
pub const MAX_CULPRITS: usize = 5;

pub fn severity_color(s: Severity) -> Color {
    match s {
        Severity::Critical => Color::Tomato,
        Severity::High => Color::Marmalade,
        Severity::Medium => Color::Honey,
        Severity::Low => Color::Fog,
    }
}

pub fn render(d: &Diagnosis, st: &Style, roast: bool) -> String {
    let mut out = String::from("\n");
    let mut line = |text: String| {
        out += "  ";
        out += &text;
        out.truncate(out.trim_end_matches(' ').len());
        out.push('\n');
    };
    line(format!("{} {}", st.bold(Color::Marmalade, "whyslow"), st.dim(machine(&d.snap, st))));
    line(String::new());
    let color = score::color(d.score);
    let bar = st.bar(d.score as f64, 30, color);
    line(format!("{bar}  {} {}", st.bold(color, format!("{}/100", d.score)), st.dim("slow")));
    for l in wrap(&format!("Your computer is {}.", d.verdict), st.width - 4) {
        line(st.bold(Color::Cream, l));
    }
    line(String::new());

    let culprits: Vec<&Cause> = d.culprits().collect();
    if culprits.is_empty() {
        for l in wrap(not_slow(d), st.width - 4) {
            line(st.paint(Color::Mint, l));
        }
        let apps = apps::group(&d.snap);
        let apps: Vec<_> = apps.iter().filter(|a| a.mem >= 100 * MB).take(5).collect();
        if !apps.is_empty() {
            line(String::new());
            line(st.dim(format!("{:<26}{:>9}{:>12}", "Biggest apps", "memory", "of a core")));
        }
        for a in apps {
            let name = if a.name.chars().count() > 24 { a.name.chars().take(22).chain("..".chars()).collect() } else { a.name.to_string() };
            line(format!("{}{:>9}{}", st.paint(Color::Cream, format!("{name:<26}")), fmt::mem(a.mem), st.dim(format!("{:>11.0}%", a.cpu))));
        }
    } else {
        line(st.dim("Slow because:"));
    }
    for (i, c) in culprits.iter().take(MAX_CULPRITS).enumerate() {
        line(String::new());
        for l in cause_block(i + 1, c, st, roast) {
            line(l);
        }
    }
    let notes: Vec<&Cause> = culprits.iter().skip(MAX_CULPRITS).copied().chain(d.notes()).collect();
    if !notes.is_empty() {
        line(String::new());
        line(st.dim("Also worth knowing:"));
        for c in &notes {
            line(format!("{} {}  {}", st.dim(st.bullet()), st.paint(Color::Cream, &c.headline), st.dim(c.id)));
        }
    }
    line(String::new());
    let checked = format!("Checked {} rules in {:.1} s. Nothing left this computer.", rules::all().count(), d.snap.window_s.max(0.1));
    line(st.dim(checked));
    if let Some(c) = d.causes.first() {
        line(st.dim(format!("More about one: whyslow --explain {}", c.id)));
    }
    st.fit(&out)
}

fn not_slow(d: &Diagnosis) -> &'static str {
    if d.snap.network.rx + d.snap.network.tx > 5e6 {
        "It isn't slow right now, but something is using a lot of your internet connection."
    } else {
        "It isn't slow right now. If a website feels slow, blame the website. If it comes and goes, keep `whyslow --watch` open and catch it in the act."
    }
}

pub fn machine(s: &Snapshot, st: &Style) -> String {
    let mut parts = vec![];
    if !s.cpu_brand.is_empty() {
        parts.push(s.cpu_brand.clone());
    }
    parts.push(format!("{} cores", s.cores()));
    parts.push(format!("{:.0} GB", s.memory.total as f64 / GB as f64));
    parts.push(s.os_name.clone());
    parts.push(format!("up {}", fmt::duration(s.uptime_s)));
    let sep = format!(" {} ", st.bullet());
    // Drop details from the end rather than wrapping the first line.
    while parts.len() > 1 && parts.join(&sep).chars().count() + 12 > st.width {
        parts.pop();
    }
    parts.join(&sep)
}

/// One numbered cause: headline, explanation, evidence, fix.
pub fn cause_block(n: usize, c: &Cause, st: &Style, roast: bool) -> Vec<String> {
    let color = severity_color(c.severity);
    let tag = format!("{} {} {}% sure", c.severity.label(), st.bullet(), c.confidence);
    let room = st.width - 7;
    let mut lines = vec![];
    let mut head = wrap(&c.headline, room);
    // The tag sits at the right edge when it fits, and on its own line when it does not.
    let last = head.last().map_or(0, |l| l.chars().count());
    let gap = room.checked_sub(last + tag.chars().count()).filter(|g| *g >= 2);
    let first = head.remove(0);
    let number = st.bold(color, format!("{n}"));
    let pad = |g: usize| format!("{}{}", " ".repeat(g), st.paint(color, &tag));
    if head.is_empty() {
        lines.push(format!("{number}  {}{}", st.bold(Color::Cream, first), gap.map(pad).unwrap_or_default()));
    } else {
        lines.push(format!("{number}  {}", st.bold(Color::Cream, first)));
        let end = head.len() - 1;
        for (i, l) in head.into_iter().enumerate() {
            lines.push(format!("   {}{}", st.bold(Color::Cream, l), gap.filter(|_| i == end).map(pad).unwrap_or_default()));
        }
    }
    if gap.is_none() {
        lines.push(format!("   {}", st.paint(color, &tag)));
    }
    let text = if roast { roast_line(c) } else { c.explanation.to_string() };
    lines.extend(wrap(&text, room).into_iter().map(|l| format!("   {l}")));
    for e in &c.evidence {
        for (i, l) in wrap(e, room - 2).into_iter().enumerate() {
            lines.push(format!("   {} {}", st.dim(if i == 0 { st.bullet() } else { " " }), st.dim(l)));
        }
    }
    // Not everything is ours to fix, but there is always something to try.
    let next = match &c.fix {
        Some(f) => format!("{}: {}", f.label, f.effect),
        None => rules::find(c.id).map_or("", |r| r.advice).to_string(),
    };
    for (i, l) in wrap(&next, room - 3).into_iter().enumerate() {
        lines.push(format!("   {} {}", if i == 0 { st.bold(Color::Mint, st.arrow()) } else { "  ".into() }, st.paint(Color::Mint, l)));
    }
    lines
}

pub fn roast_line(c: &Cause) -> String {
    let app = c.app.as_deref().unwrap_or("Something");
    let line = rules::find(c.id).map_or("", |r| r.roast);
    fmt::capital(&line.replace("{app}", app))
}

/// `--explain <id>`
pub fn explain(r: &Rule, st: &Style) -> String {
    let mut out = format!("\n  {}  {}\n", st.bold(Color::Marmalade, r.title), st.dim(r.id));
    for (heading, text) in [("What it means", r.meaning), ("How whyslow can tell", r.detects), ("What to do", r.advice)] {
        out += &format!("\n  {}\n", st.bold(Color::Cream, heading));
        for l in wrap(text, st.width - 4) {
            out += &format!("  {l}\n");
        }
    }
    out
}

/// `--explain list`
pub fn rule_list(st: &Style) -> String {
    let mut out = String::from("\n");
    for r in rules::all() {
        out += &format!("  {}  {}\n", st.paint(Color::Marmalade, format!("{:<18}", r.id)), r.title);
    }
    out + &format!("\n  {}\n", st.dim("Read about one with: whyslow --explain <id>"))
}

pub fn json(d: &Diagnosis) -> Value {
    let s = &d.snap;
    let apps: Vec<Value> = apps::group(s)
        .iter()
        .take(10)
        .map(|a| json!({ "name": a.name, "memory_bytes": a.mem, "cpu_cores": round(a.cpu as f64 / 100.0), "processes": a.procs.len() }))
        .collect();
    json!({
        "whyslow": env!("CARGO_PKG_VERSION"),
        "schema": SCHEMA,
        "taken_at": s.taken_at,
        "slow": d.is_slow(),
        "score": d.score,
        "verdict": d.verdict,
        "causes": d.causes,
        "system": {
            "os": s.os,
            "os_name": s.os_name,
            "cpu": s.cpu_brand,
            "cores": s.cores(),
            "cpu_percent": round(s.cpu.total as f64),
            "load": s.cpu.load,
            "memory_bytes": s.memory.total,
            "memory_available_bytes": s.memory.available,
            "swap_used_bytes": s.memory.swap_used,
            "swap_bytes_per_s": round(s.memory.swap_rate()),
            "disk_bytes_per_s": round(s.disk_rate()),
            "disks": s.disks.iter().map(|k| json!({ "mount": k.mount, "total_bytes": k.total, "free_bytes": k.free })).collect::<Vec<_>>(),
            "thermal_level": s.thermal.level,
            "power": s.power,
            "uptime_s": s.uptime_s,
        },
        "apps": apps,
        "not_measured": s.gaps,
    })
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The lines `--dry-run` prints for one fix: exactly what would happen.
pub fn dry_run(action: &Action) -> Vec<String> {
    match action {
        Action::Quit { app, main, all } => vec![
            format!("Ask {app} to quit (pid {}, {})", main.pid, main.name),
            "Wait up to 10 seconds for it to finish".into(),
            format!(
                "If it is still there, ask you again before forcing {} process{} to stop",
                all.len(),
                if all.len() == 1 { "" } else { "es" }
            ),
        ],
        Action::LowerPriority { app, all } => {
            vec![format!("Run renice 10 on {} process{} of {app}", all.len(), if all.len() == 1 { "" } else { "es" })]
        }
        Action::ClearCaches { caches } => caches
            .iter()
            .map(|c| format!("Empty {} ({}, {})", c.path, crate::fix::cache_label(&c.id), fmt::disk(c.bytes)))
            .chain(["Leave every other file alone".to_string()])
            .collect(),
        Action::DisableStartup { items } => vec![
            format!("Show {} startup items you own and let you pick", items.len()),
            "Turn off only the ones you pick, and print how to turn them back on".into(),
        ],
        Action::Command { run, undo } => vec![format!("Run: {}", run.join(" ")), format!("Undo with: {undo}")],
        Action::Guide => vec!["Nothing. This one is up to you:".into()],
    }
}
