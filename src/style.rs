//! Colours, bars and line wrapping for the terminal.

use std::io::IsTerminal;

/// The brand palette, shared with the card, the website and the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Cream,
    /// Accent, and high severity.
    Marmalade,
    /// Critical severity.
    Tomato,
    /// Medium severity.
    Honey,
    /// Good news and fixes.
    Mint,
    /// Secondary text and low severity.
    Fog,
}

impl Color {
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Color::Cream => (0xF5, 0xEB, 0xDD),
            Color::Marmalade => (0xFF, 0x8B, 0x3D),
            Color::Tomato => (0xFF, 0x5D, 0x52),
            Color::Honey => (0xFF, 0xC2, 0x4B),
            Color::Mint => (0x6F, 0xE0, 0xB2),
            Color::Fog => (0x8C, 0xA5, 0xA3),
        }
    }
    pub fn hex(self) -> String {
        let (r, g, b) = self.rgb();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
    /// Closest entries of the 256-colour and 16-colour palettes.
    fn fallback(self) -> (u8, u8) {
        match self {
            Color::Cream => (255, 39),
            Color::Marmalade => (209, 33),
            Color::Tomato => (203, 31),
            Color::Honey => (221, 33),
            Color::Mint => (79, 32),
            Color::Fog => (109, 90),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    None,
    Basic,
    Indexed,
    True,
}

#[derive(Debug, Clone, Copy)]
pub struct Style {
    depth: Depth,
    /// Only characters every terminal and screen reader can handle.
    pub ascii: bool,
    pub width: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum When {
    Auto,
    Always,
    Never,
}

impl Style {
    /// `--plain`: no colour, no box characters.
    pub fn plain(width: usize) -> Style {
        Style { depth: Depth::None, ascii: true, width }
    }

    pub fn detect(plain: bool, when: When) -> Style {
        let width = ratatui::crossterm::terminal::size().map_or(80, |(w, _)| w as usize).clamp(48, 100);
        if plain {
            return Style::plain(width);
        }
        let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        let term = std::env::var("TERM").unwrap_or_default();
        let color = match when {
            When::Always => true,
            When::Never => false,
            When::Auto => std::io::stdout().is_terminal() && !set("NO_COLOR") && term != "dumb" && ansi_works(),
        };
        let truecolor = std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit") || set("WT_SESSION");
        let depth = match () {
            _ if !color => Depth::None,
            _ if truecolor || when == When::Always => Depth::True,
            _ if term.contains("256") || cfg!(windows) => Depth::Indexed,
            _ => Depth::Basic,
        };
        Style { depth, ascii: term == "linux" || term == "dumb", width }
    }

    pub fn paint(&self, color: Color, text: impl AsRef<str>) -> String {
        self.wrap_code(&self.code(color), text.as_ref())
    }
    pub fn bold(&self, color: Color, text: impl AsRef<str>) -> String {
        self.wrap_code(&format!("1;{}", self.code(color)), text.as_ref())
    }
    pub fn dim(&self, text: impl AsRef<str>) -> String {
        self.paint(Color::Fog, text)
    }

    /// The same colour for the `--watch` screen.
    pub fn tui(&self, color: Color) -> ratatui::style::Color {
        let (r, g, b) = color.rgb();
        match self.depth {
            Depth::True => ratatui::style::Color::Rgb(r, g, b),
            Depth::None => ratatui::style::Color::Reset,
            _ => ratatui::style::Color::Indexed(color.fallback().0),
        }
    }

    fn code(&self, color: Color) -> String {
        let (r, g, b) = color.rgb();
        let (indexed, basic) = color.fallback();
        match self.depth {
            Depth::True => format!("38;2;{r};{g};{b}"),
            Depth::Indexed => format!("38;5;{indexed}"),
            _ => basic.to_string(),
        }
    }
    fn wrap_code(&self, code: &str, text: &str) -> String {
        if self.depth == Depth::None { text.to_string() } else { format!("\x1b[{code}m{text}\x1b[0m") }
    }

    /// A filled bar, `width` cells wide.
    pub fn bar(&self, percent: f64, width: usize, color: Color) -> String {
        let (full, empty) = if self.ascii { ("#", "-") } else { ("█", "░") };
        let filled = ((percent / 100.0 * width as f64).round() as usize).min(width);
        format!("{}{}", self.paint(color, full.repeat(filled)), self.dim(empty.repeat(width - filled)))
    }
    pub fn bullet(&self) -> &'static str {
        if self.ascii { "-" } else { "·" }
    }
    pub fn arrow(&self) -> &'static str {
        if self.ascii { "->" } else { "→" }
    }
}

/// Old Windows consoles need to be told to understand colour codes.
fn ansi_works() -> bool {
    #[cfg(windows)]
    return ratatui::crossterm::ansi_support::supports_ansi();
    #[cfg(not(windows))]
    true
}

/// Breaks text into lines of at most `width` characters, at spaces.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_draws() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("unbreakable", 3), ["unbreakable"]);
        assert_eq!(Style::plain(80).bar(50.0, 4, Color::Mint), "##--");
        assert_eq!(Style::plain(80).bar(900.0, 4, Color::Mint), "####");
    }
}
