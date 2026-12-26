//! The last run on this computer: for `--compare`, and for spotting apps that keep growing.

use crate::collect::home_dir;
use crate::score::{self, Diagnosis};
use crate::snapshot::*;
use crate::style::{Color, Style, wrap};
use crate::{apps, fmt};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn path() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("whyslow").join("last-run.json"));
    }
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    base.or_else(|| home_dir().map(|h| h.join(".local/state"))).map(|b| b.join("whyslow/last-run.json"))
}

/// Saves the parts later runs need. Small processes are left out.
pub fn save(snap: &Snapshot) -> Result<()> {
    let path = path().context("no home folder")?;
    let mut s = snap.clone();
    s.processes.retain(|p| p.mem >= 30 * MB || p.cpu >= 5.0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Write next to the file and rename, so a crash never leaves half a file.
    let tmp = path.with_extension("tmp");
    write_private(&tmp, &serde_json::to_vec(&s)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// Process names are nobody else's business.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

pub fn load(path: &Path) -> Result<Snapshot> {
    let text = std::fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))?;
    let mut snap: Snapshot = serde_json::from_str(&text).with_context(|| format!("{} is not a whyslow snapshot", path.display()))?;
    snap.make_printable();
    anyhow::ensure!(snap.schema <= SCHEMA, "{} was written by a newer whyslow. Please update.", path.display());
    anyhow::ensure!(
        snap.memory.total > 0,
        "{} is not a whyslow snapshot. Create one with `whyslow --snapshot > file.json`.",
        path.display()
    );
    Ok(snap)
}

/// Fills in how much each process grew since the previous run, unless a longer look already did.
pub fn add_growth(snap: &mut Snapshot, last: &Snapshot) {
    let over_s = snap.taken_at.saturating_sub(last.taken_at) as f64;
    if over_s < 120.0 {
        return;
    }
    for p in snap.processes.iter_mut().filter(|p| p.growth.is_none()) {
        let started = snap.taken_at.saturating_sub(p.age_s);
        let same = |o: &&Proc| o.pid == p.pid && o.name == p.name && last.taken_at.saturating_sub(o.age_s).abs_diff(started) <= 3;
        if let Some(old) = last.processes.iter().find(same) {
            p.growth = Some(Growth { bytes: p.mem as i64 - old.mem as i64, over_s });
        }
    }
}

/// What changed between two looks. Positive numbers are resources you got back.
pub struct Change {
    pub memory: i64,
    /// Percent of one core.
    pub cpu: f32,
    pub disk: i64,
    pub gone: Vec<String>,
}

pub fn change(before: &Snapshot, after: &Snapshot) -> Change {
    let busy = |s: &Snapshot| s.cpu.total * s.cores() as f32;
    let free = |s: &Snapshot| s.system_disk().map_or(0, |d| d.free as i64);
    let now = apps::group(after);
    // Things that moved to swap still cost memory, so count both.
    let cost = |s: &Snapshot| (s.memory.used() + s.memory.swap_used) as i64;
    Change {
        memory: cost(before) - cost(after),
        cpu: busy(before) - busy(after),
        disk: free(after) - free(before),
        gone: apps::group(before)
            .iter()
            .filter(|a| a.mem >= 200 * MB && !now.iter().any(|n| n.name == a.name))
            .map(|a| a.name.to_string())
            .collect(),
    }
}

impl Change {
    /// "9.3 GB of memory, 2.4 cores and 24 GB of disk space", or `None` when nothing improved.
    pub fn freed(&self) -> Option<String> {
        let mut parts = vec![];
        if self.memory >= 100 * MB as i64 {
            parts.push(format!("{} of memory", fmt::mem(self.memory as u64)));
        }
        if self.cpu >= 30.0 {
            parts.push(fmt::cores(self.cpu));
        }
        if self.disk >= 100_000_000 {
            parts.push(format!("{} of disk space", fmt::disk(self.disk as u64)));
        }
        (!parts.is_empty()).then(|| fmt::list(&parts))
    }
}

/// `--compare`, and the summary after a fix.
pub fn render(before: &Diagnosis, after: &Diagnosis, st: &Style) -> String {
    let mut out = String::from("\n");
    for (name, d) in [("Before", before), ("After ", after)] {
        let color = score::color(d.score);
        out += &format!(
            "  {}  {}  {}\n",
            st.bold(Color::Cream, name),
            st.bar(d.score as f64, 30, color),
            st.bold(color, format!("{:>3}/100", d.score)),
        );
        out += &format!("          {}\n", st.dim(&d.verdict));
    }
    let c = change(&before.snap, &after.snap);
    let gap = after.snap.taken_at.saturating_sub(before.snap.taken_at);
    let mut text = match c.freed() {
        Some(freed) => format!("Freed {freed} in {}.", fmt::duration(gap.max(1))),
        None if after.score < before.score => "Better, although no single number moved much.".into(),
        None => "Nothing noticeable changed.".into(),
    };
    if !c.gone.is_empty() {
        text += &format!(" No longer running: {}.", fmt::list(&c.gone));
    }
    out.push('\n');
    for l in wrap(&text, st.width - 4) {
        out += &format!("  {}\n", st.bold(Color::Mint, l));
    }
    let ids = |d: &Diagnosis| d.culprits().map(|c| c.id).collect::<Vec<_>>();
    let (old, new) = (ids(before), ids(after));
    let left: Vec<_> = after.culprits().filter(|c| old.contains(&c.id)).collect();
    let fresh: Vec<_> = after.culprits().filter(|c| !old.contains(&c.id)).collect();
    let solved: Vec<_> = before.culprits().filter(|c| !new.contains(&c.id)).collect();
    for (heading, causes, color) in
        [("No longer a problem", solved, Color::Mint), ("Still there", left, Color::Honey), ("New", fresh, Color::Tomato)]
    {
        if !causes.is_empty() {
            out += &format!("\n  {}\n", st.dim(heading));
            for c in causes {
                out += &format!(
                    "  {} {}\n",
                    st.paint(color, st.bullet()),
                    if heading == "No longer a problem" { c.title } else { &c.headline }
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn compares_the_demo_laptop() {
        let c = change(&demo::tired(), &demo::rested());
        assert_eq!(c.gone, ["Chrome", "Docker"]);
        let freed = c.freed().unwrap();
        assert!(freed.contains("GB of memory") && freed.contains("cores") && freed.contains("24 GB of disk"), "{freed}");
        assert!(change(&demo::rested(), &demo::rested()).freed().is_none());
    }

    #[test]
    fn names_cannot_control_the_terminal() {
        let mut s = demo::tired();
        s.network.procs = vec![NetProc { name: "x".into(), ..Default::default() }];
        s.power.profile = Some("x".into());
        s.host_apps = vec!["x".into()];
        let mut json = serde_json::to_string(&s).unwrap();
        for key in ["name", "exe", "app", "mount", "fs", "source", "path", "id", "os_name", "cpu_brand", "profile"] {
            json = json.replace(&format!("\"{key}\":\""), &format!("\"{key}\":\"\\u001b[2J\\u202e"));
        }
        json = json.replace("[\"x\"]", "[\"\\u001bx\"]");
        let file = std::env::temp_dir().join(format!("whyslow-test-{}.json", std::process::id()));
        std::fs::write(&file, &json).unwrap();
        let clean = serde_json::to_string(&load(&file).unwrap()).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(json.contains("u001b") && clean.contains("?[2J?"));
        assert!(!clean.contains("u001b") && !clean.contains('\u{202e}'), "{clean}");
    }

    #[test]
    fn growth_needs_the_very_same_process() {
        let mut last = demo::healthy(Os::Linux);
        demo::add(&mut last, "app", "/opt/app", 500, 0.0);
        let mut now = last.clone();
        now.taken_at += 3600;
        for p in &mut now.processes {
            p.age_s += 3600;
        }
        let p = now.processes.last_mut().unwrap();
        p.mem += 2 * GB;
        let mut recycled = now.clone();
        recycled.processes.last_mut().unwrap().age_s = 10;
        add_growth(&mut now, &last);
        add_growth(&mut recycled, &last);
        assert_eq!(now.processes.last().unwrap().growth.unwrap().bytes, 2 * GB as i64);
        assert!(recycled.processes.last().unwrap().growth.is_none());
    }
}
