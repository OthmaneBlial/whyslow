// Composes the soundtrack from scratch: no samples, no licences. Mixes in the recorded voice and writes a WAV.
// The music is one tune. It drags like a tape on a dying battery until the fixes speed it up.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import * as T from "./timeline.mjs";

const RATE = 48000;
const LENGTH = Math.ceil(T.DURATION * RATE);
const TAU = Math.PI * 2;
const stereo = (seconds = T.DURATION) => [0, 1].map(() => new Float32Array(Math.ceil(seconds * RATE)));
const midi = (note) => 440 * 2 ** ((note - 69) / 12);

let seed = 7;
const noise = () => {
  seed = (seed * 1664525 + 1013904223) >>> 0;
  return seed / 2 ** 31 - 1;
};

/** Adds a sound to a track: `wave(t)` for `length` seconds, starting at `at`. */
function play(track, at, length, volume, pan, wave) {
  const start = Math.round(at * RATE);
  const [left, right] = [Math.cos(((pan + 1) * Math.PI) / 4), Math.sin(((pan + 1) * Math.PI) / 4)];
  for (let i = 0; i < length * RATE; i++) {
    const n = start + i;
    if (n < 0) continue;
    if (n >= track[0].length) return;
    const fade = Math.min(1, i / 48, (length * RATE - i) / 480);
    const value = wave(i / RATE) * volume * fade;
    track[0][n] += value * left;
    track[1][n] += value * right;
  }
}
/** A one-pole filter as a function: low-pass, or what is left over for a high-pass. */
const lowpass = (hz) => {
  const k = 1 - Math.exp((-TAU * hz) / RATE);
  let y = 0;
  return (x) => (y += k * (x - y));
};
const highpass = (hz) => {
  const low = lowpass(hz);
  return (x) => x - low(x);
};

// ---- Instruments ----

const marimba = (track, at, note, volume, pan = 0) => {
  const f = midi(note);
  play(track, at, 0.9, volume, pan, (t) => Math.sin(TAU * f * t) * Math.exp(-t * 7) + 0.35 * Math.sin(TAU * f * 3.98 * t) * Math.exp(-t * 26) + 0.1 * Math.sin(TAU * f * 9.8 * t) * Math.exp(-t * 60));
};
const bell = (track, at, note, volume, pan = 0, decay = 3.2) => {
  const f = midi(note);
  play(track, at, 2.2, volume, pan, (t) => (Math.sin(TAU * f * t) + 0.4 * Math.sin(TAU * f * 2.76 * t) * Math.exp(-t * 5) + 0.2 * Math.sin(TAU * f * 5.4 * t) * Math.exp(-t * 12)) * Math.exp(-t * decay));
};
const bass = (track, at, note, length, volume) => {
  const f = midi(note);
  play(track, at, length, volume, 0, (t) => (Math.sin(TAU * f * t) + 0.45 * Math.sin(TAU * 2 * f * t) * Math.exp(-t * 6) + 0.18 * Math.sin(TAU * 3 * f * t) * Math.exp(-t * 9)) * Math.exp(-t * 2.6));
};
const stab = (track, at, notes, volume) =>
  notes.forEach((note, i) => {
    const f = midi(note);
    const filter = lowpass(2400);
    play(track, at, 0.22, volume, (i - 1.5) * 0.35, (t) => filter(((f * t) % 1) - 0.5 + ((f * 1.004 * t) % 1) - 0.5) * Math.exp(-t * 11));
  });
const kick = (track, at, volume) => play(track, at, 0.32, volume, 0, (t) => Math.sin(TAU * (46 * t + 7.5 * (1 - Math.exp(-t * 26)) / 2.6)) * Math.exp(-t * 11));
const snap = (track, at, volume, pan = 0.1) => {
  const [low, high] = [lowpass(4200), highpass(900)];
  play(track, at, 0.2, volume, pan, (t) => high(low(noise())) * (Math.exp(-t * 34) + 0.6 * Math.exp(-Math.abs(t - 0.012) * 260)));
};
const shaker = (track, at, volume, pan = -0.35) => {
  const high = highpass(6500);
  play(track, at, 0.09, volume, pan, (t) => high(noise()) * Math.sin(Math.min(1, t / 0.02) * Math.PI * 0.5) * Math.exp(-t * 48));
};
const cymbal = (track, at, volume, length = 1.6) => {
  const high = highpass(5200);
  play(track, at, length, volume, 0.15, (t) => (high(noise()) + 0.25 * Math.sign(Math.sin(TAU * 3170 * t) * Math.sin(TAU * 4513 * t))) * Math.exp((-t * 4.2) / length));
};
const tom = (track, at, hz, volume, pan) => play(track, at, 0.35, volume, pan, (t) => Math.sin(TAU * (hz * t + (hz * 0.05) * (1 - Math.exp(-t * 20)))) * Math.exp(-t * 11) + 0.12 * noise() * Math.exp(-t * 60));

