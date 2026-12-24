// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "vitest";
import { shown } from "./platform";

test("shortcuts are shown as each system writes them", () => {
  expect(shown("Ctrl+Shift+Enter", false)).toBe("Ctrl+Shift+Enter");
  expect(shown("Ctrl+Shift+Enter", true)).toBe("⌘⇧Enter");
  expect(shown("Ctrl+Z, Ctrl+Y", true)).toBe("⌘Z, ⌘Y");
});
