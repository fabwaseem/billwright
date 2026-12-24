// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "vitest";
import { lastPeriod, periodName, shiftPeriod } from "./period";

test("periods step across years", () => {
  expect(shiftPeriod("2026-12", 1)).toBe("2027-01");
  expect(shiftPeriod("2026-01", -1)).toBe("2025-12");
  expect(shiftPeriod("2026-Q4", 1)).toBe("2027-Q1");
  expect(shiftPeriod("2026-Q1", -5)).toBe("2024-Q4");
});

test("the newest period that has ended", () => {
  expect(lastPeriod("month", "2026-01-05")).toBe("2025-12");
  expect(lastPeriod("quarter", "2026-02-11")).toBe("2025-Q4");
  expect(lastPeriod("quarter", "2026-12-24")).toBe("2026-Q3");
  expect(periodName("2026-Q3")).toBe("Quarter 3, 2026");
});
