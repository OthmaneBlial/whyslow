//! `whyslow doctor`: what whyslow can and cannot see on this computer.

use crate::snapshot::*;
use crate::style::{Color, Style, wrap};
use crate::{config, history};
use std::path::Path;
use std::time::Duration;

/// People paste this into bug reports, so their user name stays out of it.
fn tidy(path: &Path) -> String {
    let home = crate::collect::home_dir().and_then(|h| Some(Path::new("~").join(path.strip_prefix(h).ok()?)));
    home.unwrap_or(path.to_path_buf()).display().to_string()
}

pub fn run(snap: &Snapshot, took: Duration, st: &Style) -> bool {
    let mut healthy = true;
    println!("\n  {}\n", st.bold(Color::Marmalade, format!("whyslow {} doctor", env!("CARGO_PKG_VERSION"))));
    let line = |ok: Option<bool>, what: &str, detail: String| {
        let (mark, color) = match ok {
            Some(true) => ("ok", Color::Mint),
            Some(false) => ("!!", Color::Tomato),
            None => ("--", Color::Fog),
        };
        for (i, l) in wrap(&detail, st.width.saturating_sub(24)).into_iter().enumerate() {
            let (mark, what) = if i == 0 { (mark, what) } else { ("  ", "") };
            println!("  {}  {what:<16}{}", st.bold(color, mark), st.dim(l));
        }
    };
    line(Some(true), "System", crate::report::machine(snap, st));
    let own = snap.processes.iter().filter(|p| p.mine).count();
    // The first process of a container can be the only one, and whyslow leaves itself out.
    let sees_processes = !snap.processes.is_empty() || std::process::id() == 1;
    line(Some(sees_processes), "Processes", format!("{} visible, {own} of them yours", snap.processes.len()));
    line(Some(snap.memory.total > 0), "Memory", format!("{} total", crate::fmt::mem(snap.memory.total)));
    let measured = |v: bool| if v { Some(true) } else { None };
    let or_not = |v: bool| if v { "measured" } else { "not reported by this system" }.to_string();
    let swap = snap.memory.swap_out.is_some();
    line(measured(swap), "Swap traffic", or_not(swap));
    line(
        Some(snap.system_disk().is_some()),
        "System disk",
        snap.system_disk().map_or("not found".into(), |d| format!("{} ({})", d.mount, d.fs)),
    );
    let heat = snap.thermal.level.is_some() || snap.thermal.throttled.is_some();
    line(measured(heat), "Heat", or_not(heat));
    line(measured(snap.gpu.is_some()), "Graphics chip", or_not(snap.gpu.is_some()));
    let power = snap.power.saver.is_some();
    line(measured(power), "Power mode", or_not(power));
    line(measured(!snap.startup.is_empty()), "Startup items", format!("{} found", snap.startup.len()));
    match config::load() {
        Ok(_) => {
            let path = config::path().filter(|p| p.exists());
            let detail = path.map_or("none, using the defaults (`whyslow config` prints a template)".into(), |p| tidy(&p));
            line(Some(true), "Config file", detail);
        }
        Err(e) => {
            healthy = false;
            line(Some(false), "Config file", format!("{e:#}"));
        }
    }
    let saved = history::path().filter(|p| p.exists());
    line(measured(saved.is_some()), "Last run", saved.map_or("none saved yet".into(), |p| tidy(&p)));
    let fast = took < Duration::from_secs(3);
    healthy &= fast && sees_processes && snap.memory.total > 0;
    line(Some(fast), "Speed", format!("full diagnosis in {:.2} s (the goal is under 3 s)", took.as_secs_f64()));
    line(Some(true), "Network", "never used, except by --ai after you approve the exact text".into());
    if !snap.gaps.is_empty() {
        println!("\n  {}", st.bold(Color::Cream, "Limits on this computer"));
        for gap in &snap.gaps {
            for l in wrap(gap, st.width - 4) {
                println!("  {}", st.dim(l));
            }
        }
    }
    healthy
}
