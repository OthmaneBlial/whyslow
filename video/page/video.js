// Draws the video at any moment: render(seconds) sets every style from the time alone, so frames can be made in any order.
import * as T from "../timeline.mjs";
import { ansiLines } from "../lib/ansi.mjs";

const format = new URLSearchParams(location.search).get("format") ?? "wide";
const tall = format === "tall";
const loop = format === "loop";
document.body.className = format;
const [W, H] = tall ? [1080, 1920] : loop ? [1200, 750] : [1920, 1080];

const $ = (selector) => document.querySelector(selector);
const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x));
const mix = (a, b, x) => a + (b - a) * x;
const part = (t, from, length) => clamp((t - from) / length);
const out = (x) => 1 - (1 - x) ** 4;
const inOut = (x) => (x < 0.5 ? 4 * x ** 3 : 1 - (2 - 2 * x) ** 3 / 2);
const pop = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : 1 + 2.2 * (x - 1) ** 3 + 1.2 * (x - 1) ** 2);
/** Follows a list of [time, value] targets, taking `length` seconds to reach each. */
const glide = (targets, t, length) =>
  targets.slice(1).reduce((value, [at, to], i) => value + (to - targets[i][1]) * inOut(part(t, at, length)), targets[0][1]);
const show = (element, visible) => ((element.style.visibility = visible ? "visible" : "hidden"), visible);
const during = ([from, to], t) => t >= from && t < to;
const wordSpans = (text) => {
  let marked = false;
  return text.split(" ").map((word) => {
    marked ||= word.startsWith("*");
    const span = document.createElement("span");
    span.innerHTML = marked ? `<b>${word.replaceAll("*", "")}</b>` : word;
    if (word.endsWith("*")) marked = false;
    return span;
  });
};
const rise = (element, x, distance = 40) => {
  element.style.opacity = clamp(x * 2.5);
  element.style.transform = `translateY(${(1 - out(x)) * distance}px)`;
};

// ---- What whyslow printed (recorded by capture.py) ----

