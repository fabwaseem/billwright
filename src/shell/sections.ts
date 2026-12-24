// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Screen } from "@/lib/store";

/** In the order of the work: bill, collect the papers, close the month. */
export const SECTIONS: [Screen, string][] = [
  ["invoices", "Invoices"],
  ["quotes", "Quotes"],
  ["recurring", "Recurring"],
  ["bank", "Bank"],
  ["received", "Received"],
  ["expenses", "Expenses"],
  ["month", "Month end"],
  ["clients", "Clients"],
  ["items", "Items"],
  ["reports", "Reports"],
  ["logbook", "Logbook"],
  ["settings", "Settings"],
];
/** These begin a new group in the index. */
export const GROUPS: Screen[] = ["bank", "clients", "reports", "settings"];
