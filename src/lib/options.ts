// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Format, Lang, Method, Purchase, Status, Template, Treatment } from "./ipc";

export type Option<T extends string = string> = { value: T; label: string; hint?: string };

export const COUNTRIES: Option[] = [
  ["DE", "Germany"],
  ["FR", "France"],
  ["AT", "Austria"],
  ["BE", "Belgium"],
  ["BG", "Bulgaria"],
  ["HR", "Croatia"],
  ["CY", "Cyprus"],
  ["CZ", "Czechia"],
  ["DK", "Denmark"],
  ["EE", "Estonia"],
  ["FI", "Finland"],
  ["GR", "Greece"],
  ["HU", "Hungary"],
  ["IE", "Ireland"],
  ["IT", "Italy"],
  ["LV", "Latvia"],
  ["LT", "Lithuania"],
  ["LU", "Luxembourg"],
  ["MT", "Malta"],
  ["NL", "Netherlands"],
  ["PL", "Poland"],
  ["PT", "Portugal"],
  ["RO", "Romania"],
  ["SK", "Slovakia"],
  ["SI", "Slovenia"],
  ["ES", "Spain"],
  ["SE", "Sweden"],
  ["CH", "Switzerland"],
  ["GB", "United Kingdom"],
  ["NO", "Norway"],
  ["LI", "Liechtenstein"],
  ["IS", "Iceland"],
  ["US", "United States"],
  ["CA", "Canada"],
  ["AU", "Australia"],
  ["JP", "Japan"],
].map(([value = "", label = ""]) => ({ value, label }));
export const country = (c: string) => COUNTRIES.find((x) => x.value === c)?.label ?? c;

/** Standard and reduced rates as offered when setting up. The user can change them. */
export const VAT_PRESETS: Record<string, string[]> = {
  DE: ["19", "7", "0"],
  FR: ["20", "10", "5.5", "2.1", "0"],
  AT: ["20", "13", "10", "0"],
};

export const CURRENCIES: Option[] = [
  "EUR",
  "CHF",
  "GBP",
  "USD",
  "DKK",
  "SEK",
  "NOK",
  "PLN",
  "CZK",
  "HUF",
  "RON",
].map((v) => ({ value: v, label: v }));
export const LANGS: Option<Lang>[] = [
  { value: "en", label: "English" },
  { value: "de", label: "German" },
  { value: "fr", label: "French" },
];
export const TEMPLATES: Option<Template>[] = [
  { value: "engraved", label: "Engraved", hint: "Centred letterhead under a double rule" },
  { value: "ledger", label: "Ledger", hint: "Ruled columns like an account book" },
  { value: "plain", label: "Plain", hint: "Quiet, set in the sans" },
];
export const FORMATS: Option<Format>[] = [
  { value: "hybrid", label: "PDF e-invoice", hint: "ZUGFeRD / Factur-X: one PDF with the data inside" },
  { value: "xrechnungCii", label: "XRechnung (CII)", hint: "XML file for German public clients, plus a PDF" },
  { value: "xrechnungUbl", label: "XRechnung (UBL)", hint: "The same in the UBL format" },
];
export const TREATMENTS: Option<Treatment>[] = [
  { value: "domestic", label: "VAT by line", hint: "Each line carries its own rate" },
  { value: "reverseCharge", label: "Reverse charge", hint: "The client accounts for the VAT" },
  {
    value: "intraEu",
    label: "Goods to another EU country",
    hint: "Exempt supply between VAT-registered firms",
  },
  { value: "export", label: "Export outside the EU", hint: "Exempt delivery of goods" },
  { value: "exempt", label: "Exempt", hint: "Exempt by law, for example teaching" },
  { value: "smallBusiness", label: "Small business", hint: "No VAT shown, such as § 19 UStG" },
  { value: "outsideScope", label: "Outside the scope", hint: "Taxed in the client’s country" },
];
export const METHODS: Option<Method>[] = [
  { value: "transfer", label: "Bank transfer" },
  { value: "card", label: "Card" },
  { value: "cash", label: "Cash" },
  { value: "other", label: "Other" },
  { value: "discount", label: "Early payment discount", hint: "Lowers revenue and VAT" },
  { value: "writeOff", label: "Write off", hint: "Closes it; VAT is left to your accountant" },
];
/** How an expense was bought, when the VAT is not simply on the invoice. */
export const PURCHASES: Record<Purchase, string> = {
  normal: "On the invoice",
  euService: "Service from an EU business",
  euGoods: "Goods from an EU business",
  foreignService: "Other service, I owe the VAT",
  import: "Import VAT paid at the border",
};
export const UNITS: Option[] = [
  ["C62", "Piece"],
  ["HUR", "Hour"],
  ["DAY", "Day"],
  ["MIN", "Minute"],
  ["WEE", "Week"],
  ["MON", "Month"],
  ["ANN", "Year"],
  ["LS", "Flat fee"],
  ["KGM", "Kilogram"],
  ["MTR", "Metre"],
  ["MTK", "Square metre"],
  ["KMT", "Kilometre"],
  ["LTR", "Litre"],
].map(([value = "", label = ""]) => ({ value, label }));

/** Electronic address schemes people actually meet. */
export const SCHEMES: Option[] = [
  { value: "EM", label: "E-mail address" },
  { value: "0204", label: "Leitweg-ID" },
  { value: "9930", label: "German VAT ID" },
  { value: "9957", label: "French VAT ID" },
  { value: "0002", label: "SIREN" },
  { value: "0009", label: "SIRET" },
  { value: "0088", label: "GLN" },
];

export const STATUS: Record<Status, string> = {
  draft: "Draft",
  open: "Open",
  overdue: "Overdue",
  paid: "Paid",
  credited: "Cancelled",
  sent: "Sent",
  accepted: "Accepted",
  declined: "Declined",
  settled: "Settled",
};
export const KINDS = {
  quote: "Quote",
  invoice: "Invoice",
  deposit: "Deposit invoice",
  creditNote: "Credit note",
} as const;
export const CATEGORY: Record<string, string> = {
  S: "Standard and reduced rates",
  Z: "Zero rated",
  E: "Exempt",
  AE: "Reverse charge",
  K: "Goods to another EU country",
  G: "Export outside the EU",
  O: "Outside the scope",
};
export const label = <T extends string>(list: Option<T>[], v: T | string) =>
  list.find((o) => o.value === v)?.label ?? v;
