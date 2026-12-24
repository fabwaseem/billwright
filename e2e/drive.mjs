// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Small console for looking at the running app: node e2e/drive.mjs <script.mjs>

import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";

const b = await chromium.connectOverCDP("http://127.0.0.1:9338");
const page = b.contexts()[0].pages()[0];
page.setDefaultTimeout(8000);
const errs = [];
page.on("console", (m) => m.type() === "error" && errs.push(m.text().slice(0, 400)));
page.on("pageerror", (e) => errs.push(String(e).slice(0, 400)));
const shot = (n) => page.screenshot({ path: `.fixtures/shots/${n}.png`, scale: "css" });
try {
  const m = await import(pathToFileURL(process.argv[2]).href);
  await m.default({
    page,
    shot,
    invoke: (c, a) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]),
  });
} catch (e) {
  console.log("FAIL", String(e).slice(0, 1200));
  await shot("fail");
}
if (errs.length) console.log("console:", [...new Set(errs)].join("\n"));
process.exit(0);