// ---- The tune: 120 beats a minute at full speed, four-bar rounds of C6, A7, Dm7, G7 ----

const BEAT = 0.5;
const drop = T.progress(T.SCENES.after[0]);
const offset = drop % (4 * BEAT); // so that a bar starts exactly when everything is fixed
const musicLength = T.progress(T.DURATION) + 3;
const CHORDS = [
  { root: 48, fifth: 43, notes: [64, 67, 69, 72] },
  { root: 45, fifth: 52, notes: [61, 64, 67, 73] },
  { root: 50, fifth: 45, notes: [62, 65, 69, 72] },
  { root: 43, fifth: 50, notes: [62, 65, 71, 74] },
];
// [beat, note] over four bars: a tune that shuffles along and trips over itself.
const TUNE = [
  [0, 76], [0.67, 79], [1, 81], [2, 79], [2.67, 76], [3, 72],
  [4, 73], [4.67, 76], [5, 79], [6, 81], [7, 79], [7.67, 78],
  [8, 77], [8.67, 81], [9, 84], [10, 81], [10.67, 77], [11, 74],
  [12, 71], [12.67, 74], [13, 77], [13.67, 79], [14, 83], [15, 79],
];
const ANSWER = [
  [0, 84], [1, 81], [1.67, 79], [2, 76], [3, 79], [3.67, 76],
  [4, 79], [5, 76], [5.67, 73], [6, 69], [7, 73], [7.67, 76],
  [8, 77], [8.33, 77], [8.67, 77], [9, 81], [10, 84], [11, 81],
  [12, 79], [12.33, 79], [12.67, 79], [13, 83], [14, 86], [15, 83],
];

function compose() {
  const track = stereo(musicLength);
  const last = T.progress(T.SCENES.end[0] + 5.5); // the closing chord
  for (let bar = -1; offset + bar * 4 * BEAT < last - 0.01; bar++) {
    const start = offset + bar * 4 * BEAT;
    const fixed = start > drop - 0.01;
    const sinceDrop = Math.round((start - drop) / (4 * BEAT));
    const n = ((sinceDrop % 4) + 4) % 4;
    const chord = CHORDS[n];
    const at = (beat) => start + beat * BEAT;
    bass(track, at(0), chord.root - 12 + (chord.root < 45 ? 12 : 0), 0.55, 0.5);
    bass(track, at(2), chord.fifth - (chord.fifth > 48 ? 12 : 0), 0.5, 0.42);
    if (fixed) {
      bass(track, at(1.67), chord.root, 0.2, 0.22);
      bass(track, at(3.67), CHORDS[(n + 1) % 4].root - 1, 0.2, 0.3);
    }
    for (const beat of fixed ? [0.67, 1, 1.67, 2.67, 3, 3.67] : [1, 3]) stab(track, at(beat), chord.notes, fixed ? 0.055 : 0.06);
    for (let beat = 0; beat < 4; beat++) {
      if (beat % 2 === 0 || fixed) kick(track, at(beat), beat % 2 === 0 ? 0.62 : 0.4);
      if (beat % 2 === 1) snap(track, at(beat), fixed ? 0.42 : 0.24);
      shaker(track, at(beat), 0.12);
      shaker(track, at(beat + 0.67), 0.2);
      if (fixed) shaker(track, at(beat + 0.33), 0.08, 0.4);
    }
    const phrase = fixed && Math.floor(sinceDrop / 4) % 2 ? ANSWER : TUNE;
    for (const [beat, note] of phrase) {
      if (Math.floor(beat / 4) !== n) continue;
      marimba(track, at(beat % 4), note, 0.23, 0.2);
      if (fixed) bell(track, at(beat % 4), note + 12, 0.035, -0.3, 6);
    }
    if (fixed && n === 0) cymbal(track, at(0), 0.1);
  }
  // Ending: a run up and one fat chord.
  [67, 71, 74, 79].forEach((note, i) => marimba(track, last - (4 - i) * BEAT * 0.33, note, 0.25));
  for (const note of [48, 64, 67, 69, 72, 76]) bell(track, last, note, 0.12, (note % 5) / 5 - 0.4, 1.6);
  bass(track, last, 36, 1.8, 0.6);
  kick(track, last, 0.7);
  cymbal(track, last, 0.16, 2.2);
  return track;
}

