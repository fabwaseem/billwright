// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type CDPSession, test } from "@playwright/test";
import { App } from "./app";

/** Pictures of every screen for review: GALLERY=1 pnpm e2e. Not a test of behaviour. */
const OUT = resolve(import.meta.dirname, "../.fixtures/gallery");
let app: App;
let cdp: CDPSession;
const clipped: string[] = [];

async function size(width: number, height: number, deviceScaleFactor = 1) {
  await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor, mobile: false });
  await app.page.waitForTimeout(150);
}
async function shot(dir: string, name: string) {
  mkdirSync(join(OUT, dir), { recursive: true });
  await app.page.waitForTimeout(260);
  const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(OUT, dir, `${name}.png`), Buffer.from(data, "base64"));
  const bad = await app.page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("button,h1,h2,h3,dd,dt,th,td,label,p,span")]
      .filter((e) => {
        const r = e.getBoundingClientRect();
        if (r.width < 2 || r.height < 2 || e.closest(".sr-only,[aria-hidden=true]")) return false;
        const off = r.right > innerWidth + 1 || r.left < -1;
        const cut =
          e.scrollWidth > e.clientWidth + 1 &&
          getComputedStyle(e).overflowX === "hidden" &&
          getComputedStyle(e).textOverflow !== "ellipsis";
        return (off || cut) && !!e.textContent?.trim();
      })
      .map((e) => e.textContent?.trim().slice(0, 50)),
  );
  for (const b of new Set(bad)) clipped.push(`${dir}/${name}: ${b}`);
}
const nav = (name: string, tab: string) =>
  app.page.getByRole("navigation", { name }).getByRole("button", { name: tab }).click();
const theme = async (t: string) => {
  await app.invoke("set_theme", { theme: t });
  await app.page.evaluate((x) => {
    document.documentElement.dataset.theme = x;
  }, t);
};

async function screens(dir: string, all: boolean) {
  const p = app.page;
  await app.go("Invoices");
  await shot(dir, "invoices");
  await p
    .getByRole("row", { name: /^Draft/ })
    .first()
    .click();
  await p.getByLabel("Total", { exact: true }).waitFor();
  await p.mouse.move(700, 5);
  await shot(dir, "page-write");
  await p.keyboard.press("Escape");
  await p.getByRole("row", { name: /RE-\d{4}-0013/ }).click();
  await p.getByAltText("Page 1 of 1").waitFor();
  await p.waitForTimeout(600);
  await shot(dir, "page-issued");
  if (all) {
    await p.getByRole("button", { name: "Record payment" }).click();
    await shot(dir, "dialog-payment");
    await p.keyboard.press("Escape");
    await p.getByRole("button", { name: "Remind" }).click();
    await p.getByRole("dialog").waitFor();
    await shot(dir, "dialog-reminder");
    await p.keyboard.press("Escape");
    await p.getByRole("button", { name: "Save", exact: true }).click();
    await shot(dir, "menu-save");
    await p.keyboard.press("Escape");
  }
  await p.keyboard.press("Escape");
  await app.go("Bank");
  await p.getByRole("row", { name: /PAPIERHAUS/ }).click();
  await p.mouse.move(700, 5);
  await shot(dir, "bank");
  if (all) {
    await p.getByRole("button", { name: /^Statements/ }).click();
    await shot(dir, "bank-statements");
  }
  await app.go("Month end");
  await p.getByRole("button", { name: /Sales at 19/ }).click();
  await p.mouse.move(700, 5);
  await shot(dir, "month-end");
  if (all) {
    await app.go("Expenses");
    await p.getByRole("button", { name: /^Receipts to book/ }).click();
    await shot(dir, "receipts-to-book");
    await p.getByRole("button", { name: "Book", exact: true }).click();
    await p.waitForTimeout(500);
    await shot(dir, "dialog-receipt");
    await p.keyboard.press("Escape");
    await p.getByRole("button", { name: /^Booked/ }).click();
    const f = join(app.saves, "clients.csv");
    writeFileSync(
      f,
      "Firma;Straße;PLZ;Ort;USt-IdNr.;E-Mail\nMühle Sonnental GmbH;Am Bach 2;01067;Dresden;DE999000001;\nHof Weide;Ring 4;50667;Köln;;hof@weide.example\nRösterei Nordlicht;Hafenweg 9;24103;Kiel;DE999000002;\nAtelier Donau;Am Kai 3;1010;Wien;;post@donau.example\n",
    );
    app.answer({ open: f });
    await app.go("Clients");
    await p.getByRole("button", { name: "Bring clients" }).click();
    await p.getByRole("dialog").waitFor();
    await shot(dir, "dialog-bring-clients");
    await p.keyboard.press("Escape");
    const bad = join(app.saves, "holiday.zip");
    writeFileSync(bad, "PK\u0003\u0004nothing");
    const csv = join(app.saves, "umsaetze-dezember.csv");
    const now = new Date().toISOString().slice(0, 10).split("-").reverse().join(".");
    writeFileSync(csv, `Buchungstag;Name;Verwendungszweck;Betrag;Waehrung\n${now};Kiosk;Zeitung;-3,20;EUR\n`);
    app.answer({ open: `${csv}\n${bad}` });
    await p.keyboard.press("Control+o");
    await p.getByRole("dialog").waitFor();
    await shot(dir, "dialog-sorted");
    await p.keyboard.press("Escape");
    await app.go("Month end");
    await p.getByRole("button", { name: "Hand over" }).click();
    await p.getByRole("dialog").waitFor();
    await shot(dir, "dialog-handed");
    await p.keyboard.press("Escape");
  }
  for (const s of ["Quotes", "Recurring", "Received", "Expenses", "Clients", "Items", "Reports", "Logbook"]) {
    await app.go(s);
    await shot(dir, s.toLowerCase());
    if (s === "Received") {
      await p.getByRole("row", { name: /Farbmühle/ }).click();
      await shot(dir, "received-problems");
      await p.keyboard.press("Escape");
    }
    if (!all) continue;
    if (s === "Recurring" || s === "Clients" || s === "Expenses" || s === "Items") {
      await p.getByRole("row").nth(1).click();
      await p.getByRole("dialog").waitFor();
      await shot(dir, `dialog-${s.toLowerCase()}`);
      await p.keyboard.press("Escape");
      await p.getByRole("dialog").waitFor({ state: "detached" });
    }
  }
  await app.go("Settings");
  for (const t of all
    ? ["Your business", "Documents", "Numbers", "Accountant", "Books and backup", "Appearance and about"]
    : ["Documents"]) {
    await nav("Settings", t);
    await shot(dir, `settings-${t.toLowerCase().replaceAll(" ", "-")}`);
  }
  if (all) {
    await p.keyboard.press("F1");
    await shot(dir, "dialog-shortcuts");
    await p.keyboard.press("Escape");
    await p.keyboard.press("Control+k");
    await p.keyboard.type("nord");
    await shot(dir, "palette");
    await p.keyboard.press("Escape");
    await app.go("Invoices");
    await p.getByLabel("Search invoices").fill("zzz");
    await shot(dir, "state-no-match");
    await p.getByLabel("Search invoices").fill("");
  }
}

