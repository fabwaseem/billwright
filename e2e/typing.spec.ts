// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "@playwright/test";
import { App } from "./app";

/** Fast fingers and a slow PC: what was typed is what is saved. */
test.describe.configure({ mode: "serial" });
let app: App;
test.beforeAll(async () => {
  app = await new App("typing").start();
  await app.sample();
});
test.afterAll(() => app.close());

type Full = { document: { lines: { unitPrice: string }[]; buyer: { name: string } }; row: { gross: string } };
const draft = async () => {
  await app.go("Invoices");
  await app.page
    .getByRole("row", { name: /^Draft/ })
    .first()
    .click();
  await app.page.getByLabel("Line 1: unit price").waitFor();
  const rows = await app.invoke<{ id: string; status: string }[]>("ledger");
  return rows.find((r) => r.status === "draft")?.id ?? "";
};
/** The first call of this command reaches the app late, as on a busy PC. */
const late = (command: string, ms: number) =>
  app.page.evaluate(
    ([command, ms]) => {
      const real = window.fetch;
      window.fetch = async (...a) => {
        if (String(a[0]).endsWith(`/${command}`)) {
          window.fetch = real;
          (window as unknown as { held: string }).held = command as string;
          await new Promise((r) => setTimeout(r, ms as number));
        }
        return real(...a);
      };
    },
    [command, ms],
  );
const held = () => app.page.evaluate(() => (window as unknown as { held?: string }).held);

test("digits typed at once after entering a field are not selected again", async () => {
  await draft();
  const price = app.page.getByLabel("Line 1: unit price");
  await app.page.getByLabel("Line 1: description").focus();
  const marked = await price.evaluate(async (node) => {
    const el = node as HTMLInputElement;
    el.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(el, "120");
    el.dispatchEvent(new Event("input", { bubbles: true }));
    for (let i = 0; i < 4; i++) await new Promise((r) => requestAnimationFrame(r));
    return (el.selectionEnd ?? 0) - (el.selectionStart ?? 0);
  });
  expect(marked).toBe(0);
  await app.page.keyboard.press("End");
  await app.page.keyboard.type("0");
  await expect(price).toHaveValue("1200");
});

test("a slow older save never replaces a newer one, and issuing waits for it", async () => {
  const id = await draft();
  const p = app.page;
  await late("save_draft", 1500);
  await p.getByLabel("Line 1: unit price").fill("11");
  await p.waitForTimeout(500);
  await p.getByLabel("Line 1: unit price").fill("2222");
  await p.keyboard.press("Control+Shift+Enter");
  await p.getByRole("dialog").waitFor();
  expect(await held()).toBe("save_draft");
  const shown = await app.invoke<Full>("document", { id });
  expect(Number(shown.document.lines[0]?.unitPrice)).toBe(2222);
  await p.waitForTimeout(1500);
  const kept = await app.invoke<Full>("document", { id });
  expect(Number(kept.document.lines[0]?.unitPrice)).toBe(2222);
  await p.keyboard.press("Escape");
});

test("choosing a client keeps what is typed meanwhile", async () => {
  const id = await draft();
  const p = app.page;
  await late("with_client", 1200);
  await p.getByLabel("Client", { exact: true }).fill("Edda");
  await p.getByRole("option", { name: /Edda Sommerfeld/ }).click();
  await p.getByLabel("Line 1: unit price").fill("345");
  await expect(p.locator(".paper")).toContainText("Köln");
  await p.waitForTimeout(1600);
  expect(await held()).toBe("with_client");
  const f = await app.invoke<Full>("document", { id });
  expect(f.document.buyer.name).toBe("Edda Sommerfeld");
  expect(Number(f.document.lines[0]?.unitPrice)).toBe(345);
});

test("the issue dialog cannot be confirmed before its total is shown", async () => {
  const id = await draft();
  const p = app.page;
  await late("document", 1200);
  await p.keyboard.press("Control+Shift+Enter");
  await p.waitForTimeout(500);
  expect(await held()).toBe("document");
  await p.keyboard.press("Control+Enter");
  await p.getByRole("dialog").waitFor();
  const rows = await app.invoke<{ id: string; status: string }[]>("ledger");
  expect(rows.find((r) => r.id === id)?.status).toBe("draft");
});
