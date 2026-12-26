// Draws the pictures for the website and the README: node scripts/build-images.mjs
// Needs Node 22+, Chrome and a release build of whyslow.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { openPage } from "../video/lib/chrome.mjs";
import { openFormat } from "../video/lib/formats.mjs";

process.chdir(new URL("..", import.meta.url).pathname);

async function still(id, width, height, format) {
  const page = await openPage(new URL("../video/page/stills.html", import.meta.url).href, { width, height });
  await page.evaluate("new Promise((done) => { const poll = () => (window.ready ? done(true) : setTimeout(poll, 20)); poll(); })");
  await page.evaluate(`show("${id}")`);
  if (id === "favicon") await page.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
  const picture = await page.screenshot(format, 85);
  await page.close();
  return picture;
}
writeFileSync("docs/media/social.png", await still("social", 1200, 630));
writeFileSync("docs/apple-touch-icon.png", await still("icon", 180, 180));
writeFileSync("docs/favicon-32.png", await still("favicon", 32, 32));
writeFileSync("docs/media/watch.webp", await still("watch", 1560, 1000, "webp"));

const film = await openFormat("wide");
// A scene that appears nowhere else on the page.
await film.evaluate("render(44.8)");
writeFileSync("docs/media/poster.webp", await film.screenshot("webp", 80));
await film.close();

execFileSync("target/release/whyslow", ["--demo", "--card", "docs/media/card.png"]);
