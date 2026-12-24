// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, it } from "vitest";
import { addDays, calendar, daysBetween, monthEnd, onPaper, readDate, shiftMonth, short } from "./dates";

it.each([
  ["3.11.", "2026-11-03"],
  ["3.11", "2026-11-03"],
  ["03/11/27", "2027-11-03"],
  ["3-11-2026", "2026-11-03"],
  ["2026-11-03", "2026-11-03"],
  ["3 nov", "2026-11-03"],
  ["3 November 2027", "2027-11-03"],
  ["today", "2026-12-24"],
  ["+14", "2027-01-07"],
  ["-24", "2026-11-30"],
  ["", ""],
])("reads %s", (t, want) => expect(readDate(t, "2026-12-24")).toBe(want));

it.each(["31.2.", "40.1.", "3.13.", "soon", "3 foo", "2026-02-30"])("refuses %s", (t) =>
  expect(readDate(t, "2026-12-24")).toBeNull(),
);

it("steps over month and year ends", () => {
  expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
  expect(addDays("2028-02-28", 1)).toBe("2028-02-29");
  expect(daysBetween("2026-10-24", "2026-10-26")).toBe(2);
  expect(shiftMonth("2026-01", -1)).toBe("2025-12");
  expect(shiftMonth("2026-12", 1)).toBe("2027-01");
  expect(monthEnd("2027-02")).toBe("2027-02-28");
});

it("starts weeks on Monday", () => {
  const c = calendar("2026-11");
  expect(c).toHaveLength(42);
  expect(c[0]).toBe("2026-10-26");
  expect(c[6]).toBe("2026-11-01");
});

it("prints per language", () => {
  expect(onPaper("2026-11-03", "de")).toBe("03.11.2026");
  expect(onPaper("2026-11-03", "fr")).toBe("03/11/2026");
  expect(onPaper("2026-11-03", "en")).toBe("3 November 2026");
  expect(short("2026-11-03")).toBe("3 Nov 2026");
});
