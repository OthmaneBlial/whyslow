//! The command line: which flags exist, and what each one does.

use crate::collect::Collector;
use crate::config::{self, Config};
use crate::fix::Fix;
use crate::rules::Cause;
use crate::score::Diagnosis;
use crate::snapshot::Snapshot;
use crate::style::{Color, Style, When, wrap};
use crate::{act, ai, card, demo, doctor, history, report, rules, share, watch};
use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const EXAMPLES: &str = "Examples:
  whyslow                        Find out why this computer is slow
  whyslow --watch                Keep watching, for slowness that comes and goes
  whyslow --dry-run              See exactly what each fix would do
  whyslow --compare              Compare with your last run
  whyslow --roast --card         Make a picture you can post, with jokes
  whyslow --explain swap-thrash  Learn about one cause";

#[derive(Parser)]
#[command(name = "whyslow", version, about = "Explains in plain English why your computer is slow, then offers safe fixes.", after_help = EXAMPLES, args_conflicts_with_subcommands = true)]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Go through every cause and ask "Fix it? [y/N]"
    #[arg(long, conflicts_with_all = ["dry_run", "json", "watch"])]
    fix: bool,
    /// Show exactly what each fix would do, without changing anything
    #[arg(long)]
    dry_run: bool,
    /// Live view with graphs
    #[arg(short, long, conflicts_with_all = ["json", "share", "card", "compare", "ai", "dry_run"])]
    watch: bool,
    /// Explain one cause in detail ("list" shows all of them)
    #[arg(long, value_name = "ID")]
    explain: Option<String>,
    /// Compare with the last run, or with a saved snapshot
    #[arg(long, value_name = "FILE", num_args = 0..=1)]
    compare: Option<Option<PathBuf>>,
    /// Watch for 5 seconds instead of 1, which also finds memory leaks
    #[arg(long)]
    deep: bool,
    /// Same diagnosis, less respect
    #[arg(long)]
    roast: bool,
    /// Print a short summary without anything personal in it
    #[arg(long)]
    share: bool,
    /// Save the diagnosis as a picture (.png or .svg) without anything personal in it
    #[arg(long, value_name = "FILE", num_args = 0..=1)]
    card: Option<Option<PathBuf>>,
    /// Ask the language model from your config file. Shows what is sent, and asks first
    #[arg(long)]
    ai: bool,
    /// Print JSON for scripts (add --share to remove personal details)
    #[arg(long)]
    json: bool,
    /// Print the raw measurements as JSON, for bug reports (add --share to remove personal details)
    #[arg(long, conflicts_with = "json")]
    snapshot: bool,
    /// Diagnose a saved snapshot instead of this computer
    #[arg(long, value_name = "FILE", conflicts_with_all = ["demo", "watch"])]
    replay: Option<PathBuf>,
    /// Diagnose an invented, very tired laptop
    #[arg(long)]
    demo: bool,
    /// No colours or special characters
    #[arg(long, global = true)]
    plain: bool,
    /// When to use colours
    #[arg(long, value_enum, default_value = "auto", value_name = "WHEN", global = true)]
    color: When,
}

#[derive(Subcommand)]
enum Command {
    /// Check what whyslow can see on this computer
    Doctor,
    /// Print a commented config file with all defaults
    Config,
    /// Print a completion script for your shell
    Completions { shell: clap_complete::Shell },
    /// Print the man page
    Man,
}

