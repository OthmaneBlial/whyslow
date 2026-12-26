// Builds every video from scratch: node video/build.mjs
// Needs Node 22+, Chrome and ffmpeg. See README.md in this folder.
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { writeSoundtrack } from "./audio.mjs";
import { FORMATS, openFormat } from "./lib/formats.mjs";

const FPS = 60;
const build = fileURLToPath(new URL("build", import.meta.url));
const media = fileURLToPath(new URL("../docs/media", import.meta.url));
const wanted = process.argv.slice(2);
const wants = (name) => !wanted.length || wanted.includes(name);
const ffmpeg = (...args) => execFileSync("ffmpeg", ["-v", "error", "-y", ...args], { stdio: ["ignore", "pipe", "inherit"] });

/** Films one format without sound. Several browsers each take a piece of the timeline. */
async function film(name) {
  const frames = Math.round(FORMATS[name].duration * FPS);
  const crews = Math.max(1, Math.min(6, availableParallelism() - 2));
  const pieces = await Promise.all(
    Array.from({ length: crews }, async (_, crew) => {
      const from = Math.round((frames * crew) / crews);
      const to = Math.round((frames * (crew + 1)) / crews);
      const piece = join(build, `${name}-${crew}.mp4`);
      const page = await openFormat(name);
      const encoder = spawn(
        "ffmpeg",
        ["-v", "error", "-y", "-f", "image2pipe", "-framerate", String(FPS), "-c:v", "mjpeg", "-i", "-", "-c:v", "libx264", "-preset", "veryslow", "-tune", "animation", "-crf", "23", "-pix_fmt", "yuv420p", "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", piece],
        { stdio: ["pipe", "ignore", "inherit"] },
      );
      for (let frame = from; frame < to; frame++) {
        await page.evaluate(`render(${frame / FPS})`);
        if (!encoder.stdin.write(await page.screenshot("jpeg"))) await once(encoder.stdin, "drain");
      }
      encoder.stdin.end();
      const [code] = await once(encoder, "close");
      await page.close();
      if (code) throw new Error(`ffmpeg failed on ${piece}`);
      return piece;
    }),
  );
  const list = join(build, `${name}.txt`);
  writeFileSync(list, pieces.map((piece) => `file '${piece}'\n`).join(""));
  const silent = join(build, `${name}.mp4`);
  ffmpeg("-f", "concat", "-safe", "0", "-i", list, "-c", "copy", silent);
  return silent;
}

/** Brings the mix to -16 LUFS in two passes, so the level is right without pumping. */
function master(input, output) {
  const target = "loudnorm=I=-16:TP=-1.5:LRA=11";
  const log = spawnText("ffmpeg", ["-hide_banner", "-i", input, "-af", `${target}:print_format=json`, "-f", "null", "-"]);
  const m = JSON.parse(log.slice(log.lastIndexOf("{"), log.lastIndexOf("}") + 1));
  ffmpeg("-i", input, "-af", `${target}:measured_I=${m.input_i}:measured_TP=${m.input_tp}:measured_LRA=${m.input_lra}:measured_thresh=${m.input_thresh}:offset=${m.target_offset}:linear=true`, "-ar", "48000", output);
}
const spawnText = (command, args) => execFileSync("sh", ["-c", '"$0" "$@" 2>&1', command, ...args], { encoding: "utf8" });

mkdirSync(build, { recursive: true });
mkdirSync(media, { recursive: true });
const done = (file) => console.log(`${file}  ${(statSync(join(media, file)).size / 1e6).toFixed(1)} MB`);

if (wants("wide") || wants("tall")) {
  writeSoundtrack(join(build, "mix.wav"));
  master(join(build, "mix.wav"), join(build, "master.wav"));
}
for (const [name, file] of [["wide", "whyslow-launch.mp4"], ["tall", "whyslow-launch-vertical.mp4"]]) {
  if (!wants(name)) continue;
  const silent = await film(name);
  ffmpeg("-i", silent, "-i", join(build, "master.wav"), "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-metadata", "title=whyslow: find out why your computer is slow", join(media, file));
  done(file);
}
if (wants("wide") || wants("poster")) {
  const page = await openFormat("wide");
  await page.evaluate("render(1.93)");
  writeFileSync(join(build, "poster.png"), await page.screenshot());
  await page.close();
  ffmpeg("-i", join(build, "poster.png"), "-q:v", "3", join(media, "poster.jpg"));
  done("poster.jpg");
}
if (wants("loop")) {
  const silent = await film("loop");
  ffmpeg("-i", silent, "-c:v", "libvpx-vp9", "-crf", "34", "-b:v", "0", "-row-mt", "1", "-an", join(media, "whyslow-demo.webm"));
  // Flat colours and no dithering keep the GIF small and the text sharp.
  ffmpeg("-i", silent, "-filter_complex", "fps=12.5,split[a][b];[a]palettegen=max_colors=32:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle", join(media, "whyslow-demo.gif"));
  done("whyslow-demo.webm");
  done("whyslow-demo.gif");
}
rmSync(build, { recursive: true });
