// Captures real screenshots from a running PS5 Game Launcher debug build
// (npm run rust, which exposes WebView2 CDP on port 9334).
//
// Usage:
//   1. Start the launcher in debug mode: npm run rust
//   2. Run: node scripts/capture-docs.mjs
//
// Outputs:
//   docs/screenshots/welcome.png
//   docs/screenshots/home.png
//   docs/screenshots/quick-menu.png

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const outDir = path.join(rootDir, "docs", "screenshots");
const cdpPort = Number(process.env.CDP_PORT || 9334);

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function getPageTarget() {
  const res = await fetch(`http://127.0.0.1:${cdpPort}/json`);
  if (!res.ok) {
    throw new Error(`CDP HTTP ${res.status} on port ${cdpPort}`);
  }
  const targets = await res.json();
  const page =
    targets.find(
      (t) =>
        t.type === "page" &&
        t.webSocketDebuggerUrl &&
        !String(t.title || "").includes("Overlay") &&
        !String(t.url || "").includes("overlay.html")
    ) ||
    targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
  if (!page) {
    throw new Error("No inspectable WebView2 page target found. Is `npm run rust` running?");
  }
  return page;
}

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.nextId = 1;
    this.pending = new Map();
    this.ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      }
    });
  }

  async open() {
    if (this.ws.readyState === WebSocket.OPEN) return;
    await new Promise((resolve, reject) => {
      this.ws.addEventListener("open", resolve, { once: true });
      this.ws.addEventListener("error", reject, { once: true });
    });
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  close() {
    this.ws.close();
  }
}

async function capture(client, fileName) {
  const { data } = await client.send("Page.captureScreenshot", {
    format: "png",
    fromSurface: true,
  });
  const outPath = path.join(outDir, fileName);
  fs.writeFileSync(outPath, Buffer.from(data, "base64"));
  console.log(`Saved ${path.relative(rootDir, outPath)}`);
}

async function pressKey(client, key, code, keyCode) {
  await client.send("Input.dispatchKeyEvent", {
    type: "keyDown",
    key,
    code,
    windowsVirtualKeyCode: keyCode,
    nativeVirtualKeyCode: keyCode,
  });
  await sleep(80);
  await client.send("Input.dispatchKeyEvent", {
    type: "keyUp",
    key,
    code,
    windowsVirtualKeyCode: keyCode,
    nativeVirtualKeyCode: keyCode,
  });
}

async function main() {
  fs.mkdirSync(outDir, { recursive: true });
  const target = await getPageTarget();
  const client = new CdpClient(target.webSocketDebuggerUrl);
  await client.open();

  try {
    await client.send("Page.enable");
    console.log("Connected to:", target.title || target.url);

    // 1. Capture Welcome screen (make sure launcher is on Welcome screen first)
    await sleep(600);
    await capture(client, "welcome.png");

    // 2. Enter Home screen (press Enter to select the focused user)
    await pressKey(client, "Enter", "Enter", 13);
    await sleep(2500);
    await capture(client, "home.png");

    // 3. Open Quick Menu (F1)
    await pressKey(client, "F1", "F1", 112);
    await sleep(900);
    await capture(client, "quick-menu.png");

    console.log("Done! All screenshots captured.");
  } finally {
    client.close();
  }
}

main().catch((err) => {
  console.error("Capture failed:", err.message);
  process.exit(1);
});