const captures = await (await fetch(`../captures/${tall ? "tall" : "wide"}.json`)).json();
const wide = await (await fetch("../captures/wide.json")).json();
const plain = (text) => text.replace(/\x1b\[[\d;]*m/g, "");
const wideText = plain(wide.fix);
const find = (pattern) => wideText.match(pattern).slice(1);
const [before] = find(/Before\s+[█░]+\s+(\d+)\/100/).map(Number);
const [after, afterVerdict] = find(/After\s+[█░]+\s+(\d+)\/100\s+(.+)/);
const freed = plain(wide.fix).replace(/\s+/g, " ").match(/Freed (\S+ GB) of (memory), (\S+ cores) and (\S+ GB) of (disk)/).slice(1);
const roastText = plain(wide.roast).split("\n");
const roasts = [1, 3].map((n) => {
  const line = roastText.findIndex((text) => text.startsWith(`  ${n}  `));
  return { about: roastText[line].slice(5).split("  ")[0], words: roastText[line + 1].trim() };
});

// ---- Terminal ----

const timing = loop ? T.LOOP : { typing: [], score: T.SCORE, causes: T.CAUSES, keys: T.FIX_KEYS };
const raw = captures.fix.replace(/\n+$/, "").split("\n");
const html = ansiLines(raw.join("\n"));
const lines = [{ html: `<span style="color:var(--fog)">$</span> `, at: 0 }];
{
  const [from, to] = timing.score;
  let key = 0;
  let at = from - 0.15;
  let rest = 0;
  raw.forEach((text, i) => {
    const words = plain(text);
    if (words.includes("Before  ")) at = loop ? at + 0.35 : Infinity; // the film shows it bigger
    const line = { html: html[i], text: words, at };
    if (words.includes("/100 slow")) {
      line.score = true;
      at = to + 0.15;
      rest = i;
    } else if (rest && key === 0 && !words.includes("Fix something?")) {
      line.at = at = to + 0.15 + (i - rest) * 0.03;
    }
    const echo = /( is\. |\[y\/N\] )\S$/.test(words);
    if (echo) {
      const cut = html[i].lastIndexOf(words.at(-1));
      const start = html[i].endsWith("</span>") ? html[i].lastIndexOf("<span") : cut;
      line.html = html[i].slice(0, start);
      line.echo = { html: `<span style="color:var(--marmalade);font-weight:700">${words.at(-1)}</span>`, at: timing.keys[key].at };
      at = timing.keys[key].at + (key % 2 ? 0.22 : 0.06);
      key++;
    }
    lines.push(line);
  });
}
const list = $("#terminal .lines");
for (const line of lines) {
  line.element = document.createElement("div");
  list.append(line.element);
}
const viewHeight = () => $("#terminal .view").clientHeight;
let blocks = [];
let scrolls = [];
function measure() {
  for (const line of lines) line.element.innerHTML = line.html + (line.echo?.html ?? "");
  const top = (i) => lines[i]?.element.offsetTop ?? list.offsetHeight;
  const headline = (n) => lines.findIndex((line) => line.text?.startsWith(`  ${n}  `));
  blocks = [1, 2, 3].map((n) => [headline(n), headline(n + 1) - 1]);
  scrolls = [[0, -14]];
  blocks.forEach(([from, to], i) => {
    const middle = (top(from) + top(to)) / 2 - viewHeight() / 2;
    scrolls.push([timing.causes[i], Math.max(-14, middle)]);
  });
  const settled = timing.causes[2] + (loop ? 1.15 : 2.75);
  const follow = new Map();
  lines.forEach((line, i) => {
    if ((line.at > timing.score[1] + 3 && line.at < Infinity) || line.text?.includes("Fix something?")) follow.set(Math.max(line.at, settled), top(i + 1) + 26 - viewHeight());
  });
  scrolls.push(...[...follow].sort((a, b) => a[0] - b[0]));
}
function terminal(t) {
  const [from, to] = timing.score;
  const settled = timing.causes[2] + (loop ? 1.15 : 2.75);
  const weights = timing.causes.map((at, i) => part(t, at, 0.35) - part(t, timing.causes[i + 1] ?? settled, 0.35));
  const total = weights.reduce((a, b) => a + b);
  lines.forEach((line, i) => {
    const visible = t >= line.at;
    let content = visible ? line.html : "";
    if (i === 0) content += loop ? "whyslow".slice(0, timing.typing.filter((at) => t >= at).length) + (t < from - 0.3 && t % 0.8 < 0.5 ? "<u></u>" : "") : "whyslow";
    if (visible && line.score && t < to) {
      const value = Math.round(before * out(part(t, from, to - from)));
      const filled = Math.round((value / 100) * 30);
      const color = value >= 75 ? "tomato" : value >= 50 ? "marmalade" : value >= 20 ? "honey" : "mint";
      content = `  <span style="color:var(--${color})">${"█".repeat(filled)}</span><span style="color:var(--fog)">${"░".repeat(30 - filled)}</span>  <span style="color:var(--${color});font-weight:700">${value}/100</span>`;
    }
    if (line.echo && t >= line.echo.at) content += line.echo.html;
    if (line.element.innerHTML !== content && line.shown !== content) line.element.innerHTML = line.shown = content;
    const focus = weights.reduce((sum, weight, n) => sum + (i >= blocks[n][0] && i <= blocks[n][1] ? weight : 0), 0);
    line.element.style.opacity = 1 - 0.78 * (total - focus);
  });
  list.style.transform = `translateY(${-glide(scrolls, t, loop ? 0.25 : 0.5)}px)`;
}

// ---- Scenes ----

const dialogs = Array.from({ length: T.GHOSTS }, (_, i) => {
  const dialog = document.createElement("div");
  dialog.className = "dialog";
  dialog.innerHTML = `<header><span>System message</span><span>×</span></header><p>Your computer is slow.</p><span class="ok">OK</span>`;
  $("#hook").append(dialog);
  return dialog;
});
function hook(t) {
  const [w, h] = [dialogs[0].offsetWidth, dialogs[0].offsetHeight];
  dialogs.forEach((dialog, i) => {
    const u = i / (T.GHOSTS - 1);
    const x = mix(50, W - w - 50, 0.5 - 0.5 * Math.cos(Math.PI * (tall ? 4 : 2) * u + 0.1));
    const y = tall ? mix(170, 1010, u) : mix(40, H - h - 150, 0.5 - 0.5 * Math.cos(Math.PI * 1.55 * u));
    dialog.style.transform = `translate(${x}px, ${y}px)`;
    show(dialog, t >= T.ghostAt(i));
  });
}

const names = "kernel_task launchd WindowServer mds_stores chrome_helper node trustd distnoted chrome_helper cfprefsd bluetoothd docker-proxy chrome_helper syslogd containerd python3 logd chrome_helper updater sharingd electron coreaudiod chrome_helper gitstatusd".split(" ");
const random = (n) => (Math.sin(n * 127.1) * 43758.5453) % 1;
const row = (n) => {
  const r = Math.abs(random(n));
  const cell = (value, width) => String(value).padStart(width);
  const cells = `${cell(100 + ((n * 37) % 900) + (n % 7) * 1000, 6)}  ${names[(n * 7) % names.length].padEnd(16)}${cell((r * 9).toFixed(1), 6)}${cell((Math.abs(random(n + 0.5)) * 400).toFixed(0) + "M", 7)}`;
  return tall ? cells + cell("S", 4) : `${cells}   ${cell(`${n % 24}:${String((n * 13) % 60).padStart(2, "0")}.${String((n * 29) % 100).padStart(2, "0")}`, 8)}  S   ${n % 3 ? "you " : "root"}    /usr/libexec/${names[(n * 7) % names.length]} --type=${n % 2 ? "renderer" : "utility"}`;
};
function wall(t, from) {
  const slow = Math.floor((t - from) * 9) / 9; // a slideshow, because the computer is slow
  const first = Math.floor(slow * 14);
  $("#wall pre").textContent = Array.from({ length: Math.ceil(H / 46) + 1 }, (_, i) => row(first + i)).join("\n");
  $("#wall .shade").style.opacity = 0.86 * part(slow, 1.35, 0.5);
  const [many, none] = $("#wall .big").children;
  rise(many, part(t, from + 1.75, 0.5));
  rise(none, part(t, from + 3.85, 0.4));
}

function type(t) {
  const typed = T.TYPING.filter((at) => t >= at).length;
  $("#type span").textContent = "whyslow".slice(0, typed);
  $("#type u").style.opacity = typed === 7 && (t - T.TYPING[6]) % 0.7 > 0.4 ? 0 : 1;
  const push = 1 + 0.012 * typed + 0.03 * part(t, T.TYPING[6], 1.3);
  const zoom = inOut(part(t, T.ENTER + 0.05, 0.45));
  const p = $("#type p");
  const box = list.getBoundingClientRect();
  p.style.transform = `translate(${mix(0, (tall ? 48 : 146) - p.offsetLeft, zoom)}px, ${mix(0, (tall ? 654 : 130) - p.offsetTop, zoom)}px) scale(${mix(push, (tall ? 32.5 : 33) / parseFloat(getComputedStyle(p).fontSize), zoom)})`;
  return zoom;
}

const captions = T.CAPTIONS.map((caption) => ({ ...caption, words: wordSpans(caption.text) }));
let shownCaption;
function caption(t) {
  const current = captions.find((c) => t >= c.at && t < c.until);
  if (shownCaption !== current) $("#caption").replaceChildren(...(current?.words ?? []));
  shownCaption = current;
  current?.words.forEach((word, i) => rise(word, part(t, current.at + i * 0.07, 0.4), 30));
}

function keys(t) {
  const pressed = T.FIX_KEYS.filter((k) => t >= k.at - 0.08);
  const pair = pressed.slice(pressed.length - (pressed.length % 2 || 2));
  const holder = $("#keys");
  while (holder.children.length < 2) holder.append(document.createElement("span"));
  [...holder.children].forEach((cap, i) => {
    const key = pair[i];
    if (!show(cap, !!key)) return;
    const age = t - key.at;
    cap.textContent = key.key;
    cap.style.background = key.key === "y" && age > 0 ? "var(--mint)" : "";
    cap.style.transform = `scale(${age < 0 ? mix(1.3, 0.9, part(age, -0.08, 0.08)) : mix(0.9, 1, pop(part(age, 0, 0.25)))})`;
  });
}

$("#after .verdict").textContent = `Verdict: ${afterVerdict}.`;
$("#after ul").innerHTML = `<li>${freed[0]}<small>of memory back</small></li><li>${freed[2]}<small>free again</small></li><li>${freed[3]}<small>of disk cleared</small></li>`;
function afterwards(t, from) {
  const x = inOut(part(t, from + 0.35, 1.25));
  const value = Math.round(mix(before, after, x));
  const color = `var(--${value >= 75 ? "tomato" : value >= 50 ? "marmalade" : value >= 20 ? "honey" : "mint"})`;
  $("#after .number").textContent = value;
  $("#after .number").style.color = color;
  $("#after .bar i").style.cssText = `width:${mix(before, after, x)}%;background:${color}`;
  rise($("#after .verdict"), part(t, from + 1.6, 0.4), 24);
  [...$("#after ul").children].forEach((li, i) => rise(li, part(t, T.STATS[i], 0.35), 60));
}

const roastWords = roasts.map((roast) => wordSpans(roast.words));
let shownRoast;
function roast(t) {
  const n = t >= T.ROASTS[1] ? 1 : 0;
  if (shownRoast !== n) $("#roast p").replaceChildren(...roastWords[n]);
  shownRoast = n;
  $("#roast small").textContent = `# ${roasts[n].about}`;
  roastWords[n].forEach((word, i) => rise(word, part(t, T.ROASTS[n] + i * 0.085, 0.3), 30));
}

$("#end code").textContent = tall
  ? "curl -fsSL \\\n  othmaneblial.github.io/whyslow/install.sh | sh"
  : "curl -fsSL https://othmaneblial.github.io/whyslow/install.sh | sh";
function end(t, from) {
  $("#end .brand svg").style.transform = `translateX(${(1 - out(part(t, from, 0.7))) * -500}px)`;
  rise($("#end h1"), part(t, from + 0.1, 0.5), 80);
  rise($("#end .tagline"), part(t, from + 0.5, 0.4));
  rise($("#end code"), part(t, from + 1.5, 0.4));
  rise($("#end .star"), part(t, from + 2.5, 0.4));
  const star = $("#end .star svg");
  const full = part(t, from + 3.5, 0.3);
  star.style.transform = `rotate(${72 * out(part(t, from + 3.5, 0.6))}deg) scale(${1 + 0.35 * Math.sin(Math.PI * full)})`;
  star.style.cssText += `;fill:${full > 0 ? "var(--honey)" : "transparent"};stroke:var(--honey);stroke-width:1.8;stroke-linejoin:round`;
}

function trail(t, onColour) {
  const duration = loop ? T.LOOP.duration : T.DURATION;
  const done = loop ? t / duration : T.progress(t) / T.progress(duration);
  const steps = loop ? t : T.progress(t) * 2;
  const width = $("#trail svg").clientWidth;
  const x = mix(-width * 0.3, W - width - (tall ? 40 : 60), done);
  const squeeze = Math.sin(steps * Math.PI * (loop ? 3 : 1));
  $("#trail svg").style.transform = `translateX(${x}px) scale(${1 + 0.06 * squeeze}, ${1 - 0.05 * squeeze})`;
  const pace = loop ? (t < 10.8 ? 0.5 : 1) : T.speed(t);
  const color = onColour ? "ink" : pace < 0.6 ? "tomato" : pace < 0.8 ? "marmalade" : pace < 1 ? "honey" : "mint";
  $("#trail i").style.cssText = `width:${x + width * 0.5}px;background:var(--${color})`;
}

window.render = (t) => {
  if (loop) {
    show($("#terminal"), true);
    terminal(t);
    trail(t);
    return true;
  }
  const S = T.SCENES;
  if (show($("#hook"), during(S.hook, t))) hook(t);
  else dialogs.forEach((dialog) => show(dialog, false));
  if (show($("#why"), during(S.why, t))) $("#why p").style.transform = `scale(${1 + 0.05 * part(t, S.why[0], 1.8) + 0.25 * (1 - out(part(t, S.why[0], 0.25)))})`;
  if (show($("#wall"), during(S.wall, t))) wall(t, S.wall[0]);
  const zoom = show($("#type"), during(S.type, t)) ? type(t) : 1;
  if (show($("#terminal"), t >= T.ENTER + 0.25 && t < S.report[1])) {
    $("#terminal").style.opacity = part(t, T.ENTER + 0.25, 0.25);
    terminal(t);
    lines[0].element.style.opacity = t < S.type[1] ? 0 : lines[0].element.style.opacity;
  }
  if (!show($("#keys"), t >= T.FIX_KEYS[0].at - 0.08 && t < S.report[1])) for (const cap of $("#keys").children) show(cap, false);
  else keys(t);
  if (show($("#after"), during(S.after, t))) afterwards(t, S.after[0]);
  if (show($("#roast"), during(S.roast, t))) roast(t);
  if (show($("#promise"), during(S.promise, t))) [...$("#promise").children].forEach((p, i) => rise(p, part(t, T.PROMISES[i], 0.35), 70));
  if (show($("#end"), t >= S.end[0])) end(t, S.end[0]);
  caption(t);
  trail(t, during(S.why, t) || during(S.roast, t));
  return true;
};

await document.fonts.load("800 90px Bricolage");
await document.fonts.load("500 90px Bricolage");
await document.fonts.load("700 30px Mono");
await document.fonts.load("400 30px Mono");
measure();
window.ready = true;