/** Plays the tune at the speed the timeline asks for, with a wobble and a muffled top while it is slow. */
function drag(music) {
  const track = stereo();
  const filters = [0, 1].map(() => [0, 0]);
  for (let i = 0; i < LENGTH; i++) {
    const t = i / RATE;
    const speed = T.speed(t);
    const slow = (1 - speed) * 2;
    const at = (T.progress(t) + slow * 0.006 * Math.sin(TAU * 0.55 * t)) * RATE;
    const k = 1 - Math.exp((-TAU * (1300 * 14 ** (1 - slow))) / RATE);
    for (const side of [0, 1]) {
      const n = Math.max(0, Math.floor(at));
      const x = music[side][n] + ((music[side][n + 1] ?? 0) - music[side][n]) * (at - n);
      const f = filters[side];
      f[0] += k * (x - f[0]);
      f[1] += k * (f[0] - f[1]);
      track[side][i] = f[1] * (1 + 0.25 * slow);
    }
  }
  return track;
}

// ---- Sound effects ----

function effects() {
  const track = stereo();
  const click = (at, volume = 0.3, pitch = 1) => {
    const [low, high] = [lowpass(5200 * pitch), highpass(700)];
    play(track, at, 0.05, volume * 1.5, 0.05, (t) => high(low(noise())) * Math.exp(-t * 170) + 0.5 * Math.sin(TAU * 210 * pitch * t) * Math.exp(-t * 130));
    play(track, at + 0.045 + 0.01 * pitch, 0.03, volume * 0.5, 0.05, (t) => noise() * Math.exp(-t * 260));
  };
  const thud = (at, volume = 0.7) => {
    kick(track, at, volume);
    const low = lowpass(420);
    play(track, at, 0.3, volume * 0.7, 0, (t) => low(noise()) * Math.exp(-t * 18));
  };
  const whoosh = (at, length = 0.45, volume = 0.3) => {
    let y = 0;
    let z = 0;
    play(track, at, length, volume, 0, (t) => {
      const x = t / length;
      const f = (2 * Math.sin((Math.PI * (300 + 3800 * Math.sin(Math.PI * x) ** 2)) / RATE));
      y += f * z;
      z += f * (noise() - y - 0.5 * z);
      return z * 0.45 * Math.sin(Math.PI * x) ** 1.5;
    });
  };
  const blip = (at, note, volume, length = 0.08) => play(track, at, length, volume, 0, (t) => Math.sign(Math.sin(TAU * midi(note) * t)) * 0.35 * Math.exp((-t * 3) / length) + Math.sin(TAU * midi(note) * t) * Math.exp((-t * 3) / length));

  // The dialog that won't stop copying itself: an error sound that goes a little further down each time.
  for (let i = 0; i < T.GHOSTS; i++) blip(T.ghostAt(i), 67 - i * 0.32, i % 9 === 0 ? 0.17 : 0.075, i % 9 === 0 ? 0.16 : 0.045);
  thud(T.SCENES.why[0], 0.95);
  whoosh(T.SCENES.wall[0] - 0.2);
  for (let t = T.SCENES.wall[0]; t < T.SCENES.wall[0] + 5.3; t += 1 / 9) click(t, 0.035, 0.6 + 0.4 * Math.abs(noise()));
  thud(T.SCENES.wall[0] + 3.95, 0.5);
  whoosh(T.SCENES.type[0] - 0.2, 0.4, 0.2);
  T.TYPING.forEach((at, i) => click(at, 0.5, 0.85 + 0.3 * ((i * 0.37) % 1)));
  click(T.ENTER, 0.75, 0.6);
  whoosh(T.ENTER, 0.6, 0.35);
  // The score counting up.
  const [from, to] = T.SCORE;
  for (let i = 0; i < 27; i++) blip(from + (to - from) * (1 - (1 - i / 27) ** 0.25), 55 + i * 0.7, 0.075, 0.05);
  thud(to + 0.02, 0.8);
  T.CAUSES.forEach((at, i) => {
    whoosh(at - 0.05, 0.5, 0.18);
    marimba(track, at + 0.2, 60 - i * 2, 0.4);
    marimba(track, at + 0.2, 54 - i * 2, 0.3);
  });
  whoosh(26.4, 0.5, 0.18);
  // Every "y" rings a little higher than the one before.
  T.FIX_KEYS.forEach(({ at, key }, i) => {
    click(at, 0.7, key === "y" ? 0.7 : 1);
    if (key !== "y") return;
    const step = [0, 4, 7][(i - 1) / 2];
    [72, 76, 79].forEach((note, j) => bell(track, at + 0.1 + j * 0.06, note + step, 0.13, j * 0.3 - 0.3));
  });
  // The drop.
  whoosh(T.SCENES.after[0] - 0.75, 0.9, 0.5);
  thud(T.SCENES.after[0], 0.9);
  cymbal(track, T.SCENES.after[0], 0.16, 2);
  for (let i = 0; i < 26; i++) blip(T.SCENES.after[0] + 0.45 + i * 0.04, 84 - i * 0.55, 0.03, 0.03);
  T.STATS.forEach((at, i) => [0, 7].forEach((up) => bell(track, at, 72 + [0, 4, 7][i] + up, 0.12, i * 0.4 - 0.4)));
  // Roast: ba-dum, tss.
  whoosh(T.SCENES.roast[0] - 0.2, 0.4, 0.3);
  T.ROASTS.forEach((at) => thud(at, 0.35));
  tom(track, 44.0, 150, 0.6, -0.3);
  tom(track, 44.2, 104, 0.7, 0.2);
  kick(track, 44.4, 0.6);
  cymbal(track, 44.4, 0.3, 1.1);
  T.PROMISES.forEach((at, i) => (i < 3 ? thud(at, 0.6) : [76, 79, 84].forEach((note, j) => bell(track, at + j * 0.05, note, 0.1, j * 0.3 - 0.3))));
  whoosh(T.SCENES.end[0] - 0.35, 0.7, 0.4);
  thud(T.SCENES.end[0], 0.7);
  click(T.SCENES.end[0] + 1.5, 0.4);
  [79, 84, 88, 91].forEach((note, i) => bell(track, T.SCENES.end[0] + 3.5 + i * 0.05, note, 0.1, i * 0.25 - 0.4));
  return track;
}

