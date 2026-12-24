// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { App } from "./app";

/** One business from its first minute to its backup, in its own books. */
test.describe.configure({ mode: "serial" });
let app: App;
test.beforeAll(async () => {
  app = await new App("own").start();
});
test.afterAll(() => app.close());

const field = (n: string) => app.page.locator(".paper").getByLabel(n, { exact: true });
const inspector = () => app.page.getByRole("complementary", { name: "Details" });
const total = () => app.page.locator(".paper").getByLabel("Total", { exact: true });
const pick = async (label: string, option: string | RegExp, within = app.page.locator("body")) => {
  await within.getByRole("combobox", { name: label, exact: true }).click();
  await app.page.getByRole("option", { name: option }).click();
};

test("first run: letterhead to an empty invoice", async () => {
  const p = app.page;
  await p.getByLabel("Business name").fill("Werkstatt Lindgrün");
  await p.getByLabel("Street and number").fill("Uferstraße 12");
  await p.getByLabel("Postcode").fill("04107");
  await p.getByLabel("City").fill("Leipzig");
  await pick("Country", "Germany");
  await p.getByLabel("VAT ID").fill("de 999000003");
  await p.getByLabel("Tax number").fill("231/123/45678");
  await p.getByLabel("E-mail").fill("post@lindgruen.example");
  await p.getByLabel("IBAN").fill("DE89370400440532013001");
  await expect(p.getByText("This IBAN has a typing mistake")).toBeVisible();
  await p.getByLabel("IBAN").fill("DE89370400440532013000");
  await expect(p.getByText("This IBAN has a typing mistake")).toBeHidden();
  await p.getByLabel("BIC").fill("BEISDEFFXXX");
  await p.getByRole("button", { name: "Write the first invoice" }).click();
  await expect(p.locator(".paper")).toContainText("Werkstatt Lindgrün");
  await expect(p.locator(".paper h1")).toHaveText("Rechnung");
  await expect(field("Client")).toBeFocused();
});

test("issuing an incomplete invoice is refused with reasons", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "Issue invoice" }).click();
  await expect(p.getByText(/problems? to fix before you can issue/)).toBeVisible();
  await expect(p.getByRole("dialog")).toHaveCount(0);
  await p.getByRole("button", { name: "Show me" }).first().click();
  await expect(p.locator(".paper .flag")).toHaveCount(1);
});

test("add a client from the page", async () => {
  const p = app.page;
  await field("Client").fill("Buchhandlung Wendelin");
  await p.getByRole("button", { name: /New client/ }).click();
  const d = p.getByRole("dialog");
  await expect(d.getByLabel("Name", { exact: true })).toHaveValue("Buchhandlung Wendelin");
  await d.getByLabel("Street and number").fill("Marktgasse 3");
  await d.getByLabel("Postcode").fill("99084");
  await d.getByLabel("City").fill("Erfurt");
  await d.getByLabel("E-mail", { exact: true }).fill("kontor@wendelin.example");
  await d.getByRole("button", { name: "Save client" }).click();
  await expect(d).toBeHidden();
  await expect(p.locator(".paper")).toContainText("99084 Erfurt");
});

test("write lines with two rates; amounts are exact", async () => {
  const p = app.page;
  await field("Line 1: description").fill("Regal nach Maß");
  await field("Line 1: quantity").fill("2,5");
  await field("Line 1: unit price").fill("79,99");
  await field("Line 1: unit price").press("Enter");
  await expect(field("Line 2: description")).toBeFocused();
  await p.keyboard.type("Fachbuch");
  await field("Line 2: quantity").fill("3");
  await field("Line 2: unit price").fill("24.90");
  await field("Line 2: VAT rate").click();
  await p.getByRole("option", { name: "7 %" }).click();
  // 199.98 (half up from 199.975) + 74.70; VAT 38.00 + 5.23
  await expect(field("Line 1: amount")).toHaveText("199,98");
  await expect(total()).toHaveText(/317,91/);
});

test("bad number stays visible and does not count", async () => {
  await field("Line 2: quantity").fill("3x");
  await expect(field("Line 2: quantity")).toHaveAttribute("aria-invalid", "true");
  await expect(total()).toHaveText(/317,91/);
  await field("Line 2: quantity").blur();
  await expect(field("Line 2: quantity")).toHaveValue("3");
});

