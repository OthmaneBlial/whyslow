//! `--watch`: the diagnosis, live. Good for slowness that comes and goes.

use crate::apps;
use crate::collect::Collector;
use crate::config::Config;
use crate::report::{roast_line, severity_color};
use crate::rules::Cause;
use crate::score::{self, Diagnosis};
use crate::snapshot::*;
use crate::style::{Color, Style, wrap};
use crate::{act, demo, fmt};
use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style as Look};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Sparkline};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

/// Samples kept for the graphs, about eight minutes.
const HISTORY: usize = 240;
/// Memory growth is measured over this long.
const GROWTH_WINDOW: Duration = Duration::from_secs(30);

/// Process name and memory, by pid.
type MemoryByPid = HashMap<u32, (String, u64)>;

/// One graph: a name, the current value in words, and past values from 0 to 100.
struct Graph {
    name: &'static str,
    now: String,
    past: VecDeque<u64>,
    /// The value that fills the graph, for graphs without a natural maximum.
    scale: f64,
}

impl Graph {
    fn new(name: &'static str, scale: f64) -> Graph {
        Graph { name, now: String::new(), past: VecDeque::new(), scale }
    }
    fn push(&mut self, value: f64, now: String) {
        self.now = now;
        self.past.push_back((value / self.scale * 100.0).clamp(0.0, 100.0).round() as u64);
        if self.past.len() > HISTORY {
            self.past.pop_front();
        }
    }
}

struct Moment {
    at: Instant,
    headline: String,
    color: Color,
}

pub struct Screen {
    style: Style,
    roast: bool,
    paused: bool,
    selected: usize,
    latest: Option<Diagnosis>,
    graphs: [Graph; 4],
    /// When each problem showed up, newest first.
    moments: VecDeque<Moment>,
    active: Vec<&'static str>,
}

impl Screen {
    pub fn new(style: Style, roast: bool) -> Screen {
        Screen {
            style,
            roast,
            paused: false,
            selected: 0,
            latest: None,
            graphs: [Graph::new("Processor", 100.0), Graph::new("Memory", 100.0), Graph::new("Disk", 500e6), Graph::new("Swap", 100e6)],
            moments: VecDeque::new(),
            active: vec![],
        }
    }

    pub fn update(&mut self, d: Diagnosis) {
        let s = &d.snap;
        self.graphs[0].push(s.cpu.total as f64, format!("{:.0}%", s.cpu.total));
        self.graphs[1].push(s.memory.used_pct() as f64, format!("{} of {}", fmt::mem(s.memory.used()), fmt::mem(s.memory.total)));
        self.graphs[2].push(s.disk_rate(), fmt::rate(s.disk_rate()));
        self.graphs[3].push(s.memory.swap_rate(), format!("{}, {} used", fmt::rate(s.memory.swap_rate()), fmt::mem(s.memory.swap_used)));
        for c in d.culprits().filter(|c| !self.active.contains(&c.id)) {
            self.moments.push_front(Moment { at: Instant::now(), headline: c.headline.clone(), color: severity_color(c.severity) });
        }
        self.moments.truncate(50);
        self.active = d.culprits().map(|c| c.id).collect();
        self.selected = self.selected.min(d.causes.len().saturating_sub(1));
        self.latest = Some(d);
    }

