// When everything happens, in seconds. The picture (page/video.js) and the sound (audio.mjs) both read this file.

export const DURATION = 58.5;

// The video is slow until it gets fixed: music, snail and motion run at half speed and speed up with every "y".
export const FIX_KEYS = [
  { at: 28.6, key: "1" },
  { at: 29.4, key: "y" },
  { at: 30.2, key: "3" },
  { at: 30.8, key: "y" },
  { at: 31.4, key: "2" },
  { at: 32.0, key: "y" },
];
const SPEEDS = [
  [0, 0.5],
  [29.5, 0.5],
  [30.0, 0.66],
  [30.9, 0.66],
  [31.4, 0.82],
  [32.1, 0.82],
  [32.7, 1],
];
export function speed(t) {
  for (let i = SPEEDS.length - 1; i >= 0; i--) {
    const [from, value] = SPEEDS[i];
    if (t < from) continue;
    const next = SPEEDS[i + 1];
    return next ? value + (next[1] - value) * ((t - from) / (next[0] - from)) : value;
  }
  return SPEEDS[0][1];
}

/** How far the music and the snail have got: the speed, added up. */
export function progress(t) {
  let sum = 0;
  for (let i = 0; i < SPEEDS.length; i++) {
    const from = SPEEDS[i][0];
    if (t <= from) break;
    const to = Math.min(t, SPEEDS[i + 1]?.[0] ?? t);
    sum += (to - from) * ((speed(from) + speed(to)) / 2);
  }
  return sum;
}

export const SCENES = {
  hook: [0, 2.15],
  why: [2.15, 3.95],
  wall: [3.95, 9.4],
  type: [9.4, 12.75],
  report: [12.75, 33],
  after: [33, 39],
  roast: [39, 45],
  promise: [45, 51],
  end: [51, DURATION],
};

// "whyslow", then Enter.
export const TYPING = [9.95, 10.12, 10.33, 10.47, 10.66, 10.8, 10.98];
export const ENTER = 12.3;
export const SCORE = [13.0, 14.6];
export const CAUSES = [15.9, 21.1, 23.7];
export const ROASTS = [39.4, 42.75];
export const PROMISES = [45.25, 46.25, 47.25, 48.5];
export const STATS = [35, 35.5, 36];
export const GHOSTS = 46;
export const ghostAt = (i) => 1.45 * (i / GHOSTS) + 0.1 * Math.floor(i / 9);

// Spoken lines. The audio is in voice/<id>.flac, made by voice.py from script.json.
// "caption" is what the screen says; *stars* mark the words in colour. No caption: the scene shows the words itself.
export const VOICE = [
  { id: "slow", at: 0.3 },
  { id: "why", at: 2.3 },
  { id: "problem", at: 4.0 },
  { id: "answers", at: 9.75, caption: "It just tells you. In *plain English.*", from: 10.9, until: 12.75 },
  { id: "cause1", at: 15.95, caption: "*Chrome* holds 6 GB, so your disk plays memory.", until: 21.1 },
  { id: "cause2", at: 21.3, caption: "That disk is *almost full.*", until: 23.7 },
  { id: "cause3", at: 23.85, caption: "And *Docker* burns two cores.", until: 26.5 },
  { id: "fix", at: 26.6, caption: "Every cause comes with a *fix.*", until: 28.5 },
  { id: "freed", at: 33.9 },
  { id: "roast", at: 39.25 },
  { id: "promise", at: 45.2 },
  { id: "end", at: 51.5 },
];
export const CAPTIONS = [
  { at: 13.1, until: 15.9, text: "Diagnosis in about a *second.*" },
  ...VOICE.filter((v) => v.caption).map((v) => ({ at: v.from ?? v.at, until: v.until, text: v.caption })),
  { at: 28.5, until: 33, text: "Press a number. *Say yes.* Done." },
];

// The 15 second loop for the README: the same terminal, without the film around it.
export const LOOP = {
  duration: 15,
  typing: [0.35, 0.47, 0.6, 0.7, 0.82, 0.93, 1.05],
  score: [1.6, 2.6],
  causes: [3.7, 5.4, 6.8],
  keys: [8.2, 8.7, 9.3, 9.7, 10.2, 10.6].map((at, i) => ({ at, key: "1y3y2y"[i] })),
};