test("line discount, order, undo and redo", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "Line 1: move or change" }).click();
  await p.getByRole("menuitem", { name: "Discount this line" }).click();
  await expect(field("Line 1: amount")).toHaveText("179,98");
  await p.keyboard.press("Control+z");
  await expect(field("Line 1: amount")).toHaveText("199,98");
  await p.keyboard.press("Control+y");
  await expect(field("Line 1: amount")).toHaveText("179,98");
  await p.keyboard.press("Control+z");
  await field("Line 2: description").focus();
  await p.keyboard.press("Alt+ArrowUp");
  await expect(field("Line 1: description")).toHaveValue("Fachbuch");
  await p.keyboard.press("Control+z");
  await expect(field("Line 1: description")).toHaveValue("Regal nach Maß");
});

test("reverse charge and small business drop the VAT and print why", async () => {
  const p = app.page;
  await p.getByRole("tab", { name: "Details" }).click();
  await pick("VAT treatment", /^Reverse charge/, inspector());
  await expect(total()).toHaveText(/274,68/);
  await expect(p.locator(".paper")).toContainText("Steuerschuldnerschaft des Leistungsempfängers");
  await pick("VAT treatment", /^Small business/, inspector());
  await expect(p.locator(".paper")).toContainText("§ 19 UStG");
  await pick("VAT treatment", /^VAT by line/, inspector());
  await expect(total()).toHaveText(/317,91/);
});

test("languages and designs change the page", async () => {
  const p = app.page;
  await pick("Language", "French", inspector());
  await expect(p.locator(".paper h1")).toHaveText("Facture");
  await pick("Language", "English", inspector());
  await expect(p.locator(".paper h1")).toHaveText("Invoice");
  await pick("Language", "German", inspector());
  await pick("Design", /^Ledger/, inspector());
  await expect(p.locator(".paper")).toHaveAttribute("data-template", "ledger");
  await pick("Design", /^Engraved/, inspector());
});

test("proof shows the real PDF", async () => {
  const p = app.page;
  await p.keyboard.press("Control+p");
  const img = p.getByAltText("Page 1 of 1");
  await expect(img).toBeVisible();
  await expect.poll(() => img.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(700);
  await p.keyboard.press("Control+p");
  await expect(p.locator(".paper")).toBeVisible();
});

test("issue: number, lock, seal, fingerprint", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "Issue invoice" }).click();
  const d = p.getByRole("dialog");
  const year = new Date().getFullYear();
  await expect(d).toContainText(`Issue as RE-${year}-0001`);
  await d.getByRole("button", { name: "Cancel" }).click();
  await expect(p.getByText("Draft, saved")).toBeVisible();
  await p.getByRole("button", { name: "Issue invoice" }).click();
  await d.getByRole("button", { name: "Issue and lock" }).click();
  await expect(p.getByRole("heading", { name: `Invoice RE-${year}-0001` })).toBeVisible();
  await expect(p.getByText(/^Issued and locked/)).toBeVisible();
  await expect(p.locator(".seal")).toBeVisible();
  await expect(p.locator(".paper")).toHaveCount(0);
});

test("the backend refuses to change an issued invoice", async () => {
  const rows = await app.invoke<{ id: string; number: string }[]>("ledger");
  const id = rows.find((r) => r.number)?.id ?? "";
  const full = await app.invoke<{ document: object; format: string }>("document", { id });
  await expect(
    app.invoke("save_draft", { id, document: full.document, clientId: "", format: full.format }),
  ).rejects.toThrow();
  await expect(app.invoke("delete_draft", { id })).rejects.toThrow();
});

test("save the PDF; an XRechnung without its extra data is refused with a reason", async () => {
  const p = app.page;
  await p.keyboard.press("Control+s");
  await expect(p.getByText(/^Saved as/)).toBeVisible();
  const [name = ""] = readdirSync(app.saves);
  const pdf = readFileSync(join(app.saves, name));
  expect(pdf.subarray(0, 5).toString()).toBe("%PDF-");
  expect(pdf.includes("factur-x.xml")).toBe(true);
  await p.getByRole("button", { name: "Save", exact: true }).click();
  await p.getByRole("menuitem", { name: /^Save XRechnung, CII/ }).click();
  await expect(p.getByRole("alert")).toContainText("XRechnung");
  await p.getByRole("button", { name: "Dismiss" }).last().click();
});

