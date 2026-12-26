// Fills the generated parts of docs/ with what whyslow really says: the demo terminal, the list of causes,
// docs/RULES.md and the video captions. Run it after changing rules, texts or the video:
//
//   cargo build --release && python3 video/capture.py target/release/whyslow && node scripts/build-site.mjs
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { ansiLines } from "../video/lib/ansi.mjs";
import { VOICE } from "../video/timeline.mjs";

process.chdir(new URL("..", import.meta.url).pathname);
const read = (path) => readFileSync(path, "utf8");
const json = (path) => JSON.parse(read(path));
const escape = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const curly = (text) => text.replace(/(\w)'(\w)/g, "$1’$2").replace(/"([^"]*)"/g, "“$1”");
const code = (text) => escape(curly(text)).replace(/`([^`]+)`/g, "<code>$1</code>");

let page = read("docs/index.html");
const fill = (name, html) => {
  const [start, end] = [`<!-- ${name} -->`, `<!-- /${name} -->`];
  const [from, to] = [page.indexOf(start), page.indexOf(end)];
  if (from < 0 || to < 0) throw new Error(`docs/index.html has no ${start}`);
  page = page.slice(0, from + start.length) + html + page.slice(to);
};

// The snail and the logo come from one drawing.
const snail = read("assets/snail.svg");
writeFileSync("docs/logo.svg", snail);
fill("snail", snail.slice(snail.indexOf(">") + 1, snail.indexOf("</svg>")).replace(/\s+/g, " ").trim());

// Terminal: short class names instead of colours.
const CLASSES = { "255,93,82": "r", "255,139,61": "o", "255,194,75": "h", "111,224,178": "g", "140,165,163": "d", "245,235,221": "c" };
const terminal = (ansi) =>
  ansiLines(ansi.replace(/\s+$/, ""))
    .join("\n")
    .replace(/<span style="color:rgb\(([\d,]+)\)(;font-weight:700)?">([^<]*)<\/span>/g, (_, rgb, bold, text) => {
      const tag = bold ? "b" : "span";
      return `<${tag} class=${CLASSES[rgb]}>${text}</${tag}>`;
    });
const demo = {};
for (const size of ["wide", "tall"]) {
  const { fix, after } = json(`video/captures/${size}.json`);
  const report = terminal(`$ whyslow\n${fix.slice(0, fix.lastIndexOf("\n", fix.indexOf("Fix something?")))}`);
  demo[size] = { report, after: Object.fromEntries(Object.entries(after).map(([keys, text]) => [keys, terminal(text)])) };
}
fill("report", demo.wide.report);
writeFileSync("docs/demo.json", JSON.stringify(demo));

// Causes.
const rules = JSON.parse(execFileSync("target/release/whyslow", ["--explain", "list", "--json"], { encoding: "utf8" }));
fill("count", String(rules.length));
fill(
  "rules",
  "\n" +
    rules
      .map((r) => `      <li><details id="${r.id}" data-roast="${escape(curly(r.roast.replace("{app}", "Chrome")))}"><summary>${code(r.title)}</summary><p>${code(r.meaning)}</p><p>${code(r.advice)}</p><p class="how">How whyslow can tell: ${code(r.detects)}</p></details></li>`)
      .join("\n") +
    "\n    ",
);
writeFileSync(
  "docs/RULES.md",
  `# All ${rules.length} causes\n\nGenerated from the program by \`scripts/build-site.mjs\`. The same texts are in \`whyslow --explain <id>\`.\nSwitch a rule off with \`ignore.rules\` in the config file, or change its threshold there (\`whyslow config\`).\n\n` +
    rules.map((r) => `## ${r.title}\n\n\`${r.id}\`\n\n${r.meaning}\n\n**What to do.** ${r.advice}\n\n**How whyslow can tell.** ${r.detects}\n`).join("\n"),
);

// Questions, once more for search engines.
const text = (html) => html.replace(/<[^>]+>/g, "").replace(/\s+/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">").trim();
const faq = page.slice(page.indexOf("<!-- faq -->"), page.indexOf("<!-- /faq -->"));
const questions = [...faq.matchAll(/<summary>(.*?)<\/summary>\s*<p>(.*?)<\/p>/gs)].map(([, q, a]) => ({ "@type": "Question", name: text(q), acceptedAnswer: { "@type": "Answer", text: text(a) } }));
fill("faq-data", `\n<script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@type": "FAQPage", mainEntity: questions })}</script>\n`);

writeFileSync("docs/index.html", page);

// Captions for the video, from the lines that are spoken in it.
const script = Object.fromEntries(json("video/script.json").map((line) => [line.id, line.text]));
const seconds = (path) => Number(execFileSync("ffprobe", ["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path], { encoding: "utf8" }));
const stamp = (t) => `00:${t.toFixed(3).padStart(6, "0")}`;
writeFileSync(
  "docs/media/captions.vtt",
  "WEBVTT\n\n" + VOICE.map(({ id, at }) => `${stamp(at)} --> ${stamp(at + seconds(`video/voice/${id}.flac`))}\n${script[id]}\n`).join("\n"),
);
console.log(`${rules.length} causes, ${questions.length} questions, index.html ${(page.length / 1000).toFixed(0)} KB, demo.json ${(JSON.stringify(demo).length / 1000).toFixed(0)} KB`);
