// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "@playwright/test";
import { App } from "./app";

/** Many documents, a very long one, a narrow window, and awkward words. */
test.describe.configure({ mode: "serial" });
let app: App;
test.beforeAll(async () => {
  app = await new App("limits").start();
  await app.sample();
});
test.afterAll(() => app.close());

test("1,500 invoices: list, search and scroll stay quick", async () => {
  const p = app.page;
  await p.evaluate(async () => {
    const t = (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: object) => Promise<unknown> } }
    ).__TAURI_INTERNALS__;
    for (let i = 0; i < 1500; i++) await t.invoke("new_document", { kind: "invoice", clientId: "" });
  });
  await p.reload();
  await p.getByRole("button", { name: /^All 1518/ }).waitFor();
  expect(await p.getByRole("row").count()).toBeLessThan(80);
  const ms = await p.evaluate(async () => {
    const t0 = performance.now();
    const box = document.querySelector<HTMLInputElement>("[data-find]");
    if (!box) return 1e9;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(box, "Kranich");
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
    return performance.now() - t0;
  });
  console.log(`search over 1,518 rows: ${ms.toFixed(0)} ms`);
  expect(ms).toBeLessThan(150);
  await expect(p.getByRole("row", { name: /Kranich/ })).toHaveCount(4);
  await p.getByLabel("Search invoices").fill("");
  await p.getByRole("grid").focus();
  await p.keyboard.press("End");
  await expect(p.getByRole("row", { name: /RE-\d{4}-0001/ })).toBeVisible();
});

test("an invoice with 250 lines can be written, checked and printed", async () => {
  const p = app.page;
  const rows = await app.invoke<{ id: string; status: string; client: string }[]>("ledger");
  const id = rows.find((r) => r.status === "draft" && r.client.includes("Nordlicht"))?.id ?? "";
  const f = await app.invoke<{ document: { lines: object[] }; format: string; row: { clientId: string } }>(
    "document",
    { id },
  );
  const line = f.document.lines[0];
  f.document.lines = Array.from({ length: 250 }, (_, i) => ({
    ...line,
    id: `l${i}`,
    name: `Position ${i + 1}`,
  }));
  await app.invoke("save_draft", { id, document: f.document, clientId: f.row.clientId, format: f.format });
  await p.reload();
  await p.getByRole("button", { name: /^All/ }).waitFor();
  await p.getByLabel("Search invoices").fill("Nordlicht position");
  await p.getByRole("row", { name: /^Draft/ }).click();
  await p.getByLabel("Line 250: quantity").waitFor({ timeout: 10_000 });
  await p.getByLabel("Line 250: quantity").fill("2");
  const t0 = Date.now();
  await expect(p.getByLabel("Line 250: amount")).toHaveText("1.280,00");
  console.log(`amount after typing: ${Date.now() - t0} ms`);
  await p.getByRole("button", { name: "Proof" }).click();
  await expect(p.getByAltText(/^Page 2 of/)).toBeAttached({ timeout: 15_000 });
  await p.keyboard.press("Escape");
});

test("narrow window: totals stay in sight, checks open when needed", async () => {
  const p = app.page;
  const cdp = await p.context().newCDPSession(p);
  await cdp.send("Emulation.setDeviceMetricsOverride", {
    width: 1024,
    height: 700,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await p.getByLabel("Search invoices").fill("");
  const head = p.getByRole("columnheader", { name: "Total" });
  await expect(head).toBeVisible();
  const box = await head.boundingBox();
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThan(1024);
  await p.keyboard.press("Control+n");
  await p.getByLabel("Client", { exact: true }).waitFor();
  await expect(p.getByRole("complementary", { name: "Details" })).toHaveCount(0);
  await p.keyboard.press("Control+Shift+Enter");
  await expect(p.getByText(/problems? to fix before you can issue/)).toBeVisible();
  await cdp.send("Emulation.clearDeviceMetricsOverride");
});

test("very long names wrap or shorten instead of breaking the page", async () => {
  const p = app.page;
  const long = `Gemeinnützige Gesellschaft für ${"Donaudampfschifffahrts".repeat(6)} mbH & Co. KG`;
  await p.getByLabel("Client", { exact: true }).fill(long);
  await p.getByLabel("Line 1: description").fill(long);
  await p.getByLabel("Line 1: unit price").fill("9999999.99");
  await expect(p.getByLabel("Total", { exact: true })).toHaveText(/11\.899\.999,99/);
  expect(await p.evaluate(() => document.querySelector(".paper")?.scrollWidth ?? 999)).toBeLessThanOrEqual(
    796,
  );
  await p.getByRole("button", { name: "Proof" }).click();
  await expect(p.getByAltText("Page 1 of 1")).toBeVisible();
  await p.waitForTimeout(900);
  await app.shot("long-names");
  await p.keyboard.press("Control+p");
  await app.shot("long-names-write");
  for (const t of ["Ledger", "Plain"]) {
    await p.getByRole("tab", { name: "Details" }).click();
    await p.getByRole("combobox", { name: "Design" }).click();
    await p.getByRole("option", { name: new RegExp(`^${t}`) }).click();
    await app.shot(`write-${t.toLowerCase()}`);
  }
});
