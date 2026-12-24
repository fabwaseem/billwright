// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { copyFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { App, FIXTURES } from "./app";

/** Everything that is easier to see in books that already hold something. */
test.describe.configure({ mode: "serial" });
let app: App;
test.beforeAll(async () => {
  app = await new App("sample").start();
  await app.sample();
});
test.afterAll(() => app.close());

test("lists: filter, search, sort, keyboard", async () => {
  const p = app.page;
  await expect(p.getByText("Sample books")).toBeVisible();
  await p.getByRole("button", { name: /^Overdue/ }).click();
  await expect(p.getByRole("row", { name: /RE-/ })).toHaveCount(3);
  await p.getByRole("button", { name: /^All/ }).click();
  await p.keyboard.press("Control+f");
  await p.keyboard.type("rosterei etik");
  await expect(p.getByRole("row", { name: /RE-/ })).toHaveCount(1);
  await p.keyboard.press("ArrowDown");
  await p.keyboard.press("Enter");
  await expect(p.getByRole("heading", { name: /Invoice RE-\d{4}-0002/ })).toBeVisible();
  await p.keyboard.press("Escape");
  await p.getByRole("button", { name: "Total" }).click();
  await expect(p.getByRole("columnheader", { name: "Total" })).toHaveAttribute("aria-sort", "descending");
});

test("search without a match offers a way back", async () => {
  const p = app.page;
  await p.getByLabel("Search invoices").fill("zzz");
  await expect(p.getByText("Nothing matches")).toBeVisible();
  await p.getByRole("button", { name: "Show all" }).click();
  await expect(p.getByRole("row", { name: /RE-/ }).first()).toBeVisible();
});

test("reminder in the client's language", async () => {
  const p = app.page;
  await p.getByRole("row", { name: /RE-\d{4}-0013/ }).click();
  await p.getByRole("button", { name: "Remind" }).click();
  const d = p.getByRole("dialog");
  await expect(d.getByLabel("Message")).toHaveValue(/facture/i);
  await d.getByRole("button", { name: "Open in mail program" }).click();
  await expect(p.getByRole("button", { name: "Second reminder" })).toBeVisible();
  expect(app.asked).toMatch(/url mailto:/);
});

test("save XRechnung files in both formats", async () => {
  const p = app.page;
  await p.keyboard.press("Escape");
  await p.getByRole("row", { name: /RE-\d{4}-0008/ }).click();
  for (const item of [/^Save XRechnung, CII/, /^Save XRechnung, UBL/]) {
    await p.getByRole("button", { name: "Save", exact: true }).click();
    await p.getByRole("menuitem", { name: item }).click();
  }
  await expect.poll(() => readdirSync(app.saves).filter((f) => f.endsWith(".xml")).length).toBe(2);
  const xml = readdirSync(app.saves).map((f) => readFileSync(join(app.saves, f), "utf8"));
  expect(xml.some((x) => x.includes("CrossIndustryInvoice"))).toBe(true);
  expect(xml.some((x) => x.includes("urn:oasis:names:specification:ubl"))).toBe(true);
});

test("command palette finds documents, clients and commands", async () => {
  const p = app.page;
  await p.keyboard.press("Control+k");
  await p.keyboard.type("0005");
  await p.keyboard.press("Enter");
  await expect(p.getByRole("heading", { name: /Invoice RE-\d{4}-0005/ })).toBeVisible();
  await p.keyboard.press("Control+k");
  await p.keyboard.type("dark");
  await p.keyboard.press("Enter");
  await expect(p.locator("html")).toHaveAttribute("data-theme", "dark");
  await p.keyboard.press("Control+k");
  await p.keyboard.type("light app");
  await p.keyboard.press("Enter");
  await expect(p.locator("html")).toHaveAttribute("data-theme", "light");
});

test("received file with faults is explained, and booked", async () => {
  const p = app.page;
  await app.go("Received");
  await p.getByRole("row", { name: /Farbmühle/ }).click();
  await expect(p.getByText(/3 problems in this file/)).toBeVisible();
  await p.getByRole("button", { name: "Tell the sender" }).click();
  await expect(p.getByRole("dialog").getByLabel("Message")).not.toBeEmpty();
  await p.keyboard.press("Escape");
  await p.getByRole("button", { name: "XML" }).click();
  await expect(p.locator("pre")).toContainText("Invoice");
  await p.getByRole("button", { name: "Book as expense" }).click();
  await p.getByRole("dialog").getByRole("button", { name: "Save expense" }).click();
  await expect(p.getByRole("button", { name: "Show expense" })).toBeVisible();
});

