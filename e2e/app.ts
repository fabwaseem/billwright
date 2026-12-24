// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { type ChildProcess, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Browser, chromium, type Page } from "@playwright/test";

const ROOT = resolve(import.meta.dirname, "..");
export const FIXTURES = join(ROOT, ".fixtures");

/** The real app on a data folder of its own. Stops only the process it started. */
export class App {
  readonly data: string;
  readonly saves: string;
  page!: Page;
  private child?: ChildProcess;
  private browser?: Browser;

  constructor(name: string, fresh = true) {
    const base = join(FIXTURES, "e2e", name);
    this.data = join(base, "data");
    this.saves = join(base, "saves");
    if (fresh) rmSync(base, { recursive: true, force: true });
    mkdirSync(this.data, { recursive: true });
    mkdirSync(this.saves, { recursive: true });
    this.answer({});
  }

  /** What the next file dialogs return: a file to open, and the folder to save in. */
  answer(a: { open?: string }) {
    writeFileSync(join(this.data, "desk.json"), JSON.stringify({ save: this.saves, ...a }));
  }
  /** Everything the app asked Windows to open. */
  get asked(): string {
    const f = join(this.data, "desk.log");
    return existsSync(f) ? readFileSync(f, "utf8") : "";
  }

  async start() {
    this.child = spawn(join(ROOT, "src-tauri/target/debug/billwright.exe"), {
      env: {
        ...process.env,
        BILLWRIGHT_DATA_DIR: this.data,
        WEBVIEW2_USER_DATA_FOLDER: join(FIXTURES, "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9338",
      },
      stdio: "ignore",
    });
    for (let i = 0; i < 80; i++) {
      try {
        this.browser = await chromium.connectOverCDP("http://127.0.0.1:9338", { timeout: 2000 });
        const p = this.browser.contexts()[0]?.pages()[0];
        if (p?.url().includes("1438")) {
          this.page = p;
          p.setDefaultTimeout(15_000);
          await p.waitForSelector("main", { timeout: 15_000 });
          return this;
        }
        await this.browser.close();
      } catch {
        // Not up yet.
      }
      await new Promise((r) => setTimeout(r, 250));
    }
    throw new Error("The app did not open its debugging port.");
  }

  /** Close it the way a person does, so that what is unsaved gets saved. */
  async close() {
    const gone = new Promise((r) => this.child?.once("exit", r));
    await this.page
      .getByRole("button", { name: "Close", exact: true })
      .last()
      .click()
      .catch(() => {});
    const late = setTimeout(() => this.child?.kill(), 6000);
    await gone;
    clearTimeout(late);
    await this.browser?.close().catch(() => {});
  }

  invoke<T>(cmd: string, args: object = {}): Promise<T> {
    return this.page.evaluate(
      ([c, a]) =>
        (
          window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: object) => Promise<unknown> } }
        ).__TAURI_INTERNALS__.invoke(c as string, a as object),
      [cmd, args],
    ) as Promise<T>;
  }
  async go(section: string) {
    await this.page.getByRole("navigation", { name: "Books" }).getByRole("button", { name: section }).click();
  }
  async sample() {
    await this.page.getByRole("button", { name: "Look around with sample books" }).click();
    await this.page.getByRole("row", { name: /RE-/ }).first().waitFor();
  }
  shot(name: string) {
    return this.page.screenshot({ path: join(FIXTURES, "shots", `${name}.png`), scale: "css" });
  }
}