test("send opens the mail program and nothing else", async () => {
  const p = app.page;
  await p.keyboard.press("Control+e");
  const d = p.getByRole("dialog");
  await expect(d.getByLabel("To")).toHaveValue("kontor@wendelin.example");
  await d.getByRole("button", { name: "Open in mail program" }).click();
  await expect(d).toBeHidden();
  expect(app.asked).toContain("mailto:kontor@wendelin.example");
  await expect(p.getByRole("button", { name: "Send again" })).toBeVisible();
});

test("part payment, rest, and undo", async () => {
  const p = app.page;
  const d = p.getByRole("dialog");
  await p.getByRole("button", { name: "Record payment" }).click();
  await d.getByLabel(/^Amount/).fill("1000");
  await d.getByRole("button", { name: "Record" }).click();
  await expect(d.getByRole("alert")).not.toBeEmpty();
  await d.getByLabel(/^Amount/).fill("100");
  await d.getByRole("button", { name: "Record" }).click();
  await expect(p.getByText("217.91").first()).toBeVisible();
  await p.getByRole("button", { name: "Record payment" }).click();
  await d.getByRole("button", { name: "Record" }).click();
  await expect(p.getByRole("button", { name: "Record payment" })).toHaveCount(0);
  await p.getByRole("button", { name: "Undo" }).last().click();
  await expect(p.getByRole("button", { name: "Record payment" })).toBeVisible();
});

test("credit note cancels the invoice", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "More" }).click();
  await p.getByRole("menuitem", { name: "Correct with a credit note" }).click();
  await expect(p.locator(".paper h1")).toHaveText(/Gutschrift|Rechnungskorrektur|Stornorechnung/);
  await expect(total()).toHaveText(/317,91/);
  await p.getByRole("button", { name: "Issue credit note" }).click();
  await p.getByRole("dialog").getByRole("button", { name: "Issue and lock" }).click();
  await expect(p.getByRole("heading", { name: /Credit note GS-\d{4}-0001/ })).toBeVisible();
  await expect(p.getByText("Belongs with")).toBeVisible();
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  await app.go("Invoices");
  await expect(p.getByRole("row", { name: /RE-\d{4}-0001/ })).toContainText("Cancelled");
});

test("quote, deposit, final invoice", async () => {
  const p = app.page;
  await p.keyboard.press("Control+Shift+N");
  await expect(p.locator(".paper h1")).toHaveText("Angebot");
  await field("Client").fill("Wendel");
  await p.getByRole("option", { name: /Buchhandlung Wendelin/ }).click();
  await field("Line 1: description").fill("Ladeneinrichtung");
  await field("Line 1: unit price").fill("4000");
  await expect(total()).toHaveText(/4\.760,00/);
  await p.getByRole("button", { name: "Finish quote" }).click();
  await expect(p.getByRole("heading", { name: /Quote AN-/ })).toBeVisible();
  await p.getByRole("button", { name: "Turn into…" }).click();
  await p.getByRole("menuitem", { name: /^Deposit invoice/ }).click();
  await p.getByRole("dialog").getByLabel("Percent").fill("25");
  await p.getByRole("button", { name: "Make draft" }).click();
  await expect(total()).toHaveText(/1\.190,00/);
  await p.getByRole("button", { name: "Issue invoice" }).click();
  await p.getByRole("dialog").getByRole("button", { name: "Issue and lock" }).click();
  await expect(p.getByRole("heading", { name: /RE-\d{4}-0002/ })).toBeVisible();
  await app.go("Quotes");
  await p.getByRole("row", { name: /AN-/ }).click();
  await p.getByRole("button", { name: "Turn into…" }).click();
  await p.getByRole("menuitem", { name: /^Invoice/ }).click();
  await expect(total()).toHaveText(/3\.570,00/);
});

test("drafts can be deleted and brought back", async () => {
  const p = app.page;
  await p.getByRole("button", { name: "More" }).click();
  await p.getByRole("menuitem", { name: "Delete draft" }).click();
  await expect(p.getByText("Draft deleted")).toBeVisible();
  await expect(p.getByRole("row", { name: /^Draft/ })).toHaveCount(0);
  await p.getByRole("button", { name: "Undo" }).click();
  await expect(p.getByRole("row", { name: /^Draft/ })).toHaveCount(1);
});

