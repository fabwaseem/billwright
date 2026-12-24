// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { describe, expect, it } from "vitest";
import {
  compare,
  docMoney,
  docNum,
  isZero,
  money,
  netOf,
  num,
  percentOf,
  readNumber,
  share,
  sum,
} from "./format";

const en = { group: ",", point: "." };
const de = { group: ".", point: "," };

describe("typed numbers", () => {
  it.each([
    ["1.234,56", "1234.56"],
    ["1,234.56", "1234.56"],
    ["12,5", "12.5"],
    ["12.5", "12.5"],
    ["1 234,5", "1234.5"],
    ["1.234.567", "1234567"],
    ["€ 95", "95"],
    [",5", "0.5"],
    ["-3", "-3"],
    ["007", "7"],
    ["", "0"],
    ["0.125", "0.125"],
    ["0,125", "0.125"],
  ])("%s", (typed, want) => {
    expect(readNumber(typed, en)).toBe(want);
    expect(readNumber(typed, de)).toBe(want);
  });
  it("follows the system where a mark is ambiguous", () => {
    expect(readNumber("1.234", de)).toBe("1234");
    expect(readNumber("1.234", en)).toBe("1.234");
    expect(readNumber("1,234", en)).toBe("1234");
  });
  it.each(["abc", "1.2.3", "1,2,3", "--1", "1e5", "1".repeat(14), "12:30"])("refuses %s", (t) => {
    expect(readNumber(t, en)).toBeNull();
  });
});

describe("printing", () => {
  it("uses the document language", () => {
    expect(docNum("1234567.5", "de")).toBe("1.234.567,50");
    expect(docNum("-1234.50", "fr")).toBe("\u22121\u00a0234,50");
    expect(docNum("12.50", "en", 0)).toBe("12.5");
    expect(docNum("0.0125", "de")).toBe("0,0125");
    expect(docMoney("5", "EUR", "de")).toBe("5,00\u00a0€");
    expect(docMoney("-5", "EUR", "en")).toBe("\u2212€5.00");
    expect(docMoney("5", "CHF", "en")).toBe("CHF\u00a05.00");
  });
  it("never shows a negative zero", () => {
    expect(num("-0.00", 2, en)).toBe("0.00");
    expect(money("0", "EUR")).toContain("€0");
  });
});

describe("sums without floats", () => {
  it("adds exactly", () => {
    expect(sum(Array(10).fill("0.10"))).toBe("1.00");
    expect(sum(["-0.05", "0.02"])).toBe("-0.03");
    expect(sum([])).toBe("0.00");
    expect(sum(["90071992547409.93", "0.01"])).toBe("90071992547409.94");
  });
  it("works out VAT both ways", () => {
    expect(percentOf("0.50", "19")).toBe("0.10");
    expect(percentOf("126.17", "7")).toBe("8.83");
    expect(percentOf("-100", "5.5")).toBe("-5.50");
    expect(netOf("119", "19")).toBe("100.00");
    expect(netOf("10", "19")).toBe("8.40");
    expect(netOf("42.01", "0")).toBe("42.01");
  });
  it("compares", () => {
    expect(compare("9.90", "10")).toBe(-1);
    expect(compare("-1", "-1.00")).toBe(0);
    expect(isZero("-0.00") && isZero("0") && !isZero("0.01")).toBe(true);
    expect(share("50", "200")).toBe(0.25);
    expect(share("5", "0")).toBe(0);
  });
});
