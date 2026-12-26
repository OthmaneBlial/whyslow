// Saves single frames to look at: node video/frame.mjs wide out-folder 1.5 12 33.4
import { mkdirSync, writeFileSync } from "node:fs";
import { openFormat } from "./lib/formats.mjs";

const [format, folder, ...times] = process.argv.slice(2);
mkdirSync(folder, { recursive: true });
const page = await openFormat(format);
for (const t of times) {
  await page.evaluate(`render(${Number(t)})`);
  writeFileSync(`${folder}/${format}-${String(t).padStart(5, "0")}.png`, await page.screenshot());
}
await page.close();
