// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { monthName, today } from "./dates";

/** A VAT period is `2026-11` or `2026-Q4`. */
export function shiftPeriod(id: string, n: number): string {
  const q = id.includes("Q");
  const per = q ? 4 : 12;
  const i = Number(id.slice(0, 4)) * per + Number(id.slice(q ? 6 : 5)) - 1 + n;
  const at = (i % per) + 1;
  return `${Math.floor(i / per)}-${q ? `Q${at}` : String(at).padStart(2, "0")}`;
}

/** The newest period that has ended. */
export function lastPeriod(filing: "month" | "quarter", now = today()): string {
  const y = Number(now.slice(0, 4));
  const m = Number(now.slice(5, 7));
  const here = filing === "month" ? now.slice(0, 7) : `${y}-Q${Math.ceil(m / 3)}`;
  return shiftPeriod(here, -1);
}

export const periodName = (id: string) =>
  id.includes("Q") ? `Quarter ${id.slice(6)}, ${id.slice(0, 4)}` : monthName(id);
