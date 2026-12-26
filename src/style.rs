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
    /// Darker versions that can be read on a white terminal.
    fn on_light(self) -> (u8, u8, u8) {
        match self {
            Color::Cream => (0x0C, 0x1A, 0x1B),
            Color::Marmalade => (0xB0, 0x48, 0x00),
            Color::Tomato => (0xC2, 0x24, 0x1A),
            Color::Honey => (0x8A, 0x60, 0x00),
            Color::Mint => (0x00, 0x73, 0x4C),
            Color::Fog => (0x5A, 0x6E, 0x6C),
        }
    }
    /// Closest entries of the 256-colour palette (on dark, on light) and of the 16-colour palette.
    fn fallback(self) -> (u8, u8, u8) {
        match self {
            Color::Cream => (255, 234, 7),
            Color::Marmalade => (209, 130, 3),
            Color::Tomato => (203, 160, 1),
            Color::Honey => (221, 94, 3),
            Color::Mint => (79, 29, 2),
            Color::Fog => (109, 242, 8),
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
    /// Dark text on a light background.
    light: bool,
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
        Style { depth: Depth::None, light: false, ascii: true, width }
    }

    pub fn detect(plain: bool, when: When) -> Style {
        let wanted = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok());
        let width = wanted.or(ratatui::crossterm::terminal::size().ok().map(|(w, _)| w as usize)).unwrap_or(80).clamp(48, 100);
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
        // Unless told otherwise: a pipe, or Windows, where terminals start out dark.
        let ask = color && cfg!(unix) && std::io::stdout().is_terminal();
        let light = if ask { light_background() } else { Some(false) };
        let depth = match () {
            _ if !color => Depth::None,
            // These colours follow the theme of the terminal, whatever it is.
            _ if light.is_none() => Depth::Basic,
            _ if truecolor || when == When::Always => Depth::True,
            _ if term.contains("256") || cfg!(windows) => Depth::Indexed,
            _ => Depth::Basic,
        };
        Style { depth, light: light == Some(true), ascii: term == "linux" || term == "dumb", width }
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
        use ratatui::style::Color::*;
        let (r, g, b) = if self.light { color.on_light() } else { color.rgb() };
        let (on_dark, on_light, basic) = color.fallback();
        match self.depth {
            // Plain text looks best in the colour the reader chose for it.
            _ if color == Color::Cream => Reset,
            Depth::None => Reset,
            Depth::True => Rgb(r, g, b),
            Depth::Indexed => Indexed(if self.light { on_light } else { on_dark }),
            Depth::Basic => Indexed(basic),
        }
    }

    fn code(&self, color: Color) -> String {
        match self.tui(color) {
            ratatui::style::Color::Rgb(r, g, b) => format!("38;2;{r};{g};{b}"),
            ratatui::style::Color::Indexed(n @ 0..=7) => (30 + n).to_string(),
            ratatui::style::Color::Indexed(n @ 8..=15) => (82 + n).to_string(),
            ratatui::style::Color::Indexed(n) => format!("38;5;{n}"),
            _ => "39".into(),
        }
    }
    fn wrap_code(&self, code: &str, text: &str) -> String {
        if self.depth == Depth::None { text.to_string() } else { format!("\x1b[{code}m{text}\x1b[0m") }
    }

    /// Breaks coloured lines that are too long for the terminal, at spaces, and indents what follows.
    pub fn fit(&self, text: &str) -> String {
        let mut out = String::new();
        for line in text.split_inclusive('\n') {
            let indent = line.len() - line.trim_start_matches(' ').len();
            let (mut column, mut in_code, mut hang) = (0, false, 0);
            // Where the current row could break: position in `out`, and how much of the row that keeps.
            let mut space = None;
            for (i, c) in line.char_indices() {
                out.push(c);
                match c {
                    '\x1b' => in_code = true,
                    'm' if in_code => in_code = false,
                    '\n' => {}
                    _ if in_code => {}
                    _ => {
                        if column == indent && !c.is_alphanumeric() {
                            hang = 2; // text after a bullet or an arrow stays in line
                        }
                        if c == ' ' && i >= indent {
                            space = Some((out.len() - 1, column));
                        }
                        column += 1;
                        if let Some((at, kept)) = space.filter(|_| column > self.width && c != ' ') {
                            out.replace_range(at..=at, &format!("\n{}", " ".repeat(indent + hang)));
                            column = column - kept - 1 + indent + hang;
                            space = None;
                        }
                    }
                }
            }
        }
        out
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

/// Asks the terminal for its background colour. `None` if it doesn't say.
#[cfg(unix)]
fn light_background() -> Option<bool> {
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    let mut tty = std::fs::File::options().read(true).write(true).open("/dev/tty").ok()?;
    let fd = tty.as_raw_fd();
    // SAFETY: plain calls on a descriptor that `tty` keeps open. `termios` is only used after tcgetattr filled it.
    let old = unsafe {
        let mut old: libc::termios = std::mem::zeroed();
        // A background job would be stopped for changing the terminal.
        if libc::tcgetpgrp(fd) != libc::getpgrp() || libc::tcgetattr(fd, &mut old) != 0 {
            return None;
        }
        old
    };
    let mut raw = old;
    raw.c_lflag &= !(libc::ICANON | libc::ECHO);
    raw.c_cc[libc::VMIN] = 0;
    raw.c_cc[libc::VTIME] = 5; // give up after half a second of silence
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) };
    let mut answer = vec![];
    // Every terminal answers the second question, so there is no waiting for those that ignore the first.
    if tty.write_all(b"\x1b]11;?\x07\x1b[c").is_ok() {
        let mut buffer = [0; 64];
        while let Ok(n @ 1..) = tty.read(&mut buffer) {
            answer.extend_from_slice(&buffer[..n]);
            if answer.ends_with(b"c") && answer.windows(3).any(|w| w == b"\x1b[?") {
                break;
            }
        }
    }
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &old) };
    is_light(&String::from_utf8_lossy(&answer))
}
#[cfg(not(unix))]
fn light_background() -> Option<bool> {
    Some(false)
}