test("gallery", async () => {
  app = await new App("gallery").start();
  const p = app.page;
  cdp = await p.context().newCDPSession(p);
  await size(1440, 900);
  for (const t of ["light", "dark"]) {
    await theme(t);
    await shot(t, "welcome");
  }
  await app.sample();
  for (const t of ["light", "dark"]) {
    await theme(t);
    await screens(t, true);
  }
  await theme("light");
  await size(1024, 700);
  await screens("1024x700", false);
  await size(2560, 1440);
  await screens("2560x1440", false);
  await size(1280, 720, 1.5);
  await screens("150-percent", false);
  await cdp.send("Emulation.clearDeviceMetricsOverride");
  await size(1440, 900);
  // Own, empty books.
  await p.getByRole("button", { name: "Go to mine" }).click();
  await p.getByLabel("Business name").fill("Werkstatt Lindgrün");
  await p.getByRole("button", { name: "Write the first invoice" }).click();
  await p.getByLabel("Client", { exact: true }).waitFor();
  for (const t of ["light", "dark"]) {
    await theme(t);
    if (t === "dark") {
      await app.go("Invoices");
      await p.getByRole("row", { name: /^Draft/ }).click();
    }
    await shot(t, "state-new-invoice");
    await p.getByRole("button", { name: "Issue invoice" }).click();
    await shot(t, "state-checks-failed");
    for (const s of [
      "Quotes",
      "Bank",
      "Month end",
      "Received",
      "Expenses",
      "Clients",
      "Reports",
      "Logbook",
    ]) {
      await app.go(s);
      await shot(t, `empty-${s.toLowerCase().replace(" ", "-")}`);
    }
  }
  writeFileSync(join(OUT, "../../.fixtures/clipped.txt"), clipped.join("\n"));
  await cdp.send("Emulation.clearDeviceMetricsOverride");
  await app.close();
});