test("open an XRechnung and refuse what is none", async () => {
  const p = app.page;
  const file = join(app.saves, "in.xml");
  copyFileSync(join(FIXTURES, "out", "xrechnung-ubl.xml"), file);
  app.answer({ open: file });
  await app.go("Received");
  await p.keyboard.press("Control+o");
  await expect(p.getByText(/No problems in the/)).toBeVisible();
  await expect(p.getByRole("article", { name: "E-invoice as a page" })).toBeVisible();
  for (const [name, body] of [
    ["broken.xml", "<Invoice><unclosed>"],
    ["other.xml", "<html/>"],
    ["empty.pdf", ""],
    ["bomb.xml", '<!DOCTYPE a [<!ENTITY x "xxxxxxxxxx"><!ENTITY y "&x;&x;&x;&x;">]><a>&y;</a>'],
  ] as const) {
    const bad = join(app.saves, name);
    writeFileSync(bad, body);
    app.answer({ open: bad });
    await p.keyboard.press("Control+o");
    await expect(p.getByRole("alert").last()).toBeVisible();
    await p.getByRole("button", { name: "Dismiss" }).last().click();
  }
  await app.go("Received");
  await expect(p.getByRole("row")).toHaveCount(4);
});

test("clients and items: add, change, delete, undo", async () => {
  const p = app.page;
  await app.go("Items");
  await p.getByRole("button", { name: "New item" }).click();
  const d = p.getByRole("dialog");
  await d.getByLabel("Name").fill("Prägung");
  await d.getByLabel("Unit price").fill("180");
  await p.keyboard.press("Control+Enter");
  await expect(p.getByRole("row", { name: "Prägung" })).toContainText("180");
  await p.getByRole("row", { name: "Prägung" }).click({ button: "right" });
  await p.getByRole("menuitem", { name: /^Delete/ }).click();
  await expect(p.getByRole("row", { name: "Prägung" })).toHaveCount(0);
  await p.getByRole("button", { name: "Undo" }).click();
  await expect(p.getByRole("row", { name: "Prägung" })).toHaveCount(1);
  await app.go("Clients");
  await expect(p.getByRole("row", { name: "Hotel Bergahorn AG" })).toContainText("CHF");
  await p.getByRole("button", { name: "New client" }).click();
  await d.getByRole("button", { name: "Save client" }).click();
  await expect(d.getByRole("alert")).not.toBeEmpty();
  await p.keyboard.press("Escape");
});

test("dialogs: Esc closes at once, commands wait behind them", async () => {
  const p = app.page;
  await p.keyboard.press("F1");
  await expect(p.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
  await p.keyboard.press("Control+k");
  await expect(p.getByRole("dialog")).toHaveCount(1);
  await p.keyboard.press("Escape");
  await expect(p.getByRole("dialog")).toHaveCount(0);
});

test("settings save themselves and refuse a pattern without a counter", async () => {
  const p = app.page;
  await app.go("Settings");
  await p.getByRole("button", { name: "Numbers" }).click();
  const f = p.getByLabel("Invoices: pattern");
  const was = await f.inputValue();
  await f.fill("RE-{YYYY}");
  await expect(p.getByRole("status").first()).toHaveClass(/text-ox/);
  await f.fill(was);
  await expect(p.getByRole("status").first()).toHaveText("Saved");
});

test("about: website and licences open outside, only when asked", async () => {
  const p = app.page;
  await app.go("Settings");
  await p.getByRole("button", { name: "Appearance and about" }).click();
  await expect(p.getByText("Copyright © 2026 Waseem Anjum")).toContainText("Affero General Public License");
  await expect(p.getByText("It is not tax advice")).toBeVisible();
  expect(app.asked).not.toContain("fabwaseem.com");
  await p.getByRole("button", { name: "fabwaseem.com" }).click();
  await expect.poll(() => app.asked).toContain("https://fabwaseem.com/");
  await p.getByRole("button", { name: "Licences of others" }).click();
  await expect.poll(() => app.asked).toContain("THIRD-PARTY-NOTICES.txt");
  await p.getByRole("button", { name: "Licence", exact: true }).click();
  await expect.poll(() => app.asked).toContain("LICENSE.txt");
  await p.getByRole("button", { name: "Source code" }).click();
  await expect.poll(() => app.asked).toContain("https://github.com/fabwaseem/billwright");
});

test("the other books stay apart", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "Go to mine" }).click();
  await expect(p.getByLabel("Business name")).toBeVisible();
  expect(await app.invoke<unknown[]>("ledger")).toHaveLength(0);
});
