//! One number and one sentence for how slow the computer is.

use crate::apps::{self, Kind};
use crate::config::Config;
use crate::fmt;
use crate::rules::{self, Cause, Severity};
use crate::snapshot::Snapshot;
use crate::style::Color;

/// Everything there is to say about one look at one computer.
pub struct Diagnosis {
    pub snap: Snapshot,
    /// Worst first.
    pub causes: Vec<Cause>,
    /// 0 is fast, 100 is a paperweight.
    pub score: u8,
    pub verdict: String,
}

impl Diagnosis {
    pub fn new(snap: Snapshot, cfg: &Config) -> Diagnosis {
        let causes = rules::diagnose(&snap, cfg);
        let score = score(&causes);
        let verdict = verdict(score, &causes, &snap);
        Diagnosis { snap, causes, score, verdict }
    }
    /// The causes that answer "why is it slow?".
    pub fn culprits(&self) -> impl Iterator<Item = &Cause> {
        self.causes.iter().filter(|c| c.severity >= Severity::Medium)
    }
    /// True but harmless.
    pub fn notes(&self) -> impl Iterator<Item = &Cause> {
        self.causes.iter().filter(|c| c.severity < Severity::Medium)
    }
    pub fn is_slow(&self) -> bool {
        self.culprits().next().is_some()
    }
}

/// Each cause slows down whatever speed the others left over, so two problems never add up to more than 100.
pub fn score(causes: &[Cause]) -> u8 {
    let speed_left: f64 = causes
        .iter()
        .map(|c| {
            let weight = match c.severity {
                Severity::Critical => 0.70,
                Severity::High => 0.45,
                Severity::Medium => 0.22,
                Severity::Low => 0.05,
            };
            1.0 - weight * c.confidence as f64 / 100.0
        })
        .product();
    ((1.0 - speed_left) * 100.0).round() as u8
}

pub fn color(score: u8) -> Color {
    match score {
        75.. => Color::Tomato,
        50.. => Color::Marmalade,
        20.. => Color::Honey,
        _ => Color::Mint,
    }
}

/// Finishes the sentence "Your computer is ...".
fn verdict(score: u8, causes: &[Cause], snap: &Snapshot) -> String {
    let by_score = || {
        match score {
            0 => "suspiciously healthy",
            1..=14 => "fast enough that you've run out of excuses",
            15..=34 => "a little out of breath",
            35..=59 => "walking uphill with a backpack",
            60..=79 => "wading through syrup",
            80..=94 => "moving at the speed of bureaucracy",
            _ => "legally a paperweight",
        }
        .to_string()
    };
    let Some(top) = causes.first().filter(|c| c.severity >= Severity::Medium) else { return by_score() };
    let app = top.app.as_deref().unwrap_or("something");
    let grouped = apps::group(snap);
    let tabs = grouped.iter().find(|a| a.kind == Kind::Browser && Some(a.name) == top.app.as_deref()).map_or(0, |a| a.renderers);
    let line = match top.id {
        "swap-thrash" | "browser-bloat" if tabs >= 10 => return format!("held together by {tabs} {app} tabs and hope"),
        "swap-thrash" => "borrowing memory from the disk at loan shark rates",
        "memory-full" => "one more tab away from a breakdown",
        "leak-suspect" => return format!("being eaten from the inside by {app}"),
        "electron-pile" => return format!("{} browsers in a trench coat", grouped.iter().filter(|a| a.is_electron()).count()),
        "vm-overhead" => "a data centre dressed up as a laptop",
        "code-intelligence" => "thinking harder about your code than you are",
        "memory-hog" | "cpu-hog" => return format!("{}'s computer now, you just pay for it", fmt::capital(app)),
        "build-running" => "not slow, just compiling",
        "runaway-process" => "running a marathon nobody signed up for",
        "cpu-saturated" => "doing everything at once and finishing none of it",
        "load-high" | "stuck-io" => "standing in a queue that doesn't move",
        "compositor-busy" => "very busy drawing shadows",
        "indexer-running" => "reading your files so you don't have to",
        "antivirus-scan" => "so secure that not even you can use it",
        "backup-running" => "busy saving you from your future self",
        "cloud-sync" => "somewhere between here and the cloud",
        "photo-analysis" => "lost in your holiday pictures",
        "software-update" => "five minutes away from ready, for the last hour",
        "disk-full" => "one screenshot away from a full disk",
        "inodes-full" => "drowning in tiny files",
        "disk-busy" => "waiting for the disk to catch its breath",
        "spinning-disk" => "powered by a tiny record player",
        "thermal-throttle" => "technically a space heater",
        "cpu-capped" => "a sports car with the handbrake on",
        "power-saver" => "slow on purpose",
        "container-limits" => "a big machine in a very small box",
        "startup-bloat" => "still getting out of bed",
        "long-uptime" => "in desperate need of a nap",
        _ => return by_score(),
    };
    line.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::snapshot::Os;

    #[test]
    fn scores_stay_in_range_and_order() {
        let cfg = Config::default();
        let tired = Diagnosis::new(demo::tired(), &cfg);
        let rested = Diagnosis::new(demo::rested(), &cfg);
        let healthy = Diagnosis::new(demo::healthy(Os::Linux), &cfg);
        assert!(tired.score > 80 && tired.score <= 100, "{}", tired.score);
        assert!(rested.score < 50, "{}", rested.score);
        assert_eq!((healthy.score, healthy.verdict.as_str()), (0, "suspiciously healthy"));
        assert_eq!(tired.verdict, "held together by 47 Chrome tabs and hope");
    }
}