/** A small room, so nothing sounds like it was made in a spreadsheet. */
function reverb(track, amount) {
  const wet = stereo(track[0].length / RATE);
  [[1557, 1617, 1491, 1422], [1580, 1640, 1514, 1445]].forEach((delays, side) => {
    for (const d of delays) {
      const line = new Float32Array(d);
      let damp = 0;
      for (let i = 0, p = 0; i < track[side].length; i++, p = (p + 1) % d) {
        const y = line[p];
        damp = y * 0.65 + damp * 0.35;
        line[p] = (track[0][i] + track[1][i]) * 0.5 + damp * 0.76;
        wet[side][i] += y * 0.25;
      }
    }
  });
  for (const side of [0, 1]) for (let i = 0; i < track[side].length; i++) track[side][i] += wet[side][i] * amount;
}

function voice() {
  const track = new Float32Array(LENGTH);
  for (const { id, at } of T.VOICE) {
    const file = fileURLToPath(new URL(`voice/${id}.flac`, import.meta.url));
    // Clearer and more even: less rumble, a little presence, compression.
    const filter = "highpass=f=80,equalizer=f=250:t=q:w=1:g=-2,equalizer=f=3500:t=q:w=1:g=3,acompressor=threshold=-22dB:ratio=3:attack=8:release=120:makeup=2";
    const pcm = execFileSync("ffmpeg", ["-v", "error", "-i", file, "-af", filter, "-ar", RATE, "-ac", "1", "-f", "f32le", "-"], { maxBuffer: 1 << 28 });
    const samples = new Float32Array(pcm.buffer.slice(pcm.byteOffset, pcm.byteOffset + pcm.byteLength));
    const start = Math.round(at * RATE);
    if (start + samples.length > LENGTH) throw new Error(`voice/${id}.flac runs past the end`);
    samples.forEach((x, i) => (track[start + i] += x));
  }
  return track;
}

export function writeSoundtrack(path) {
  const spoken = voice();
  const music = drag(compose());
  const sounds = effects();
  reverb(music, 0.12);
  reverb(sounds, 0.16);
  const pcm = Buffer.alloc(LENGTH * 8);
  let level = 0;
  const release = Math.exp(-1 / (0.35 * RATE));
  const attack = Math.exp(-1 / (0.02 * RATE));
  let duck = 1;
  for (let i = 0; i < LENGTH; i++) {
    level = Math.max(Math.abs(spoken[Math.min(LENGTH - 1, i + 2400)]), level * release);
    const target = level > 0.02 ? 0.36 : 1; // music steps back while someone talks
    duck += (target - duck) * (1 - (target < duck ? attack : release));
    const loudness = 0.62 + 1.1 * Math.max(0, T.speed(i / RATE) - 0.5);
    const out = Math.min(1, (LENGTH - i) / (0.6 * RATE));
    for (const side of [0, 1]) {
      const x = (spoken[i] * 1.25 + music[side][i] * loudness * duck + sounds[side][i] * (0.55 + 0.35 * duck)) * out;
      pcm.writeFloatLE(Math.tanh(x * 0.8), i * 8 + side * 4);
    }
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + pcm.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(3, 20); // 32-bit float
  header.writeUInt16LE(2, 22);
  header.writeUInt32LE(RATE, 24);
  header.writeUInt32LE(RATE * 8, 28);
  header.writeUInt16LE(8, 32);
  header.writeUInt16LE(32, 34);
  header.write("data", 36);
  header.writeUInt32LE(pcm.length, 40);
  writeFileSync(path, Buffer.concat([header, pcm]));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) writeSoundtrack(process.argv[2]);
