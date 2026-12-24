// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { test } from "@playwright/test";
import { App } from "./app";

/** Numbers for a very long invoice: GALLERY=1 pnpm e2e perf */
test("long invoice", async () => {
  const app = await new App("perf").start();
  await app.sample();
  const p = app.page;
  p.setDefaultTimeout(30_000);
  const rows = await app.invoke<{ id: string; status: string }[]>("ledger");
  const id = rows.find((r) => r.status === "draft")?.id ?? "";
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
  await p.getByRole("row", { name: /^Draft/ }).waitFor();
  const t0 = Date.now();
  await p.getByRole("row", { name: /^Draft/ }).click();
  await p.getByLabel("Line 250: quantity").waitFor();
  console.log(`open: ${Date.now() - t0} ms`);
  await p.getByLabel("Line 100: description").focus();
  const typed = await p.evaluate(async () => {
    const el = document.activeElement as HTMLInputElement;
    const out: number[] = [];
    for (let i = 0; i < 8; i++) {
      const t = performance.now();
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        el,
        `Position ${"x".repeat(i)}`,
      );
      el.dispatchEvent(new Event("input", { bubbles: true }));
      await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      out.push(Math.round(performance.now() - t));
    }
    return out;
  });
  console.log(`keystrokes: ${typed.join(" ")} ms`);
  await app.close();
});
