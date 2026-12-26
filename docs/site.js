const $ = (selector, from = document) => from.querySelector(selector);
const all = (selector, from = document) => [...from.querySelectorAll(selector)];
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const windows = /windows/i.test(navigator.userAgent);
const linux = /linux|x11/i.test(navigator.userAgent) && !/android/i.test(navigator.userAgent);

// ---- Install commands ----

if (windows) for (const box of all('[data-os="unix"] code')) box.textContent = "irm https://othmaneblial.github.io/whyslow/install.ps1 | iex";
for (const button of all(".command button")) {
  const code = $("code", button.parentElement);
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = "Copied";
      button.classList.add("done");
    } catch {
      getSelection().selectAllChildren(code); // no permission: at least select it
      button.textContent = "Selected";
    }
    setTimeout(() => {
      button.textContent = "Copy";
      button.classList.remove("done");
    }, 1800);
  });
}

const tabs = all('[role="tab"]');
function choose(tab, focus) {
  for (const other of tabs) {
    const on = other === tab;
    other.setAttribute("aria-selected", on);
    other.tabIndex = on ? 0 : -1;
    document.getElementById(other.getAttribute("aria-controls")).hidden = !on;
  }
  if (focus) tab.focus();
}
tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => choose(tab));
  tab.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (step) choose(tabs[(i + step + tabs.length) % tabs.length], true);
  });
});
if (windows) choose(tabs[2]);
else if (linux) choose(tabs[1]);

// ---- Video ----

$("#play").addEventListener("click", () => {
  const video = $("video");
  video.play().catch(() => {});
  video.focus({ preventScroll: true });
});

// ---- The dialog that leaves copies of itself behind, the way slow computers do ----

const hero = $(".hero");
const canvas = $("canvas", hero);
const dialog = $(".dialog", hero);
const pen = canvas.getContext("2d");
const place = { x: 0, y: 0 };
let stamp;

/** Draws the dialog once, so that hundreds of copies cost nothing. */
function makeStamp() {
  const scale = Math.min(devicePixelRatio, 2);
  const [w, h] = [dialog.offsetWidth, dialog.offsetHeight];
  stamp = document.createElement("canvas");
  stamp.width = w * scale;
  stamp.height = h * scale;
  const ink = "#0c1a1b";
  const c = stamp.getContext("2d");
  c.scale(scale, scale);
  c.fillStyle = "#f5ebdd";
  c.fillRect(0, 0, w, h);
  c.fillStyle = "#ff8b3d";
  c.fillRect(0, 0, w, 40);
  c.fillStyle = ink;
  c.fillRect(0, 40, w, 3);
  c.font = "700 15px Mono";
  c.fillText("System message", 17, 27);
  c.strokeStyle = ink;
  c.lineWidth = 3;
  c.strokeRect(1.5, 1.5, w - 3, h - 3);
}
function moveTo(x, y) {
  place.x = x;
  place.y = y;
  dialog.style.transform = `translate(${x}px, ${y}px)`;
}
function leaveCopy() {
  pen.drawImage(stamp, place.x, place.y, dialog.offsetWidth, dialog.offsetHeight);
}
/** The way in: a lazy curve on the free side of the page. */
function path(u) {
  const [w, h] = [dialog.offsetWidth, dialog.offsetHeight];
  const [W, H] = [hero.clientWidth, hero.clientHeight];
  const sway = 0.5 - 0.5 * Math.cos(Math.PI * 1.9 * u);
  if (W <= 1240) return [16 + (W - w - 32) * sway, H - 356 + (330 - h) * u];
  const left = Math.max(...all("h1, .command", hero).map((box) => box.getBoundingClientRect().right)) + 40;
  return [left + (W - w * 0.7 - left) * sway, 40 + (H - h - 100) * (0.5 - 0.5 * Math.cos(Math.PI * 1.2 * u))];
}
const STEPS = 34;
let run = 0;
function fall() {
  const mine = ++run;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = hero.clientWidth * scale;
  canvas.height = hero.clientHeight * scale;
  pen.scale(scale, scale);
  makeStamp();
  dialog.style.visibility = "visible";
  let i = 0;
  const step = () => {
    if (mine !== run) return;
    if (i) leaveCopy();
    moveTo(...path(i / STEPS));
    if (++i > STEPS) return;
    if (calm) step();
    else setTimeout(step, i % 9 ? 26 : 130); // it hangs now and then, of course
  };
  step();
}
let width = innerWidth;
addEventListener("resize", () => {
  if (innerWidth === width) return; // phones resize when their toolbar hides
  width = innerWidth;
  fall();
});
document.fonts.ready.then(fall);

