// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { App } from "./app";

/** From a pile of files to a folder for the adviser, in books of one's own. */
test.describe.configure({ mode: "serial" });
let app: App;
let pile: string;
const iso = (back: number) => {
  const d = new Date();
  d.setDate(d.getDate() - back);
  return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
};
const german = (s: string) => s.split("-").reverse().join(".");
type Row = { id: string; number: string; status: string };

test.beforeAll(async () => {
  app = await new App("month").start();
  const p = app.page;
  await p.getByLabel("Business name").fill("Atelier Probe");
  await p.getByRole("button", { name: "Write the first invoice" }).click();
  await p.getByLabel("Total", { exact: true }).waitFor();
  pile = join(app.saves, "..", "pile");
  mkdirSync(join(pile, "belege"), { recursive: true });
});
test.afterAll(() => app.close());

test("a pile of mixed files is told apart, read and counted", async () => {
  const p = app.page;
  // A photo of a till receipt, drawn here so that Windows has to read it.
  const png = await p.evaluate(
    (day) => {
      const c = document.createElement("canvas");
      c.width = 900;
      c.height = 760;
      const x = c.getContext("2d");
      if (!x) return "";
      x.fillStyle = "#f7f5ee";
      x.fillRect(0, 0, 900, 760);
      x.fillStyle = "#222";
      x.font = "34px 'Segoe UI'";
      [
        ["Buchbinderei Lindenhof GmbH", ""],
        ["Datum", day],
        ["Rechnung Nr. LH-2087", ""],
        ["Buchleinen 5 m", "59,50"],
        ["Netto", "50,00"],
        ["MwSt 19 %", "9,50"],
        ["Gesamtbetrag EUR", "59,50"],
      ].forEach(([a = "", b = ""], i) => {
        x.fillText(a, 60, 90 + i * 90);
        x.fillText(b, 660, 90 + i * 90);
      });
      return c.toDataURL("image/png");
    },
    german(iso(0)),
  );
  writeFileSync(join(pile, "belege", "IMG_2087.png"), Buffer.from(png.split(",")[1] ?? "", "base64"));
  writeFileSync(
    join(pile, "umsaetze.csv"),
    [
      "Buchungstag;Name Zahlungsbeteiligter;Verwendungszweck;Betrag;Waehrung",
      `${german(iso(0))};BUCHBINDEREI LINDENHOF;LH-2087;-59,50;EUR`,
      `${german(iso(0))};Unbekannt;Bar;-20,00;EUR`,
    ].join("\n"),
    "latin1",
  );
  writeFileSync(join(pile, "notes.docx"), "PK\u0003\u0004 not a statement");
  writeFileSync(join(pile, "leer.pdf"), "");
  const r = await app.invoke<Record<string, unknown>>("sort_files", { paths: [pile] });
  expect(r).toMatchObject({
    files: 4,
    statements: 1,
    movements: 2,
    receipts: 1,
    invoices: 0,
    stopped: false,
  });
  expect((r.leftOut as { name: string }[]).map((x) => x.name).sort()).toEqual(["leer.pdf", "notes.docx"]);
  const again = await app.invoke<Record<string, unknown>>("sort_files", { paths: [pile] });
  expect(again).toMatchObject({ movements: 0, known: 2, receipts: 0, again: 1 });
});

test("one file chosen by hand lands where it belongs, a pile gets a summary", async () => {
  const p = app.page;
  await app.go("Bank");
  app.answer({ open: join(pile, "umsaetze.csv") });
  await p.getByRole("button", { name: "Add files" }).click();
  await expect(p.getByText("All movements in this file were here already")).toBeVisible();
  app.answer({ open: `${join(pile, "umsaetze.csv")}\n${join(pile, "leer.pdf")}` });
  await p.keyboard.press("Control+o");
  const d = p.getByRole("dialog");
  await expect(d.getByRole("heading", { name: "2 files sorted" })).toBeVisible();
  await expect(d.getByText("The file is empty.")).toBeVisible();
  await d.getByRole("button", { name: "Match the movements" }).click();
  await expect(d).toBeHidden();
});