    fn look(&self, color: Color) -> Look {
        Look::new().fg(self.style.tui(color))
    }
    fn bold(&self, color: Color) -> Look {
        self.look(color).add_modifier(Modifier::BOLD)
    }
    fn block(&self, title: impl Into<String>) -> Block<'static> {
        Block::new()
            .borders(Borders::TOP)
            .border_style(self.look(Color::Fog))
            .title(Span::styled(title.into() + " ", self.look(Color::Fog)))
    }

    pub fn draw(&self, f: &mut Frame) {
        let area = f.area();
        let Some(d) = &self.latest else {
            f.render_widget(Paragraph::new("\n  Watching your computer for a second...").style(self.look(Color::Fog)), area);
            return;
        };
        let small = area.height < 26;
        let causes_height = (d.causes.len() as u16 + 1).clamp(3, if small { 6 } else { 10 });
        let [top, graphs, causes, detail, bottom, keys] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(if small { 0 } else { 5 }),
            Constraint::Length(causes_height),
            Constraint::Min(6),
            Constraint::Length(if small { 0 } else { 8 }),
            Constraint::Length(1),
        ])
        .horizontal_margin(2)
        .areas(area);
        self.draw_top(f, top, d);
        if !small {
            self.draw_graphs(f, graphs);
            let [apps, log] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).spacing(3).areas(bottom);
            self.draw_apps(f, apps, d);
            self.draw_moments(f, log);
        }
        self.draw_causes(f, causes, d);
        if let Some(c) = d.causes.get(self.selected) {
            self.draw_detail(f, detail, c);
        } else {
            f.render_widget(
                Paragraph::new("Nothing is slowing this computer down right now. Leave this open and catch it in the act.")
                    .style(self.look(Color::Mint)),
                detail,
            );
        }
        let pause = if self.paused { "space resume" } else { "space pause" };
        let help = format!("q quit   ↑↓ choose   f fix   r {}   {pause}", if self.roast { "be nice" } else { "roast" });
        f.render_widget(Paragraph::new(help).style(self.look(Color::Fog)), keys);
    }

    fn draw_top(&self, f: &mut Frame, area: Rect, d: &Diagnosis) {
        let color = score::color(d.score);
        let filled = (d.score as usize * 20).div_ceil(100);
        let state = if self.paused { "  paused" } else { "" };
        let lines = vec![
            Line::from(vec![
                Span::styled("whyslow ", self.bold(Color::Marmalade)),
                Span::styled("█".repeat(filled), self.look(color)),
                Span::styled("░".repeat(20 - filled), self.look(Color::Fog)),
                Span::styled(format!(" {}/100", d.score), self.bold(color)),
                Span::styled(state, self.bold(Color::Honey)),
            ]),
            Line::styled(format!("Your computer is {}.", d.verdict), self.bold(Color::Cream)),
        ];
        f.render_widget(Paragraph::new(lines), area);
    }

    fn draw_graphs(&self, f: &mut Frame, area: Rect) {
        let columns: [Rect; 4] = Layout::horizontal([Constraint::Fill(1); 4]).spacing(2).areas(area);
        for (g, area) in self.graphs.iter().zip(columns) {
            let [label, value, graph] = Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(1)]).areas(area);
            f.render_widget(Paragraph::new(g.name).style(self.look(Color::Fog)), label);
            f.render_widget(Paragraph::new(g.now.as_str()).style(self.bold(Color::Cream)), value);
            let recent: Vec<u64> = g.past.iter().rev().take(graph.width as usize).rev().copied().collect();
            let color = score::color(*recent.last().unwrap_or(&0) as u8);
            f.render_widget(Sparkline::default().data(&recent).max(100).style(self.look(color)), graph);
        }
    }

    fn draw_causes(&self, f: &mut Frame, area: Rect, d: &Diagnosis) {
        let rows = area.height.saturating_sub(1) as usize;
        let first = (self.selected + 1).saturating_sub(rows);
        let mut lines = vec![];
        for (i, c) in d.causes.iter().enumerate().skip(first).take(rows) {
            let chosen = i == self.selected;
            let text = if chosen { self.bold(Color::Cream) } else { self.look(Color::Cream) };
            lines.push(Line::from(vec![
                Span::styled(if chosen { "> " } else { "  " }, self.bold(Color::Marmalade)),
                Span::styled(format!("{:<9}", c.severity.label()), self.look(severity_color(c.severity))),
                Span::styled(c.headline.clone(), text),
            ]));
        }
        f.render_widget(Paragraph::new(lines).block(self.block("Slow because")), area);
    }

    fn draw_detail(&self, f: &mut Frame, area: Rect, c: &Cause) {
        let width = area.width as usize;
        let text = if self.roast { roast_line(c) } else { c.explanation.to_string() };
        let mut lines: Vec<Line> = wrap(&text, width).into_iter().map(|l| Line::styled(l, self.look(Color::Cream))).collect();
        for e in &c.evidence {
            lines.extend(wrap(&format!("· {e}"), width).into_iter().map(|l| Line::styled(l, self.look(Color::Fog))));
        }
        if let Some(fix) = &c.fix {
            lines.push(Line::styled(format!("→ {}: {}", fix.label, fix.effect), self.bold(Color::Mint)));
        }
        f.render_widget(Paragraph::new(lines).block(self.block(format!("{}, {}% sure", c.title, c.confidence))), area);
    }

    fn draw_apps(&self, f: &mut Frame, area: Rect, d: &Diagnosis) {
        let mut apps = apps::group(&d.snap);
        let total = d.snap.memory.total.max(1) as f32;
        let cores = d.snap.cores() as f32 * 100.0;
        apps.sort_by(|a, b| (b.mem as f32 / total + b.cpu / cores).total_cmp(&(a.mem as f32 / total + a.cpu / cores)));
        let lines: Vec<Line> = apps
            .iter()
            .take(area.height.saturating_sub(1) as usize)
            .map(|a| {
                Line::from(vec![
                    Span::styled(format!("{:<20.20} ", a.name), self.look(Color::Cream)),
                    Span::styled(format!("{:>8} {:>5.0}%", fmt::mem(a.mem), a.cpu), self.look(Color::Fog)),
                ])
            })
            .collect();
        f.render_widget(Paragraph::new(lines).block(self.block("Biggest apps")), area);
    }

    fn draw_moments(&self, f: &mut Frame, area: Rect) {
        let lines: Vec<Line> = self
            .moments
            .iter()
            .take(area.height.saturating_sub(1) as usize)
            .map(|m| {
                let ago = m.at.elapsed().as_secs();
                let ago = if ago < 60 { format!("{ago}s ago") } else { format!("{}m ago", ago / 60) };
                let mut text = wrap(&m.headline, area.width.saturating_sub(10).max(10) as usize);
                if text.len() > 1 {
                    text[0] += "…";
                }
                Line::from(vec![Span::styled(format!("{ago:<9}"), self.look(Color::Fog)), Span::styled(text.remove(0), self.look(m.color))])
            })
            .collect();
        f.render_widget(Paragraph::new(lines).block(self.block("What happened")), area);
    }
}

