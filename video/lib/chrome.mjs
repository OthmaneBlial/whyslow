// Drives a headless Chrome over its debugging protocol. Needs Node 22 or newer, and no packages.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CANDIDATES = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/google-chrome-stable",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
];

export async function openPage(url, { width, height, scale = 1 }) {
  const binary = CANDIDATES.find((p) => p && existsSync(p));
  if (!binary) throw new Error("Chrome not found. Set CHROME=/path/to/chrome.");
  const profile = mkdtempSync(join(tmpdir(), "whyslow-chrome-"));
  const chrome = spawn(
    binary,
    ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--hide-scrollbars", "--force-color-profile=srgb", "--allow-file-access-from-files", "about:blank"],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  const browserUrl = await new Promise((resolve, reject) => {
    let log = "";
    chrome.stderr.on("data", (chunk) => {
      log += chunk;
      const match = log.match(/DevTools listening on (ws:\S+)/);
      if (match) resolve(match[1]);
    });
    chrome.on("exit", () => reject(new Error(`Chrome stopped early:\n${log}`)));
  });

  const socket = new WebSocket(browserUrl);
  await new Promise((resolve, reject) => ((socket.onopen = resolve), (socket.onerror = reject)));
  let nextId = 1;
  const waiting = new Map();
  const listeners = new Map();
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const { resolve, reject } = waiting.get(message.id);
      waiting.delete(message.id);
      message.error ? reject(new Error(message.error.message)) : resolve(message.result);
    } else {
      listeners.get(message.method)?.(message.params);
    }
  };
  let sessionId;
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      waiting.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params, sessionId }));
    });

  const { targetInfos } = await send("Target.getTargets");
  const { targetId } = targetInfos.find((t) => t.type === "page");
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  await send("Page.enable");
  await send("Runtime.enable");
  listeners.set("Runtime.exceptionThrown", ({ exceptionDetails: e }) => console.error("page error:", e.exception?.description ?? e.text));
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
  const loaded = new Promise((resolve) => listeners.set("Page.loadEventFired", resolve));
  await send("Page.navigate", { url });
  await loaded;

  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  await evaluate("document.fonts.ready.then(() => true)");
  return {
    send,
    evaluate,
    async screenshot(format = "png", quality = 96) {
      const { data } = await send("Page.captureScreenshot", { format, ...(format !== "png" && { quality }), optimizeForSpeed: true });
      return Buffer.from(data, "base64");
    },
    async close() {
      const gone = new Promise((resolve) => chrome.on("exit", resolve));
      await send("Browser.close").catch(() => {});
      await gone;
      socket.close();
      chrome.stderr.destroy();
      rmSync(profile, { recursive: true, force: true });
    },
  };
}
