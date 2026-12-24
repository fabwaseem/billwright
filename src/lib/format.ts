// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Lang } from "./ipc";

/** Amounts stay decimal strings on this side too. Nothing here turns money into a float. */

type Marks = { group: string; point: string };

const DOC: Record<Lang, Marks> = {
  en: { group: ",", point: "." },
  de: { group: ".", point: "," },
  fr: { group: "\u00a0", point: "," },
};

function systemMarks(): Marks {
  const parts = new Intl.NumberFormat(undefined, { useGrouping: true }).formatToParts(12345.6);
  const get = (t: string) => parts.find((p) => p.type === t)?.value;
  return { group: get("group") ?? ",", point: get("decimal") ?? "." };
}
export const SYSTEM = systemMarks();

function write(dec: string, min: number, m: Marks): string {
  const neg = dec.startsWith("-");
  const [int = "0", frac = ""] = dec.replace("-", "").split(".");
  const trimmed = frac.replace(/0+$/, "").padEnd(min, "0");
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, m.group);
  const zero = /^0*$/.test(int) && /^0*$/.test(trimmed);
  return `${neg && !zero ? "\u2212" : ""}${grouped}${trimmed ? m.point + trimmed : ""}`;
}

/** For the document page, in the document's language. */
export const docNum = (dec: string, lang: Lang, min = 2) => write(dec, min, DOC[lang]);
/** For the rest of the app, as the system is set up. */
export const num = (dec: string, min = 2, marks = SYSTEM) => write(dec, min, marks);

const SIGNS: Record<string, string> = { EUR: "€", GBP: "£", USD: "$" };
export function money(dec: string, currency: string): string {
  const n = num(dec);
  const s = SIGNS[currency];
  return s ? `${n.startsWith("\u2212") ? "\u2212" : ""}${s}${n.replace("\u2212", "")}` : `${n} ${currency}`;
}
export function docMoney(dec: string, currency: string, lang: Lang): string {
  const n = docNum(dec, lang);
  const s = SIGNS[currency];
  if (lang === "en" && s) return `${n.startsWith("\u2212") ? "\u2212" : ""}${s}${n.replace("\u2212", "")}`;
  if (lang === "en") return `${currency}\u00a0${n}`;
  return `${n}\u00a0${currency === "EUR" ? "€" : currency}`;
}

/**
 * What the user typed, as a plain decimal string, or null when it is no number.
 * A lone separator followed by exactly three digits counts as grouping only when it is
 * the grouping mark in use, so "1.234" means what a German or a Briton expects.
 */
export function readNumber(text: string, marks: Marks = SYSTEM): string | null {
  let t = text.replace(/[\s\u00a0\u202f'’€£$%]/g, "").replace(/\u2212/g, "-");
  if (t === "") return "0";
  const dot = t.lastIndexOf(".");
  const comma = t.lastIndexOf(",");
  if (dot >= 0 && comma >= 0) {
    const group = dot > comma ? "," : ".";
    t = t.split(group).join("").replace(",", ".");
  } else if (dot >= 0 || comma >= 0) {
    const mark = dot >= 0 ? "." : ",";
    const parts = t.split(mark);
    const grouped =
      parts.slice(1).every((p) => p.length === 3) && (parts[0]?.replace("-", "").length ?? 0) > 0;
    if (parts.length > 2) {
      if (!grouped) return null;
      t = parts.join("");
    } else t = grouped && mark === marks.group && parts[0] !== "0" ? parts.join("") : parts.join(".");
  }
  if (t.startsWith(".")) t = `0${t}`;
  if (t.endsWith(".")) t = t.slice(0, -1);
  if (!/^-?\d{1,12}(\.\d{1,10})?$/.test(t)) return null;
  return t.replace(/^(-?)0+(?=\d)/, "$1");
}

const cents = (d: string): bigint => {
  const neg = d.startsWith("-");
  const [i = "0", f = ""] = d.replace("-", "").split(".");
  const v = BigInt(i) * 100n + BigInt(f.slice(0, 2).padEnd(2, "0"));
  return neg ? -v : v;
};
/** Adds amounts that already have at most two decimals. */
export function sum(list: string[]): string {
  const t = list.reduce((a, d) => a + cents(d), 0n);
  const s = (t < 0n ? -t : t).toString().padStart(3, "0");
  return `${t < 0n ? "-" : ""}${s.slice(0, -2)}.${s.slice(-2)}`;
}
export const isZero = (d: string) => /^-?0*(\.0*)?$/.test(d);
export const compare = (a: string, b: string) => {
  const d = cents(a) - cents(b);
  return d < 0n ? -1 : d > 0n ? 1 : 0;
};
/** Net to gross and back for expense entry: `net * rate%`, rounded half away from zero. */
export function percentOf(net: string, rate: string): string {
  const [ri = "0", rf = ""] = rate.split(".");
  const r = BigInt(ri + rf.slice(0, 2).padEnd(2, "0"));
  const p = cents(net) * r;
  const abs = p < 0n ? -p : p;
  const c = (abs + 5000n) / 10000n;
  const s = c.toString().padStart(3, "0");
  return `${p < 0n && c > 0n ? "-" : ""}${s.slice(0, -2)}.${s.slice(-2)}`;
}
/** Net part of a gross amount. */
export function netOf(gross: string, rate: string): string {
  const [ri = "0", rf = ""] = rate.split(".");
  const r = BigInt(ri + rf.slice(0, 2).padEnd(2, "0")) + 10000n;
  const g = cents(gross) * 10000n;
  const abs = g < 0n ? -g : g;
  const c = (abs * 2n + r) / (2n * r);
  const s = c.toString().padStart(3, "0");
  return `${g < 0n && c > 0n ? "-" : ""}${s.slice(0, -2)}.${s.slice(-2)}`;
}
/** A share of 0 to 1 for drawing bars. Display only. */
export const share = (part: string, whole: string) => {
  const w = Number(cents(whole));
  return w > 0 ? Math.max(0, Math.min(1, Number(cents(part)) / w)) : 0;
};
