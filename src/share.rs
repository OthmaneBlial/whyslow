//! Removes everything personal from a snapshot, for `--share`, `--card` and `--ai`.
//!
//! The snapshot is cleaned first and diagnosed afterwards, so no later step can leak a name:
//! it never had one.

use crate::apps;
use crate::fmt;
use crate::score::Diagnosis;
use crate::snapshot::*;
use std::collections::HashMap;

pub const REPO: &str = "github.com/OthmaneBlial/whyslow";

/// Keeps numbers and well-known product names. Drops paths, user names, private app and script names,
/// startup items, drive names and exact timestamps.
pub fn anonymize(snap: &Snapshot) -> Snapshot {
    let mut s = snap.clone();
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut pids: HashMap<u32, u32> = HashMap::new();
    for (i, p) in s.processes.iter().enumerate() {
        pids.insert(p.pid, i as u32 + 2);
        if !apps::is_public_name(&p.app) {
            let n = aliases.len();
            aliases.entry(p.app.clone()).or_insert_with(|| private_name(n));
        }
    }
    let alias =
        |app: &str| if apps::is_public_name(app) { app.to_string() } else { aliases.get(app).cloned().unwrap_or("a private app".into()) };
    for p in &mut s.processes {
        p.app = alias(&p.app);
        p.name = if apps::is_renderer(p) { format!("{} Helper (Renderer)", p.app) } else { p.app.clone() };
        p.exe.clear();
        p.pid = pids[&p.pid];
        p.ppid = pids.get(&p.ppid).copied().unwrap_or(1);
    }
    for n in &mut s.network.procs {
        n.pid = pids.get(&n.pid).copied().unwrap_or(1);
        n.name = s.processes.iter().find(|p| p.pid == n.pid).map_or("a private app".into(), |p| p.app.clone());
    }
    for (i, d) in s.disks.iter_mut().enumerate() {
        d.mount = if d.system { "the system disk".into() } else { format!("disk {}", i + 1) };
    }
    for (i, item) in s.startup.iter_mut().enumerate() {
        item.name = format!("item {}", i + 1);
        item.source.clear();
    }
    for c in &mut s.caches {
        c.path = crate::fix::cache_label(&c.id).into();
    }
    s.host_apps = s.host_apps.iter().map(|a| alias(a)).collect();
    s.taken_at -= s.taken_at % 86_400;
    s
}

/// "App A", "App B" ... "App Z", "App 27"
fn private_name(n: usize) -> String {
    match u8::try_from(n) {
        Ok(n) if n < 26 => format!("App {}", (b'A' + n) as char),
        _ => format!("App {}", n + 1),
    }
}

/// Short enough to paste into a chat. Expects an anonymized diagnosis.
pub fn text(d: &Diagnosis, roast: bool) -> String {
    let s = &d.snap;
    let mut out = format!("My computer is {}. Slowness: {}/100.\n", d.verdict, d.score);
    for (i, c) in d.culprits().take(3).enumerate() {
        out += &format!("{}. {}\n", i + 1, if roast { crate::report::roast_line(c) } else { c.headline.clone() });
    }
    let os = match s.os {
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Windows => "Windows",
    };
    let gb = s.memory.total as f64 / GB as f64;
    out += &format!("({} cores, {gb:.0} GB of memory, {os}, up {})\n", s.cores(), fmt::duration(s.uptime_s));
    out + &format!("Find out why yours is slow: https://{REPO}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::demo;

    #[test]
    fn nothing_private_survives() {
        let mut s = demo::tired();
        demo::add(&mut s, "acme-merger-tool", "/Users/jane.doe/acme/acme-merger-tool", 9000, 700.0).cpu_time_s = 9e9;
        s.disks.push(Disk { mount: "/Volumes/Jane Backup".into(), total: GB, ..Default::default() });
        s.network.procs = vec![NetProc { pid: 3, name: "acme-vpn".into(), rx: 9e6, tx: 0.0 }];
        s.network.rx = 9e6;
        s.startup[0].name = "com.acme.secret".into();
        s.host_apps = vec!["acme-shell".into()];
        let clean = anonymize(&s);
        let d = Diagnosis::new(clean.clone(), &Config::default());
        let everything = format!(
            "{}{}{}{}",
            serde_json::to_string(&clean).unwrap(),
            crate::report::json(&d),
            text(&d, false),
            crate::report::render(&d, &crate::style::Style::plain(80), true)
        )
        .to_lowercase();
        for secret in ["acme", "jane", "/users", "library", ".plist", "demo"] {
            assert!(!everything.contains(secret), "leaked {secret}");
        }
        assert!(everything.contains("chrome"), "public names stay");
    }
}