test("recurring plan makes its first draft", async () => {
  const p = app.page;
  await p.getByRole("row", { name: /RE-\d{4}-0001/ }).click();
  await p.getByRole("button", { name: "More" }).click();
  await p.getByRole("menuitem", { name: "Repeat regularly" }).click();
  const d = p.getByRole("dialog");
  await d.getByLabel("Name").fill("Regalpflege");
  await d.getByLabel("First period starts", { exact: true }).fill("today");
  await d.getByRole("button", { name: "Start", exact: true }).click();
  await expect(d).toBeHidden();
  await app.go("Recurring");
  await expect(p.getByRole("row", { name: "Regalpflege" })).toBeVisible();
  await app.go("Invoices");
  await expect(p.getByRole("row", { name: /^Draft/ })).toHaveCount(2);
});

test("expense with a receipt", async () => {
  const p = app.page;
  const pdf = readdirSync(app.saves).find((f) => f.endsWith(".pdf")) ?? "";
  app.answer({ open: join(app.saves, pdf) });
  await app.go("Expenses");
  await p.getByRole("button", { name: "New expense" }).first().click();
  const d = p.getByRole("dialog");
  await d.getByLabel("Paid to").fill("Holzhandel Ried");
  await d.getByLabel(/^Total paid/).fill("119");
  await expect(d.getByLabel("Without VAT")).toHaveValue(/100[.,]00/);
  await d.getByRole("button", { name: "Attach receipt" }).click();
  await expect(d.getByAltText(/Page 1/)).toBeVisible();
  await d.getByRole("button", { name: "Save expense" }).click();
  await expect(p.getByRole("row", { name: /Holzhandel Ried/ })).toContainText("119");
});

test("reports and files for the accountant", async () => {
  const p = app.page;
  await app.go("Reports");
  // One invoice fully credited, one deposit of 1000 net.
  await expect(p.getByRole("region", { name: "Result" })).toContainText(/1,000\.00|1\.000,00/);
  await expect(p.getByRole("region", { name: "VAT", exact: true })).toContainText(/171[.,]00/);
  for (const item of [/^Invoices, CSV/, /^Payments, CSV/, /^Expenses, CSV/, /^DATEV/]) {
    await p.getByRole("button", { name: "For the accountant" }).click();
    await p.getByRole("menuitem", { name: item }).click();
    await expect(p.getByText(/^Saved as/).last()).toBeVisible();
  }
  await expect.poll(() => readdirSync(app.saves).filter((f) => f.endsWith(".csv")).length).toBe(4);
  const datev = readdirSync(app.saves).find((f) => /EXTF/i.test(f)) ?? "";
  expect(readFileSync(join(app.saves, datev), "latin1").slice(0, 7)).toBe('"EXTF";');
});

test("logbook checks out", async () => {
  await app.go("Logbook");
  await app.page.getByRole("button", { name: "Check everything" }).click();
  await expect(app.page.getByText(/Nothing was changed/)).toBeVisible();
});

test("backup and restore", async () => {
  const p = app.page;
  await app.go("Settings");
  await p.getByRole("button", { name: "Books and backup" }).click();
  await p.getByRole("button", { name: "Export everything" }).click();
  await expect(p.getByText(/^Backup saved as/)).toBeVisible();
  const zip = join(app.saves, readdirSync(app.saves).find((f) => f.endsWith(".zip")) ?? "");
  expect(statSync(zip).size).toBeGreaterThan(20_000);
  const before = await app.invoke<unknown[]>("ledger");
  app.answer({ open: zip });
  await p.getByRole("button", { name: "Restore a backup" }).click();
  await p.getByRole("button", { name: "Choose backup" }).click();
  await expect(p.getByText("Backup opened")).toBeVisible();
  expect(await app.invoke<unknown[]>("ledger")).toEqual(before);
  expect(existsSync(join(app.data, "own"))).toBe(true);
});

test("last words are saved when the window closes, and the place is remembered", async () => {
  await app.go("Invoices");
  await app.page
    .getByRole("row", { name: /^Draft/ })
    .first()
    .click();
  await field("Closing text").fill("Bis bald in Leipzig");
  await app.close();
  app = await new App("own", false).start();
  await expect(app.page.getByRole("heading", { name: "Invoices" })).toBeVisible();
  const rows = await app.invoke<{ id: string; status: string }[]>("ledger");
  const docs = await Promise.all(
    rows
      .filter((r) => r.status === "draft")
      .map((r) => app.invoke<{ document: { notes: string } }>("document", { id: r.id })),
  );
  expect(docs.some((d) => d.document.notes === "Bis bald in Leipzig")).toBe(true);
});