let grip;
$(".bar", dialog).addEventListener("pointerdown", (e) => {
  run++;
  grip = { x: e.clientX - place.x, y: e.clientY - place.y };
  e.currentTarget.setPointerCapture(e.pointerId);
});
$(".bar", dialog).addEventListener("pointermove", (e) => {
  if (!grip) return;
  const [x, y] = [e.clientX - grip.x, e.clientY - grip.y];
  if (Math.hypot(x - place.x, y - place.y) < 12) return;
  leaveCopy();
  moveTo(x, y);
});
for (const end of ["pointerup", "pointercancel"]) $(".bar", dialog).addEventListener(end, () => (grip = null));

const answers = ["Still slow.", "OK doesn’t help.", "It never helped.", "Try whyslow."];
$("button", dialog).addEventListener("click", () => {
  $("p", dialog).textContent = answers[0];
  answers.push(answers.shift());
  fall();
});

// ---- Terminal ----

const terminal = $("#terminal");
const session = $("#session");
const keys = $(".keys");
const report = $("#report");
let size = "wide";
let demo;
let fixes;
let left;
let done;
let asking;

const print = (html) => session.insertAdjacentHTML("beforeend", html);
function offer(choices) {
  const focused = keys.contains(document.activeElement);
  keys.replaceChildren(
    ...choices.map(([key, label, name = ""]) => {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = label;
      button.className = name;
      if (label.length === 1) button.setAttribute("aria-label", { y: "Yes", n: "No" }[label] ?? `Fix cause ${label}`);
      button.addEventListener("click", () => press(key));
      return button;
    }),
  );
  if (focused) keys.firstChild?.focus({ preventScroll: true });
}
function ask() {
  asking = null;
  if (!left.length) return finish();
  print(`\n  <b class=c>Fix something? Press ${left.join(", ")}.</b> <span class=d>Enter leaves everything as it is.</span> `);
  offer([...left.map((n) => [n, n]), ["Enter", "Enter"]]);
}
async function finish() {
  asking = "again";
  offer([]);
  demo ??= await (await fetch("demo.json")).json();
  if (done.length) print(`\n\n${demo[size].after[[...done].sort().join("")]}\n`);
  else print("\n\n  <span class=d>Nothing was changed.</span>\n");
  offer([["again", "Start again"]]);
}
async function press(key) {
  await answer(key);
  keys.scrollIntoView({ block: "nearest", behavior: calm ? "auto" : "smooth" });
}
function answer(key) {
  if (asking === "again") return key === "again" || key === "Enter" ? start() : undefined;
  if (asking) {
    if (key !== "y" && key !== "n" && key !== "Enter") return;
    print(`<b class=o>${key === "Enter" ? "" : key}</b>\n`);
    if (key === "y") {
      done.push(asking);
      print("  <span class=g>Done. (Demo laptop: nothing on your computer was touched.)</span>\n");
    } else left.push(asking), left.sort();
    return ask();
  }
  if (key === "Enter") return finish();
  if (left.includes(key)) {
    left = left.filter((n) => n !== key);
    asking = key;
    print(`<b class=o>${key}</b>\n\n  <b class=g>→ ${fixes[key - 1]}</b>\n  <b class=c>Fix it?</b> <span class=d>[y/N]</span> `);
    offer([["y", "y", "yes"], ["n", "n"]]);
  }
}
function start() {
  fixes = report.textContent.match(/→ .+(\n {5,}\S.*)?/g).map((line) => line.slice(2).replace(/\s+/g, " "));
  left = ["1", "2", "3", "4"];
  done = [];
  session.textContent = "";
  ask();
}
terminal.addEventListener("keydown", (e) => {
  if (e.target !== terminal || e.ctrlKey || e.metaKey || e.altKey) return;
  if (e.key === "Enter" || /^[1-4yn]$/.test(e.key)) {
    e.preventDefault();
    press(e.key);
  }
});
if (innerWidth <= 760) {
  size = "tall";
  fetch("demo.json")
    .then((r) => r.json())
    .then((data) => {
      demo = data;
      report.innerHTML = demo.tall.report;
      start();
    });
} else start();

// ---- Before and after ----

const bar = $(".after .slow i + i");
if (!calm && "IntersectionObserver" in window) {
  new IntersectionObserver(([entry], observer) => {
    if (!entry.isIntersecting) return;
    observer.disconnect();
    bar.animate([{ transform: `scaleX(${91 / 14})`, background: "#ff5d52" }, { transform: "none" }], { duration: 1400, easing: "cubic-bezier(0.6, 0, 0.1, 1)" });
  }, { threshold: 0.6 }).observe($(".after .slow"));
}

// ---- Roast ----

const roasts = all("[data-roast]").map((cause) => [cause.dataset.roast, $("summary", cause).textContent]);
for (let i = roasts.length - 1; i > 1; i--) {
  const j = 1 + Math.floor(Math.random() * i);
  [roasts[i], roasts[j]] = [roasts[j], roasts[i]];
}
let next = 0;
const again = $(".roast .button");
again.hidden = false;
again.addEventListener("click", () => {
  next = (next + 1) % roasts.length;
  $(".roast blockquote").textContent = roasts[next][0];
  $(".roast p").textContent = roasts[next][1];
});
