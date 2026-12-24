// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { App, FIXTURES } from "./app";

/** Keyboard only, then many invoices, a logo, a dropped file and the theme. */
test.describe.configure({ mode: "serial" });
let app: App;
test.beforeAll(async () => {
  app = await new App("plan").start();
});
test.afterAll(() => app.close());

const prefs = () => join(app.data, "preferences.json");
const change = (p: object) =>
  writeFileSync(prefs(), JSON.stringify({ ...JSON.parse(readFileSync(prefs(), "utf8")), ...p }));
const restart = async () => {
  await app.close();
  app = await new App("plan", false).start();
};

test("from first start to an issued invoice without the mouse", async () => {
  const p = app.page;
  const k = p.keyboard;
  const into = async (label: string, text: string) => {
    for (let i = 0; i < 25; i++) {
      const at = await p.evaluate(() => {
        const e = document.activeElement as HTMLInputElement | null;
        return e?.getAttribute("aria-label") ?? e?.labels?.[0]?.textContent ?? "";
      });
      if (at.startsWith(label)) {
        await k.press("Control+a");
        return k.type(text);
      }
      await k.press("Tab");
    }
    throw new Error(`Tab never reached ${label}`);
  };
  await into("Business name", "Tischlerei Amsel");
  await into("Street and number", "Hofweg 2");
  await into("Postcode", "01067");
  await into("City", "Dresden");
  await into("VAT ID", "DE999000003");
  await into("E-mail", "post@amsel.example");
  await into("IBAN", "DE89370400440532013000");
  await k.press("Enter");
  await p.getByLabel("Client", { exact: true }).waitFor();
  await expect(p.getByLabel("Client", { exact: true })).toBeFocused();
  await k.type("Café Rotdorn");
  await k.press("Enter");
  await p.getByRole("dialog").waitFor();
  await into("Street and number", "Am Markt 9");
  await into("Postcode", "01067");
  await into("City", "Dresden");
  await into("E-mail", "hallo@rotdorn.example");
  await k.press("Enter");
  await expect(p.getByRole("dialog")).toHaveCount(0);
  await into("Line 1: description", "Tresen aus Eiche");
  await into("Line 1: unit price", "1200");
  await k.press("Control+Shift+Enter");
  await expect(p.getByRole("dialog")).toContainText("€1,428.00");
  await k.press("Control+Enter");
  await expect(p.getByRole("dialog")).toHaveCount(0);
  await expect(p.getByText(/RE-\d{4}-0001/).first()).toBeVisible();
});

test("nothing is limited: many invoices, all sure movements at once, boxes and folder", async () => {
  // Books from an older, paid version: what it noted about licences is ignored.
  await app.close();
  change({ firstRun: "2020-01-01", licenceKey: "old.key" });
  app = await new App("plan", false).start();
  const p = app.page;
  const rows = await app.invoke<{ id: string }[]>("ledger");
  const doc = await app.invoke<{ document: object; format: string; row: { clientId: string } }>("document", {
    id: rows[0]?.id ?? "",
  });
  for (let i = 0; i < 5; i++) {
    const id = await app.invoke<string>("new_document", { kind: "invoice", clientId: doc.row.clientId });
    const own = await app.invoke<{ document: Record<string, unknown> }>("document", { id });
    const lines = (doc.document as { lines: object[] }).lines;
    await app.invoke("save_draft", {
      id,
      document: { ...own.document, lines },
      clientId: doc.row.clientId,
      format: doc.format,
    });
    await app.invoke("issue", { id });
  }
  const open = (await app.invoke<{ number: string; gross: string; status: string }[]>("ledger")).filter(
    (r) => r.status === "open",
  );
  expect(open).toHaveLength(6);
  const now = new Date();
  const two = (x: number) => String(x).padStart(2, "0");
  const day = `${two(now.getDate())}.${two(now.getMonth() + 1)}.${now.getFullYear()}`;
  const f = join(app.saves, "bank.csv");
  writeFileSync(
    f,
    `Buchungstag;Name;Verwendungszweck;Betrag;Waehrung\n${open
      .slice(0, 2)
      .map((r) => `${day};Rotdorn;${r.number};${r.gross.replace(".", ",")};EUR\n`)
      .join("")}`,
  );
  app.answer({ open: f });
  await app.go("Bank");
  await p.getByRole("button", { name: "Add files" }).click();
  await p.getByRole("button", { name: "Book 2 sure ones" }).click();
  await expect(p.getByRole("heading", { name: "Every movement is explained" })).toBeVisible();
  const month = `${now.getFullYear()}-${two(now.getMonth() + 1)}`;
  const c = await app.invoke<{ sheet: { boxes: unknown[] } }>("closing", { period: month });
  expect(c.sheet.boxes.length).toBeGreaterThan(0);
  expect(await app.invoke("hand_over", { period: month })).toBeTruthy();
  const kept = readFileSync(prefs(), "utf8");
  expect(kept).not.toContain("licenceKey");
});