/// Measures in the background, so the keyboard always answers at once.
fn measure(cfg: Config, demo_mode: bool) -> Receiver<Diagnosis> {
    // A rendezvous channel: while the screen is paused, measuring stops too.
    let (tx, rx) = sync_channel(0);
    std::thread::spawn(move || {
        let mut collector = (!demo_mode).then(|| Collector::new(&cfg));
        let mut past: VecDeque<(Instant, MemoryByPid)> = VecDeque::new();
        for tick in 0u32.. {
            let mut snap = match &mut collector {
                Some(c) => c.snapshot(Duration::from_secs(if tick == 0 { 1 } else { 2 })),
                None => {
                    std::thread::sleep(Duration::from_secs(1));
                    wobble(demo::tired(), tick)
                }
            };
            past.push_back((Instant::now(), snap.processes.iter().map(|p| (p.pid, (p.name.clone(), p.mem))).collect()));
            while past.len() > 2 && past[1].0.elapsed() >= GROWTH_WINDOW {
                past.pop_front();
            }
            let (since, old) = &past[0];
            let over_s = since.elapsed().as_secs_f64();
            if over_s >= 5.0 {
                for p in &mut snap.processes {
                    if let Some((_, mem)) = old.get(&p.pid).filter(|(name, _)| *name == p.name) {
                        p.growth = Some(Growth { bytes: p.mem as i64 - *mem as i64, over_s });
                    }
                }
            }
            if tx.send(Diagnosis::new(snap, &cfg)).is_err() {
                return;
            }
        }
    });
    rx
}