/// Where the snapshot came from decides what may be done with it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Live,
    Demo,
    File,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    let style = Style::detect(cli.plain, cli.color);
    match &cli.command {
        Some(Command::Config) => {
            print!("{}", config::template());
            if std::io::stdout().is_terminal()
                && let Some(path) = config::path()
            {
                eprintln!("\n# Save this as {}", path.display());
            }
            return Ok(());
        }
        Some(Command::Completions { shell }) => {
            clap_complete::generate(*shell, &mut Cli::command(), "whyslow", &mut std::io::stdout());
            return Ok(());
        }
        Some(Command::Man) => return Ok(clap_mangen::Man::new(Cli::command()).render(&mut std::io::stdout())?),
        Some(Command::Doctor) => {
            let start = Instant::now();
            let snap = measure(&cli, &Config::default(), &style);
            if !doctor::run(&snap, start.elapsed(), &style) {
                std::process::exit(1);
            }
            return Ok(());
        }
        None => {}
    }
    if let Some(id) = &cli.explain {
        return explain(id, cli.json, &style);
    }
    let cfg = config::load()?;
    let roast = cli.roast || cfg.roast;
    if cli.watch {
        if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
            bail!("--watch needs a terminal. For scripts there is --json.");
        }
        return watch::run(cfg, style, roast, cli.demo);
    }

    let last = history::path().filter(|p| p.exists()).and_then(|p| history::load(&p).ok());
    let (mut snap, source) = match &cli.replay {
        Some(path) => (history::load(path)?, Source::File),
        None if cli.demo => (demo::tired(), Source::Demo),
        None => (measure(&cli, &cfg, &style), Source::Live),
    };
    if let Some(last) = last.as_ref().filter(|_| source == Source::Live) {
        history::add_growth(&mut snap, last);
    }
    let private = cli.share || cli.card.is_some() || cli.ai;
    if private {
        snap = share::anonymize(&snap);
    }
    if cli.snapshot {
        println!("{}", serde_json::to_string(&snap)?);
        return Ok(());
    }

    let d = Diagnosis::new(snap, &cfg);
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&report::json(&d))?);
        return Ok(());
    }
    if let Some(file) = &cli.compare {
        let before = match (file, source) {
            (Some(path), _) => history::load(path)?,
            (None, Source::Demo) => return print(&history::render(&d, &Diagnosis::new(demo::rested(), &cfg), &style)),
            (None, _) => match last {
                Some(last) => last,
                None => bail!("there is no earlier run to compare with. Run `whyslow` once, change something, then try again."),
            },
        };
        return print(&history::render(&Diagnosis::new(before, &cfg), &d, &style));
    }
    if private {
        if let Some(path) = &cli.card {
            let path = card::save(&d, roast, path.as_deref())?;
            println!("Saved {}. It contains nothing personal.", path.display());
        }
        if cli.share {
            print!("{}", share::text(&d, roast));
        }
        if cli.ai {
            ai::ask(&d, cfg.ai.as_ref(), &style)?;
        }
        return Ok(());
    }
    if cli.dry_run {
        return dry_run(&d, &style);
    }
    print(&report::render(&d, &style, roast))?;
    if source == Source::Live && cfg.history.save {
        // Not being able to remember this run is no reason to fail it.
        let _ = history::save(&d.snap);
    }
    if source != Source::File && std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        fixes(&cli, &cfg, &d, source, &style)?;
    } else if cli.fix {
        bail!("--fix asks questions, so it needs a terminal");
    }
    Ok(())
}

/// Like `print!`, but a closed pipe (`whyslow | head`) is not an error.
fn print(text: &str) -> Result<()> {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => Ok(other?),
    }
}

fn measure(cli: &Cli, cfg: &Config, st: &Style) -> Snapshot {
    // The line is erased again with cursor codes, which --plain promises not to print.
    let show = !st.ascii && std::io::stderr().is_terminal() && std::io::stdout().is_terminal();
    if show {
        let what = if cli.deep { "Watching your computer for 5 seconds..." } else { "Watching your computer for a second..." };
        eprint!("\n  {}", st.dim(what));
    }
    let snap = Collector::new(cfg).snapshot(Duration::from_secs(if cli.deep { 5 } else { 1 }));
    if show {
        // Clear the line and go back up, so the report starts where the message was.
        eprint!("\r{}\r\x1b[1A", " ".repeat(44));
    }
    snap
}

fn explain(id: &str, json: bool, st: &Style) -> Result<()> {
    if matches!(id, "list" | "all") {
        let all: Vec<_> = rules::all().collect();
        return print(&if json { serde_json::to_string_pretty(&all)? + "\n" } else { report::rule_list(st) });
    }
    if let Some(rule) = rules::find(id) {
        return print(&if json { serde_json::to_string_pretty(rule)? + "\n" } else { report::explain(rule, st) });
    }
    let close: Vec<&str> = rules::all().map(|r| r.id).filter(|r| r.split('-').any(|w| w.len() > 2 && id.contains(w))).collect();
    let hint = if close.is_empty() { String::new() } else { format!(" Did you mean {}?", close.join(" or ")) };
    bail!("there is no cause called \"{id}\".{hint} `whyslow --explain list` shows all of them.")
}