test("the photo explains the movement, with reasons, and undo takes it back", async () => {
  const p = app.page;
  await p.getByRole("row", { name: /LINDENHOF/ }).click();
  const side = p.getByRole("complementary", { name: "The chosen movement" });
  await expect(side.getByText("The amount is the same.")).toBeVisible();
  await expect(side.getByText("The purpose names LH-2087.")).toBeVisible();
  await p.getByRole("button", { name: "Book 1 sure one" }).click();
  await expect(p.getByText("1 movement booked")).toBeVisible();
  await expect(p.getByRole("row", { name: /LINDENHOF/ })).toHaveCount(0);
  const e = await app.invoke<{ supplier: string; vat: string; receipt: string }[]>("expenses");
  expect(e).toHaveLength(1);
  expect(e[0]).toMatchObject({ vat: "9.50" });
  expect(e[0]?.receipt).not.toBe("");
  await p.getByRole("button", { name: "Undo" }).click();
  await expect(p.getByRole("row", { name: /LINDENHOF/ })).toBeVisible();
  expect(await app.invoke("expenses")).toHaveLength(0);
});

test("keys alone: arrows choose, Enter books, and the rest is set aside", async () => {
  const p = app.page;
  await p.locator("[data-book]").focus();
  await p.keyboard.press("Home");
  await expect(p.getByRole("row", { name: /LINDENHOF/ })).toHaveAttribute("aria-selected", "true");
  await p.keyboard.press("Enter");
  await expect(p.getByRole("row", { name: /LINDENHOF/ })).toHaveCount(0);
  await p.getByRole("row", { name: /Unbekannt/ }).click();
  await p.getByRole("button", { name: "Set aside", exact: true }).click();
  await p.getByRole("menuitem", { name: "Private" }).click();
  await expect(p.getByRole("heading", { name: "Every movement is explained" })).toBeVisible();
});