/// Makes the demo laptop look alive.
fn wobble(mut s: Snapshot, tick: u32) -> Snapshot {
    let wave = |speed: f64, size: f64| (tick as f64 * speed).sin() * size;
    s.cpu.total = (s.cpu.total as f64 + wave(0.9, 14.0) + wave(0.37, 9.0)).clamp(0.0, 100.0) as f32;
    s.memory.swap_in = s.memory.swap_in.map(|r| r * (1.0 + wave(0.7, 0.5)));
    s.memory.available = (s.memory.available as f64 * (1.0 + wave(0.5, 0.4))) as u64;
    s.disks[0].read *= 1.0 + wave(1.1, 0.8);
    s
}

pub fn run(cfg: Config, style: Style, roast: bool, demo_mode: bool) -> Result<()> {
    let samples = measure(cfg, demo_mode);
    let mut screen = Screen::new(style, roast);
    let mut terminal = ratatui::try_init()?;
    let mut redraw = true;
    let result = (|| -> Result<()> {
        loop {
            if !screen.paused {
                match samples.try_recv() {
                    Ok(d) => {
                        screen.update(d);
                        redraw = true;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => anyhow::bail!("measuring stopped unexpectedly"),
                }
            }
            if std::mem::take(&mut redraw) {
                terminal.draw(|f| screen.draw(f))?;
            }
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            redraw = true; // for a key as well as for a new window size
            let Event::Key(key) = event::read()? else { continue };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let count = screen.latest.as_ref().map_or(0, |d| d.causes.len());
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                KeyCode::Down | KeyCode::Char('j') => screen.selected = (screen.selected + 1).min(count.saturating_sub(1)),
                KeyCode::Up | KeyCode::Char('k') => screen.selected = screen.selected.saturating_sub(1),
                KeyCode::Char('r') => screen.roast = !screen.roast,
                KeyCode::Char(' ') => screen.paused = !screen.paused,
                KeyCode::Char('f') | KeyCode::Enter => {
                    let fix = screen.latest.as_ref().and_then(|d| d.causes.get(screen.selected)?.fix.clone());
                    if let Some(fix) = fix {
                        // Questions are asked on the normal screen, so the answers stay in the scrollback.
                        ratatui::try_restore()?;
                        if demo_mode {
                            println!("\n  This is the demo laptop, so there is nothing to fix.");
                        } else if let Err(e) = act::offer(&fix, &screen.style) {
                            println!("  {e:#}");
                        }
                        println!("\n  Press Enter to go back.");
                        std::io::stdin().read_line(&mut String::new())?;
                        terminal = ratatui::try_init()?;
                    }
                }
                _ => {}
            }
        }
    })();
    ratatui::try_restore()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn draw(width: u16, height: u16, snaps: Vec<Snapshot>) -> String {
        let mut screen = Screen::new(Style::plain(80), false);
        for s in snaps {
            screen.update(Diagnosis::new(s, &Config::default()));
        }
        let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
        t.draw(|f| screen.draw(f)).unwrap();
        t.backend().to_string()
    }

    #[test]
    fn shows_the_problem_at_any_size() {
        for (w, h) in [(100, 40), (80, 24), (60, 20), (20, 5), (1, 1)] {
            let text = draw(w, h, vec![demo::tired()]);
            assert!(w < 60 || text.contains("Chrome uses 6.2 GB"), "{w}x{h}\n{text}");
        }
        assert!(draw(90, 30, vec![demo::healthy(Os::Linux)]).contains("Nothing is slowing"));
        assert!(draw(90, 30, vec![]).contains("Watching"));
    }

    #[test]
    fn full_screen_looks_right() {
        insta::assert_snapshot!(draw(100, 34, (0..40).map(|t| wobble(demo::tired(), t)).collect()));
    }
}