fn dry_run(d: &Diagnosis, st: &Style) -> Result<()> {
    let mut out = format!("\n  {}\n", st.bold(Color::Marmalade, "Dry run: this is what each fix would do. Nothing is changed."));
    let with_fix: Vec<(&Cause, &Fix)> = d.causes.iter().filter_map(|c| Some((c, c.fix.as_ref()?))).collect();
    if with_fix.is_empty() {
        out += "\n  There is nothing to fix.\n";
    }
    for (c, fix) in with_fix {
        out += &format!(
            "\n  {}\n  {} {}\n",
            st.bold(Color::Cream, &c.headline),
            st.bold(Color::Mint, st.arrow()),
            st.paint(Color::Mint, format!("{}: {}", fix.label, fix.effect))
        );
        for step in report::dry_run(&fix.action).iter().chain(&fix.steps) {
            for (i, l) in wrap(step, st.width - 6).into_iter().enumerate() {
                out += &format!("    {} {}\n", st.dim(if i == 0 { st.bullet() } else { " " }), l);
            }
        }
    }
    print(&out)
}

/// The interactive part after the report.
fn fixes(cli: &Cli, cfg: &Config, d: &Diagnosis, source: Source, st: &Style) -> Result<()> {
    // The keys only reach the numbered causes. --fix goes through the small ones too.
    let reach = if cli.fix { d.causes.len() } else { d.culprits().count().min(report::MAX_CULPRITS) };
    let fixable: Vec<(usize, &str, &Fix)> =
        d.causes.iter().take(reach).enumerate().filter_map(|(i, c)| Some((i + 1, c.id, c.fix.as_ref()?))).collect();
    let mut fixed: Vec<&str> = vec![];
    if fixable.is_empty() {
        return Ok(());
    }
    if cli.fix {
        for (_, id, fix) in &fixable {
            if apply(fix, source, st)? {
                fixed.push(id);
            }
        }
    } else {
        let mut left = fixable;
        while !left.is_empty() {
            let keys: Vec<String> = left.iter().map(|(n, ..)| n.to_string()).collect();
            let question = st.bold(Color::Cream, format!("Fix something? Press {}.", keys.join(", ")));
            println!();
            let question = st.fit(&format!("  {question} {}", st.dim("Enter leaves everything as it is.")));
            let Some(n) = read_digit(&question)? else { break };
            println!("{}", st.bold(Color::Marmalade, n.to_string()));
            if let Some(i) = left.iter().position(|(m, ..)| *m == n) {
                let (_, id, fix) = left.remove(i);
                if apply(fix, source, st)? {
                    fixed.push(id);
                }
            }
        }
        println!();
    }
    if !fixed.is_empty() {
        let after = if source == Source::Demo { demo::after(&fixed) } else { measure(cli, cfg, st) };
        print(&history::render(d, &Diagnosis::new(after, cfg), st))?;
    }
    Ok(())
}

fn apply(fix: &Fix, source: Source, st: &Style) -> Result<bool> {
    if source == Source::Live {
        return act::offer(fix, st);
    }
    act::announce(fix, st);
    if !fix.is_automatic() || !act::confirm("Fix it?", st) {
        return Ok(false);
    }
    act::good(st, "Done. (Demo laptop: nothing on your computer was touched.)");
    Ok(true)
}

/// One key press, without waiting for Enter. `None` for anything that is not a digit.
fn read_digit(question: &str) -> Result<Option<usize>> {
    use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, read};
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    // Listen before asking, so the terminal does not print a quick answer a second time.
    enable_raw_mode()?;
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let key = loop {
        match read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => break Ok(k.code),
            Ok(_) => continue,
            Err(e) => break Err(e),
        }
    };
    disable_raw_mode()?;
    Ok(match key? {
        KeyCode::Char(c) => c.to_digit(10).map(|n| n as usize),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
    }
}