test("the month shows what is missing, box by box, and keeps what was filed", async () => {
  const p = app.page;
  // An invoice of last month, issued in the books themselves.
  const last = new Date();
  last.setDate(0);
  const day = new Date(last.getTime() - last.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
  const boot = await app.invoke<{ profile: { seller: object } }>("boot");
  await app.invoke("save_profile", {
    profile: {
      ...boot.profile,
      filing: "month",
      seller: {
        ...boot.profile.seller,
        vatId: "DE999000003",
        address: {
          line1: "Hofweg 2",
          line2: "",
          postcode: "01067",
          city: "Dresden",
          region: "",
          country: "DE",
        },
      },
    },
  });
  const issue = async (price: string) => {
    const id = await app.invoke<string>("new_document", { kind: "invoice", clientId: "" });
    const f = await app.invoke<{ document: { buyer: object; lines: object[] }; format: string }>("document", {
      id,
    });
    const document = {
      ...f.document,
      issueDate: day,
      deliveryDate: day,
      dueDate: iso(0),
      buyer: {
        ...f.document.buyer,
        name: "Café Rotdorn",
        email: "hallo@rotdorn.example",
        address: {
          line1: "Am Markt 9",
          line2: "",
          postcode: "01067",
          city: "Dresden",
          region: "",
          country: "DE",
        },
      },
      lines: [{ ...f.document.lines[0], name: "Tresen", quantity: "1", unitPrice: price, vatRate: "19" }],
    };
    await app.invoke("save_draft", { id, document, clientId: "", format: f.format });
    return app.invoke<string>("issue", { id });
  };
  const number = await issue("1200.99");
  await p.reload();
  await app.go("Month end");
  const sheet = p.getByRole("region", { name: "VAT return" });
  // The form takes 1200 whole euros at 19 %.
  await expect(sheet.getByRole("button", { name: "Copy Amount: €228.00" })).toBeVisible();
  await sheet.getByRole("button", { name: /Sales at 19/ }).click();
  await expect(sheet.getByRole("button", { name: new RegExp(number) })).toBeVisible();
  await sheet.getByRole("button", { name: "Copy Box 81: 1,200" }).click();
  await expect(p.getByText("Copied: 1200")).toBeVisible();
  await sheet.getByRole("button", { name: "Mark as filed" }).click();
  await expect(sheet.getByText(/^Filed on/)).toBeVisible();
  await issue("100");
  await p.reload();
  await app.go("Month end");
  await expect(sheet.getByText(/These numbers changed after you filed/)).toContainText("box 81 was 1,200.00");
  await p.getByRole("button", { name: "Period before" }).click();
  await expect(sheet.getByText("No invoices or expenses with VAT fall into this period.")).toBeVisible();
  await p.getByRole("button", { name: "Period after" }).click();
});

test("the folder holds the papers and opens again as a zip", async () => {
  const p = app.page;
  // The period in which the movements lie.
  const month = iso(0).slice(0, 7);
  const h = await app.invoke<{ path: string; receipts: number; statements: number }>("hand_over", {
    period: month,
  });
  expect(h).toMatchObject({ receipts: 1, statements: 1 });
  const b = readFileSync(h.path);
  expect(b.subarray(0, 2).toString()).toBe("PK");
  const names = b.toString("latin1");
  for (const n of ["Bank/umsaetze.csv", "Lists/", "Receipts/", "Overview"]) expect(names).toContain(n);
  await p.getByRole("button", { name: "Hand over" }).click();
  await expect(p.getByRole("heading", { name: "The folder is ready" })).toBeVisible();
  await p.getByRole("button", { name: "Show the file" }).click();
  await expect.poll(() => app.asked).toContain("for the adviser.zip");
  await p.keyboard.press("Escape");
});

test("clients come over from another program, and undo removes them", async () => {
  const p = app.page;
  const f = join(app.saves, "kunden.csv");
  writeFileSync(
    f,
    "Firma;Straße;PLZ;Ort;USt-IdNr.\nMühle Sonnental;Am Bach 2;01067;Dresden;DE999000001\nHof Weide;Ring 4;50667;Köln;\n",
    "latin1",
  );
  app.answer({ open: f });
  await app.go("Clients");
  await p.getByRole("button", { name: "Bring clients" }).click();
  await expect(p.getByRole("heading", { name: "2 contacts found" })).toBeVisible();
  await p.getByLabel(/Hof Weide/).uncheck();
  await p.getByRole("button", { name: "Add 1 client" }).click();
  await expect(p.getByRole("row", { name: /Mühle Sonnental/ })).toBeVisible();
  await p.getByRole("button", { name: "Bring clients" }).click();
  await expect(p.getByText("here already", { exact: true })).toBeVisible();
  await p.keyboard.press("Escape");
  await p.getByRole("button", { name: "Undo" }).click();
  await expect(p.getByRole("row", { name: /Mühle Sonnental/ })).toHaveCount(0);
});

test("a rejected invoice of one's own is written again without its mistakes", async () => {
  const p = app.page;
  // The sample's faulty file, with this business as the sender.
  await app.invoke("open_workspace", { sample: true });
  const all = await app.invoke<{ received: { xml: string; fileName: string; id: string } }[]>("received");
  const bad = all.find((r) => r.received.fileName.endsWith(".xml"));
  const xml = await app.invoke<string>("received_xml", { id: bad?.received.id });
  await app.invoke("open_workspace", { sample: false });
  const f = join(app.saves, "abgelehnt.xml");
  writeFileSync(f, xml.replace("<ram:Name>Farbmühle Kessler", "<ram:Name>Atelier Probe"));
  await p.reload();
  await p.getByRole("navigation", { name: "Books" }).waitFor();
  app.answer({ open: f });
  await p.keyboard.press("Control+o");
  await p.getByRole("button", { name: "Write it properly" }).click();
  const d = p.getByRole("dialog");
  await expect(d.getByRole("heading", { name: "A new draft from F-3388" })).toBeVisible();
  await expect(d.getByText("The old file asked for 199.11. Its lines give 196.11.")).toBeVisible();
  await d.getByRole("button", { name: "Look at the draft" }).click();
  await expect(p.getByLabel("Total", { exact: true })).toContainText("196");
  const rows = await app.invoke<Row[]>("ledger");
  expect(rows.some((r) => r.status === "draft")).toBe(true);
});
