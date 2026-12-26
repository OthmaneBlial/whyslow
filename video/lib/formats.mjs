import { fileURLToPath } from "node:url";
import { DURATION, LOOP } from "../timeline.mjs";
import { openPage } from "./chrome.mjs";

export const FORMATS = {
  wide: { width: 1920, height: 1080, duration: DURATION },
  tall: { width: 1080, height: 1920, duration: DURATION },
  loop: { width: 1200, height: 750, duration: LOOP.duration },
};

export async function openFormat(name) {
  const page = await openPage(new URL(`../page/index.html?format=${name}`, import.meta.url).href, FORMATS[name]);
  await page.evaluate(`new Promise((done, fail) => { const poll = () => window.ready ? done(true) : setTimeout(poll, 20); poll(); setTimeout(() => fail(new Error("The page never got ready")), 10000); })`);
  return page;
}