/// Reads "...]11;rgb:ffff/ffff/ffff...", with one to four digits per colour.
#[cfg(any(unix, test))]
fn is_light(answer: &str) -> Option<bool> {
    let colors = answer.split_once("]11;")?.1.split_once(':')?.1;
    let mut parts = colors.split('/').map(|p| {
        let digits: String = p.chars().take_while(char::is_ascii_hexdigit).take(4).collect();
        let most = 16f64.powi(digits.len() as i32) - 1.0;
        Some(u32::from_str_radix(&digits, 16).ok()? as f64 / most)
    });
    let (r, g, b) = (parts.next()??, parts.next()??, parts.next()??);
    Some(0.299 * r + 0.587 * g + 0.114 * b > 0.5)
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
    fn terminals_say_how_bright_they_are() {
        assert_eq!(is_light("\x1b]11;rgb:ffff/ffff/ffff\x07\x1b[?1;2c"), Some(true));
        assert_eq!(is_light("\x1b]11;rgb:1e/1e/2e\x1b\\\x1b[?62;c"), Some(false));
        assert_eq!(is_light("\x1b]11;rgba:fdfd/f6f6/e3e3/ffff\x07"), Some(true));
        assert_eq!(is_light("\x1b[?6c"), None);
        assert_eq!(is_light("\x1b]11;rgb:\x07"), None);
    }

    #[test]
    fn wraps_and_draws() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("unbreakable", 3), ["unbreakable"]);
        assert_eq!(Style::plain(12).fit("  one two three four\n  ok\n"), "  one two\n  three four\n  ok\n");
        assert_eq!(Style::plain(9).fit("  \x1b[1mone two\x1b[0m "), "  \x1b[1mone two\x1b[0m ");
        assert_eq!(Style::plain(8).fit("  \x1b[1mone two\x1b[0m"), "  \x1b[1mone\n  two\x1b[0m");
        assert_eq!(Style::plain(8).fit("- one two"), "- one\n  two");
        assert_eq!(Style::plain(80).bar(50.0, 4, Color::Mint), "##--");
        assert_eq!(Style::plain(80).bar(900.0, 4, Color::Mint), "####");
    }
}
