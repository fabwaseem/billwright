// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Speed of the release build with the sample books, 1,500 more invoices and a statement of 1,500 movements.
// node scripts/speed.mjs, after `pnpm tauri build`. Works on a data folder of its own.
import { spawn } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "@playwright/test";

const root = resolve(".");
const data = `${root}/.fixtures/speed`;
rmSync(data, { recursive: true, force: true });
mkdirSync(data, { recursive: true });
const day = (n) => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10).split("-").reverse().join(".");
const lines = Array.from(
  { length: 1500 },
  (_, i) =>
    `${day(i % 90)};Kunde ${i};Zahlung ${i};${i % 3 ? "-" : ""}${10 + (i % 700)},${10 + (i % 89)};EUR`,
);
const csv = `${data}/umsaetze.csv`;
writeFileSync(csv, `Buchungstag;Name;Verwendungszweck;Betrag;Waehrung\n${lines.join("\n")}\n`);

const child = spawn(`${root}/src-tauri/target/release/billwright.exe`, {
  stdio: "ignore",
  env: {
    ...process.env,
    BILLWRIGHT_DATA_DIR: data,
    WEBVIEW2_USER_DATA_FOLDER: `${root}/.fixtures/webview-measure`,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9338",
  },
});
let b;
for (let i = 0; i < 60 && !b; i++) {
  b = await chromium.connectOverCDP("http://127.0.0.1:9338", { timeout: 1500 }).catch(() => undefined);
  if (!b) await new Promise((r) => setTimeout(r, 250));
}
const p = b.contexts()[0].pages()[0];
p.setDefaultTimeout(20_000);
const invoke = (c, a = {}) =>
  p.evaluate(
    async ([c, a]) => {
      const t = performance.now();
      await window.__TAURI_INTERNALS__.invoke(c, a);
      return Math.round(performance.now() - t);
    },
    [c, a],
  );
// Time from the click until the heading and the content stand, measured inside the page.
const go = (name, ready) =>
  p.evaluate(
    async ([name, ready]) => {
      const button = [...document.querySelectorAll("nav button")].find((x) =>
        x.textContent?.startsWith(name),
      );
      const t = performance.now();
      button.click();
      while (
        !document.querySelector("h1")?.textContent?.startsWith(name) ||
        (ready && !document.querySelector(ready))
      )
        await new Promise((r) => requestAnimationFrame(r));
      await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      return Math.round(performance.now() - t);
    },
    [name, ready],
  );
try {
  await p.getByRole("button", { name: "Look around with sample books" }).click();
  await p.getByRole("row", { name: /RE-/ }).first().waitFor();
  await p.evaluate(async () => {
    for (let i = 0; i < 1500; i++)
      await window.__TAURI_INTERNALS__.invoke("new_document", { kind: "invoice", clientId: "" });
  });
  console.log("read a statement of 1,500 movements:", await invoke("sort_files", { paths: [csv] }), "ms");
  await p.reload();
  await p.getByRole("row").nth(3).waitFor();
  for (const [name, ready] of [
    ["Bank", "[role=row]:nth-child(2)"],
    ["Month end", "h2"],
    ["Expenses", "[role=row]:nth-child(2)"],
    ["Reports", ""],
    ["Invoices", "[role=row]:nth-child(2)"],
  ]) {
    const first = await go(name, ready);
    await go("Items", "");
    console.log(`${name}: first ${first} ms, again ${await go(name, ready)} ms`);
    await go("Items", "");
  }
  console.log("suggestions for all movements:", await invoke("bank"), "ms");
  console.log("book the sure ones:", await invoke("book_sure"), "ms");
} finally {
  const gone = new Promise((r) => child.once("exit", r));
  await p
    .getByRole("button", { name: "Close", exact: true })
    .last()
    .click()
    .catch(() => {});
  const late = setTimeout(() => child.kill(), 6000);
  await gone;
  clearTimeout(late);
  await b.close().catch(() => {});
}
