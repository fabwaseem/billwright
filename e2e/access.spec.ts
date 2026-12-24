// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, test } from "@playwright/test";
import { App } from "./app";

/** axe on every main screen in both themes, then focus, zoom, contrast and motion settings. */
test.describe.configure({ mode: "serial" });
const AXE = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
let app: App;
type Found = { id: string; nodes: { html: string; failureSummary: string }[] };

async function check(where: string) {
  const found = await app.page.evaluate(async (src) => {
    const w = window as unknown as {
      axe?: { run: (d: Document, o: object) => Promise<{ violations: Found[] }> };
    };
    if (!w.axe) new Function(src)();
    // The sheet is drawn line for line as it is printed, so its rows are as low as on paper
    // (WCAG 2.5.8, essential presentation). Everything around it has to be large enough.
    const small = await w.axe?.run({ exclude: [[".paper"]] } as unknown as Document, {
      runOnly: ["target-size"],
    });
    const r = await w.axe?.run(document, {
      runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
      // One window, one page: landmarks of a website do not apply to the title bar.
      rules: {
        region: { enabled: false },
        "page-has-heading-one": { enabled: false },
        "target-size": { enabled: false },
      },
    });
    return [...(r?.violations ?? []), ...(small?.violations ?? [])].map((v) => ({
      id: v.id,
      nodes: v.nodes
        .slice(0, 4)
        .map((n) => ({ html: n.html.slice(0, 160), failureSummary: n.failureSummary })),
    }));
  }, AXE);
  expect.soft(found, `${where}: ${JSON.stringify(found, null, 1)}`).toEqual([]);
}

test.beforeAll(async () => {
  app = await new App("access").start();
});
test.afterAll(() => app.close());

test("first run", () => check("welcome"));

for (const theme of ["light", "dark"]) {
  test(`every screen, ${theme}`, async () => {
    const p = app.page;
    if (theme === "light") await app.sample();
    await p.evaluate((t) => {
      document.documentElement.dataset.theme = t;
    }, theme);
    await p.waitForTimeout(200);
    for (const s of [
      "Invoices",
      "Quotes",
      "Recurring",
      "Bank",
      "Received",
      "Expenses",
      "Month end",
      "Clients",
      "Items",
      "Reports",
      "Logbook",
      "Settings",
    ]) {
      await app.go(s);
      await p.waitForTimeout(250);
      if (s === "Bank") await p.getByRole("row", { name: /PAPIERHAUS/ }).click();
      if (s === "Month end") await p.getByRole("button", { name: /Sales at 19/ }).click();
      await check(`${theme}, ${s}`);
    }
    await app.go("Expenses");
    await p.getByRole("button", { name: /^Receipts to book/ }).click();
    await p.getByRole("button", { name: "Book", exact: true }).click();
    await p.getByRole("dialog").waitFor();
    await p.waitForTimeout(400);
    await check(`${theme}, expense dialog`);
    await p.keyboard.press("Escape");
    await expect(p.getByRole("dialog")).toHaveCount(0);
    await app.go("Invoices");
    await p
      .getByRole("row", { name: /^Draft/ })
      .first()
      .click();
    await p.getByLabel("Total", { exact: true }).waitFor();
    await check(`${theme}, writing a page`);
    await p.keyboard.press("Escape");
    await app.go("Settings");
    await p.getByRole("button", { name: "Appearance and about", exact: true }).click();
    await check(`${theme}, about`);
  });
}

test("a dialog keeps the focus and gives it back", async () => {
  const p = app.page;
  await app.go("Clients");
  const b = p.getByRole("button", { name: "New client" });
  await b.focus();
  await p.keyboard.press("Enter");
  const d = p.getByRole("dialog");
  await d.waitFor();
  for (let i = 0; i < 40; i++) {
    await p.keyboard.press("Tab");
    expect(
      await p.evaluate(() => !!document.activeElement?.closest("[role=dialog],[data-base-ui-focus-guard]")),
    ).toBe(true);
  }
  await p.keyboard.press("Escape");
  await expect(b).toBeFocused();
});

test("Windows high contrast and less motion", async () => {
  const p = app.page;
  await p.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
  await app.go("Bank");
  await p.getByRole("row", { name: /PAPIERHAUS/ }).click();
  await app.shot("contrast-bank");
  await app.go("Month end");
  await p.getByRole("table").waitFor();
  await app.shot("contrast-month");
  const slow = await p.evaluate(
    () => document.getAnimations().filter((a) => Number(a.effect?.getTiming().duration) > 50).length,
  );
  expect(slow).toBe(0);
  await p.emulateMedia({ forcedColors: "none", reducedMotion: "no-preference" });
});
