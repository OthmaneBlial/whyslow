//! `--card`: a 1200x630 picture of the diagnosis, sized for social networks.

use crate::report::{roast_line, severity_color};
use crate::score::{self, Diagnosis};
use crate::share::REPO;
use crate::snapshot::{GB, Os};
use crate::style::{Color, wrap};
use anyhow::{Context, Result};
use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};

const INK: &str = "#0C1A1B";
const TRACK: &str = "#1E3233";
const SNAIL: &str = include_str!("../assets/snail.svg");
const BOLD: &[u8] = include_bytes!("../assets/fonts/Bricolage-ExtraBold.ttf");
const REGULAR: &[u8] = include_bytes!("../assets/fonts/Bricolage-Medium.ttf");

/// Expects an anonymized diagnosis.
pub fn svg(d: &Diagnosis, roast: bool) -> String {
    let (cream, fog, marmalade) = (Color::Cream.hex(), Color::Fog.hex(), Color::Marmalade.hex());
    let color = score::color(d.score).hex();
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" font-family="Bricolage Grotesque, sans-serif">
<rect width="1200" height="630" fill="{INK}"/>
"#
    );
    let mut text = |x: f32, y: f32, size: f32, weight: u16, fill: &str, anchor: &str, s: &str| {
        out += &format!(
            "<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\" font-weight=\"{weight}\" fill=\"{fill}\" text-anchor=\"{anchor}\">{}</text>\n",
            escape(s)
        );
    };

    // The score, then the verdict beside it.
    let digits = d.score.to_string();
    text(60.0, 196.0, 190.0, 800, &color, "start", &digits);
    let score_width = digits.len() as f32 * 112.0;
    text(60.0, 240.0, 26.0, 500, &fog, "start", "out of 100 slow");
    let left = 60.0 + score_width.max(200.0) + 40.0;
    let verdict = format!("My computer is {}", d.verdict);
    let (size, per_line) = if verdict.chars().count() <= 48 { (62.0, (1140.0 - left) / 31.0) } else { (52.0, (1140.0 - left) / 26.0) };
    let lines = wrap(&verdict, per_line as usize);
    for (i, line) in lines.iter().take(3).enumerate() {
        text(left, 104.0 + i as f32 * size * 1.06, size, 800, &cream, "start", line);
    }

    // The three worst causes.
    let culprits: Vec<_> = d.culprits().take(3).collect();
    for (i, c) in culprits.iter().enumerate() {
        let y = 326.0 + i as f32 * 54.0;
        text(60.0, y, 30.0, 800, &severity_color(c.severity).hex(), "start", &(i + 1).to_string());
        let line = if roast { roast_line(c) } else { c.headline.clone() };
        text(100.0, y, 30.0, 500, &cream, "start", &shorten(&line, 74));
    }
    if culprits.is_empty() {
        text(60.0, 340.0, 34.0, 500, &Color::Mint.hex(), "start", "Nothing is slowing it down. Yes, I checked twice.");
    }

    let os = match d.snap.os {
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Windows => "Windows",
    };
    let machine = format!("{} cores, {:.0} GB, {os}", d.snap.cores(), d.snap.memory.total as f64 / GB as f64);
    text(60.0, 594.0, 24.0, 500, &fog, "start", &machine);
    text(1140.0, 594.0, 24.0, 500, &fog, "end", REPO);
    text(600.0, 594.0, 30.0, 800, &marmalade, "middle", "whyslow");

    // The snail leaves a trail as long as the score.
    let (start, end, y) = (60.0, 1140.0, 530.0);
    let nose = start + 96.0 + (end - start - 96.0) * d.score as f32 / 100.0;
    out += &format!(
        r#"<path d="M{start} {y}H{end}" stroke="{TRACK}" stroke-width="12" stroke-linecap="round"/>
<path d="M{start} {y}H{}" stroke="{color}" stroke-width="12" stroke-linecap="round"/>
<g transform="translate({} {}) scale(1)">{}</g>
</svg>
"#,
        nose - 40.0,
        nose - 90.0,
        y - 69.0,
        snail_shapes()
    );
    out
}

/// The snail without its outer `<svg>` tag, which carries the stroke defaults.
fn snail_shapes() -> String {
    let inner = SNAIL.split_once('>').and_then(|(_, rest)| rest.rsplit_once("</svg>")).map_or("", |(inner, _)| inner);
    format!(r#"<g fill="none" stroke-linecap="round" stroke-linejoin="round">{inner}</g>"#)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut cut: String = s.chars().take(max - 1).collect();
    cut.truncate(cut.trim_end().len());
    cut + "…"
}

pub fn png(svg: &str) -> Result<Vec<u8>> {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(BOLD.to_vec());
    fonts.load_font_data(REGULAR.to_vec());
    let font = usvg::FontdbResolver::new(move || fonts);
    let resolvers = usvg::Resolvers { font: &font, ..usvg::Resolvers::default() };
    let options = usvg::Options { font_family: "Bricolage Grotesque".into(), ..usvg::Options::default() };
    let tree = usvg::Tree::from_str(svg, &options, &resolvers).context("could not draw the card")?;
    let size = tree.size().to_int_size();
    let mut pixels = tiny_skia::Pixmap::new(size.width(), size.height()).context("could not draw the card")?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixels.as_mut());
    pixels.encode_png().context("could not encode the card")
}

/// Writes PNG or SVG depending on the extension. Without a path, picks a name that is still free.
pub fn save(d: &Diagnosis, roast: bool, path: Option<&Path>) -> Result<PathBuf> {
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => (1..1000)
            .map(|i| PathBuf::from(if i == 1 { "whyslow-card.png".to_string() } else { format!("whyslow-card-{i}.png") }))
            .find(|p| !p.exists())
            .context("there are too many whyslow cards in this folder")?,
    };
    let svg = svg(d, roast);
    let bytes = match path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
        Some("svg") => svg.into_bytes(),
        Some("png") => png(&svg)?,
        _ => anyhow::bail!("the card can be a .png or an .svg, not {}", path.display()),
    };
    std::fs::write(&path, bytes).with_context(|| format!("could not write {}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::{demo, share};

    #[test]
    fn draws_a_valid_picture() {
        let d = Diagnosis::new(share::anonymize(&demo::tired()), &Config::default());
        let svg = svg(&d, false);
        assert!(svg.contains(REPO) && svg.contains("47 Chrome tabs"));
        let png = png(&svg).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
    }

    #[test]
    fn escapes_and_shortens() {
        assert_eq!(escape("a<b&c"), "a&lt;b&amp;c");
        assert_eq!(shorten("hello world", 7), "hello…");
    }
}
