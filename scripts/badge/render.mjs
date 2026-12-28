#!/usr/bin/env node
// Renders website/src/components/vue/OpenInExplorerBadge.vue to
// website/public/badge/open-in-explorer.png (transparent, 3x).
//
// Usage: node scripts/badge/render.mjs
import path from "node:path";
import { fileURLToPath } from "node:url";
import vue from "@vitejs/plugin-vue";
import { chromium } from "playwright";
import { createServer } from "vite";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const out = path.join(root, "website", "public", "badge", "open-in-explorer.png");

const server = await createServer({
  root,
  configFile: false,
  plugins: [vue()],
  server: { port: 0, host: "127.0.0.1" },
  logLevel: "error",
});
await server.listen();
const url = `http://127.0.0.1:${server.config.server.port ?? server.httpServer.address().port}/scripts/badge/index.html`;

const browser = await chromium.launch();
const page = await browser.newPage({ deviceScaleFactor: 3, viewport: { width: 800, height: 200 } });
await page.goto(url);
await page.waitForSelector("body[data-ready] .oie-badge");
await page.evaluate(() => document.fonts.ready);
await page.locator("#app").screenshot({ path: out, omitBackground: true });
await browser.close();
await server.close();
console.log(`Wrote ${out}`);
