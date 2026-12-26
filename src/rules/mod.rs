//! The rule table, and the engine that turns a snapshot into ranked causes.
//!
//! To add a rule: write a `check` function in the file for its area, add one entry to that
//! file's `RULES`, and add a fixture test in `tests/rules.rs`.

mod background;
mod cpu;
mod disk;
mod hygiene;
mod memory;
mod power;

use crate::apps::{self, App, Kind};
use crate::config::Config;
use crate::fix::{self, Fix};
use crate::snapshot::*;
use serde::Serialize;

#[derive(Serialize)]
pub struct Rule {
    pub id: &'static str,
    pub title: &'static str,
    /// What is going on, for someone who has never heard of RAM.
    pub meaning: &'static str,
    /// Exactly what whyslow measures, for someone who wants to argue.
    pub detects: &'static str,
    /// What to do about it by hand.
    pub advice: &'static str,
    /// The `--roast` version of `meaning`. `{app}` becomes the guilty app.
    pub roast: &'static str,
    /// Vaguer rules this one makes redundant when they blame the same app, or no app.
    #[serde(skip)]
    pub hides: &'static [&'static str],
    #[serde(skip)]
    pub check: fn(&Ctx) -> Option<Hit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Worth knowing, but not why the computer feels slow.
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }
}

/// What a rule reports when it matches.
#[derive(Debug, Clone)]
pub struct Hit {
    /// Finishes the sentence "Slow because ...", with real numbers.
    pub headline: String,
    pub app: Option<String>,
    pub severity: Severity,
    /// 0 to 100: how sure we are that this really happens and really matters.
    pub confidence: u8,
    pub evidence: Vec<String>,
    pub fix: Option<Fix>,
}

impl Hit {
    fn new(severity: Severity, confidence: u8, headline: impl Into<String>) -> Hit {
        Hit { headline: headline.into(), app: None, severity, confidence, evidence: vec![], fix: None }
    }
    fn app(mut self, app: &App) -> Hit {
        self.app = Some(app.name.to_string());
        self
    }
    fn proof(mut self, line: impl Into<String>) -> Hit {
        self.evidence.push(line.into());
        self
    }
    fn proof_if(self, line: Option<String>) -> Hit {
        match line {
            Some(l) => self.proof(l),
            None => self,
        }
    }
    fn fix(mut self, fix: impl Into<Option<Fix>>) -> Hit {
        self.fix = self.fix.or(fix.into());
        self
    }
}

/// One reason the computer is slow.
#[derive(Debug, Clone, Serialize)]
pub struct Cause {
    pub id: &'static str,
    pub title: &'static str,
    pub headline: String,
    pub app: Option<String>,
    pub severity: Severity,
    pub confidence: u8,
    pub evidence: Vec<String>,
    pub explanation: &'static str,
    pub fix: Option<Fix>,
}

/// Everything a rule may look at.
pub struct Ctx<'a> {
    pub snap: &'a Snapshot,
    pub apps: Vec<App<'a>>,
    pub cfg: &'a Config,
}

impl<'a> Ctx<'a> {
    pub fn new(snap: &'a Snapshot, cfg: &'a Config) -> Self {
        let mut apps = apps::group(snap);
        apps.retain(|a| !cfg.ignore.apps.iter().any(|i| i.eq_ignore_ascii_case(a.name)));
        Ctx { snap, apps, cfg }
    }
    fn kind(&self, kind: Kind) -> impl Iterator<Item = &App<'a>> {
        self.apps.iter().filter(move |a| a.kind == kind)
    }
    fn busiest(&self) -> Option<&App<'a>> {
        self.apps.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu))
    }
    /// Percent of all RAM.
    fn ram_share(&self, bytes: u64) -> f64 {
        pct(bytes, self.snap.memory.total) as f64
    }
    /// "Chrome 6.2 GB, Docker 3.1 GB, Slack 1.0 GB"
    fn biggest_apps(&self, n: usize) -> String {
        let top: Vec<String> = self.apps.iter().take(n).map(|a| format!("{} {}", a.name, crate::fmt::mem(a.mem))).collect();
        top.join(", ")
    }
    fn busiest_apps(&self, n: usize) -> String {
        let mut by_cpu: Vec<&App> = self.apps.iter().filter(|a| a.cpu >= 5.0).collect();
        by_cpu.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
        let top: Vec<String> = by_cpu.iter().take(n).map(|a| format!("{} {}", a.name, crate::fmt::cores(a.cpu))).collect();
        top.join(", ")
    }
    fn quit(&self, app: &App) -> Option<Fix> {
        fix::quit(app, self.snap)
    }
    /// The biggest app that is safe to quit, and big enough to matter.
    fn quit_biggest(&self) -> Option<Fix> {
        self.apps.iter().filter(|a| self.ram_share(a.mem) >= 5.0).find_map(|a| self.quit(a))
    }
    fn disk_total(&self) -> f64 {
        self.snap.disk_rate()
    }
}

/// Every rule, in the order that breaks ties.
pub fn all() -> impl Iterator<Item = &'static Rule> {
    [memory::RULES, power::RULES, disk::RULES, background::RULES, cpu::RULES, hygiene::RULES].into_iter().flatten()
}

pub fn find(id: &str) -> Option<&'static Rule> {
    all().find(|r| r.id == id)
}

/// Runs every rule and returns the causes, worst first.
pub fn diagnose(snap: &Snapshot, cfg: &Config) -> Vec<Cause> {
    let ctx = Ctx::new(snap, cfg);
    let mut hits: Vec<(&Rule, Hit)> =
        all().filter(|r| !cfg.ignore.rules.iter().any(|i| i == r.id)).filter_map(|r| Some((r, (r.check)(&ctx)?))).collect();
    let hidden: Vec<bool> = hits
        .iter()
        .map(|(rule, hit)| {
            hits.iter().any(|(by, other)| by.hides.contains(&rule.id) && (hit.app.is_none() || other.app.is_none() || hit.app == other.app))
        })
        .collect();
    let mut hidden = hidden.into_iter();
    hits.retain(|_| !hidden.next().unwrap_or(false));
    hits.sort_by_key(|(_, h)| std::cmp::Reverse((h.severity, h.confidence)));
    hits.into_iter()
        .map(|(rule, hit)| Cause {
            id: rule.id,
            title: rule.title,
            headline: hit.headline,
            app: hit.app,
            severity: hit.severity,
            confidence: hit.confidence,
            evidence: hit.evidence,
            explanation: rule.meaning,
            fix: hit.fix,
        })
        .collect()
}
