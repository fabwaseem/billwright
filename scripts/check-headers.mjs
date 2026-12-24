// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Every hand-written source file starts with the licence notice. `--fix` adds it where it is missing.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, join } from "node:path";

const LINES = ["SPDX-License-Identifier: AGPL-3.0-only", "Copyright (C) 2026 Waseem Anjum"];
const STYLE = {
  ".rs": "//",
  ".ts": "//",
  ".tsx": "//",
  ".mjs": "//",
  ".sh": "#",
  ".py": "#",
  ".ps1": "#",
  ".css": "/*",
};
const DIRS = ["src", "src-tauri/src", "e2e", "scripts"];
const FILES = ["src-tauri/build.rs", "vite.config.ts", "playwright.config.ts"];
const GENERATED = new Set(["src/lib/bindings.ts"]);

const walk = (d) =>
  readdirSync(d, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(d, e.name)) : [join(d, e.name).replaceAll("\\", "/")],
  );
const missing = [];
for (const f of [...DIRS.flatMap(walk), ...FILES]) {
  const mark = STYLE[extname(f)];
  if (!mark || GENERATED.has(f)) continue;
  const head =
    mark === "/*"
      ? `/*\n${LINES.map((l) => ` * ${l}`).join("\n")}\n */\n`
      : LINES.map((l) => `${mark} ${l}\n`).join("");
  const text = readFileSync(f, "utf8").replaceAll("\r\n", "\n");
  const bang = text.startsWith("#!/") ? text.slice(0, text.indexOf("\n") + 1) : "";
  const rest = text.slice(bang.length);
  if (rest.startsWith(head)) continue;
  missing.push(f);
  if (process.argv.includes("--fix")) writeFileSync(f, `${bang}${head}\n${rest.trimStart()}`);
}
if (missing.length === 0) console.log("Every source file carries the licence notice.");
else if (process.argv.includes("--fix")) console.log(`Added to ${missing.length} files.`);
else {
  console.error(
    `Licence notice missing in:\n${missing.join("\n")}\nRun: node scripts/check-headers.mjs --fix`,
  );
  process.exit(1);
}
