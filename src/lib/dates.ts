// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Lang } from "./ipc";

const DAY = 86_400_000;
const pad = (n: number) => String(n).padStart(2, "0");
const iso = (d: Date) => `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;
const at = (s: string) => new Date(`${s}T00:00:00Z`);

export function today(): string {
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}
export const valid = (s: string) =>
  /^\d{4}-\d{2}-\d{2}$/.test(s) && !Number.isNaN(at(s).getTime()) && iso(at(s)) === s;
export const addDays = (s: string, n: number) => iso(new Date(at(s).getTime() + n * DAY));
export const daysBetween = (a: string, b: string) => Math.round((at(b).getTime() - at(a).getTime()) / DAY);

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];
/** In the app: 3 Nov 2026. */
export function short(s: string): string {
  if (!valid(s)) return s;
  const d = at(s);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}
export const monthName = (ym: string) => `${LONG[Number(ym.slice(5, 7)) - 1] ?? ""} ${ym.slice(0, 4)}`;
export const monthShort = (ym: string) => MONTHS[Number(ym.slice(5, 7)) - 1] ?? "";
/** On the document, as the PDF prints it. */
export function onPaper(s: string, l: Lang): string {
  if (!valid(s)) return s;
  const [y, m, d] = s.split("-") as [string, string, string];
  if (l === "de") return `${d}.${m}.${y}`;
  if (l === "fr") return `${d}/${m}/${y}`;
  return `${Number(d)} ${LONG[Number(m) - 1]} ${y}`;
}
/** Timestamps from Rust are UTC. */
export function stamp(s: string): string {
  const d = new Date(s);
  if (Number.isNaN(d.getTime())) return s;
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}, ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/**
 * Typed dates, day first as in Europe: `3.11.`, `3/11/26`, `2026-11-03`, `3 Nov`,
 * plus `today` and `+14`. Null when it is no date.
 */
export function readDate(text: string, now = today()): string | null {
  const t = text.trim().toLowerCase();
  if (t === "") return "";
  if (t === "today" || t === "t") return now;
  const rel = /^([+-]\d{1,3})d?$/.exec(t);
  if (rel) return addDays(now, Number(rel[1]));
  if (valid(t)) return t;
  let day = 0;
  let month = 0;
  let year = "";
  const n = /^(\d{1,2})[./\- ](\d{1,2})(?:[./\- ](\d{2,4})?)?$/.exec(t);
  const w = /^(\d{1,2})\.? ([a-z]{3,9})\.?(?: (\d{2,4}))?$/.exec(t);
  if (n) {
    day = Number(n[1]);
    month = Number(n[2]);
    year = n[3] ?? "";
  } else if (w) {
    day = Number(w[1]);
    month = MONTHS.findIndex((m) => w[2]?.startsWith(m.toLowerCase())) + 1;
    year = w[3] ?? "";
  } else return null;
  const y = year === "" ? now.slice(0, 4) : year.length === 2 ? `20${year}` : year;
  const out = `${y}-${pad(month)}-${pad(day)}`;
  return valid(out) ? out : null;
}

/** Weeks of a month, Monday first, with neighbours filled in. */
export function calendar(ym: string): string[] {
  const first = `${ym}-01`;
  const lead = (at(first).getUTCDay() + 6) % 7;
  return Array.from({ length: 42 }, (_, i) => addDays(first, i - lead));
}
export function shiftMonth(ym: string, n: number): string {
  const [y = 0, m = 1] = ym.split("-").map(Number);
  const t = y * 12 + (m - 1) + n;
  return `${Math.floor(t / 12)}-${pad((t % 12) + 1)}`;
}
export const monthEnd = (ym: string) => addDays(`${shiftMonth(ym, 1)}-01`, -1);