test("logo: chosen, shown on the page and in the PDF, removed; a wrong file is refused", async () => {
  const p = app.page;
  const bad = join(app.saves, "logo.png");
  writeFileSync(bad, "not a picture");
  app.answer({ open: bad });
  await p.keyboard.press("Control+,");
  await p.getByRole("button", { name: "Your business", exact: true }).click();
  await p.getByRole("button", { name: "Choose logo" }).click();
  await expect(p.getByRole("alert").last()).toBeVisible();
  app.answer({ open: join(FIXTURES, "../src-tauri/icons/128x128.png") });
  await p.getByRole("button", { name: "Choose logo" }).click();
  await expect(p.getByAltText("Your logo")).toBeVisible();
  await p.keyboard.press("Control+n");
  await expect(p.locator(".paper header img, .paper img").first()).toBeVisible();
  await p.getByRole("button", { name: "Proof" }).click();
  await p.waitForTimeout(1500);
  await app.shot("logo-proof");
  await expect(p.getByAltText("Page 1 of 1")).toBeVisible();
  await p.waitForTimeout(600);
  await app.shot("logo-proof");
  await p.keyboard.press("Control+,");
  await p.getByRole("button", { name: "Remove" }).first().click();
  await expect(p.getByRole("button", { name: "Choose logo" })).toBeVisible();
});

test("an e-invoice dropped on the window opens", async () => {
  const p = app.page;
  const file = join(app.saves, "dropped.xml");
  copyFileSync(join(FIXTURES, "out", "xrechnung-ubl.xml"), file);
  // The event Windows' drop ends in; the drag itself needs a real mouse.
  const send = (event: string, payload: object) =>
    app.invoke("plugin:event|emit_to", { target: { kind: "Webview", label: "main" }, event, payload });
  await send("tauri://drag-enter", { paths: [file], position: { x: 300, y: 300 } });
  await app.shot("drop");
  await send("tauri://drag-drop", { paths: [file], position: { x: 300, y: 300 } });
  await expect(p.getByRole("article", { name: "E-invoice as a page" })).toBeVisible();
});

test("theme is kept after a restart", async () => {
  await app.page.keyboard.press("Control+,");
  await app.page.getByRole("button", { name: "Appearance and about" }).click();
  await app.page.getByRole("combobox").first().click();
  await app.page.getByRole("option", { name: "Dark" }).click();
  await expect(app.page.locator("html")).toHaveAttribute("data-theme", "dark");
  await restart();
  await expect(app.page.locator("html")).toHaveAttribute("data-theme", "dark");
});

test("a French business is told about the platform when sending", async () => {
  const p = app.page;
  const { profile } = await app.invoke<{ profile: { seller: { address: { country: string } } } }>("boot");
  profile.seller.address.country = "FR";
  await app.invoke("save_profile", { profile });
  await p.reload();
  await app.go("Invoices");
  await p.getByRole("row", { name: /0001/ }).click();
  await p.getByRole("button", { name: "Send" }).waitFor();
  await p.keyboard.press("Control+e");
  await expect(p.getByRole("dialog")).toContainText("certified platform");
});
