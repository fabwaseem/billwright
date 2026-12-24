// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type * as B from "./bindings";
import { type AppError, commands } from "./bindings";
import { WINDOWS } from "./platform";

/** Rust calls. They reject with `{ message }`, a sentence for the user. */
export const api = commands;

export type BankRow = B.BankRow_Serialize;
export type BankView = B.BankView_Serialize;
export type Booking = B.Booking_Deserialize;
export type Closing = B.Closing_Serialize;
export type People = B.People_Serialize;
export type StatementFile = B.StatementFile_Serialize;
export type Suggestion = B.Suggestion;
export type VatBox = B.VatBox_Serialize;
export type Waiting = B.Waiting_Serialize;
export type Boot = B.Boot_Serialize;
export type Client = B.Client_Serialize;
export type Doc = B.Document_Serialize;
export type EInvoice = B.EInvoice_Serialize;
export type EParty = B.EParty_Serialize;
export type Evaluation = B.Evaluation_Serialize;
export type Expense = B.Expense_Serialize;
export type Finding = B.Finding_Serialize;
export type Full = B.Full_Serialize;
export type Item = B.Item_Serialize;
export type Line = B.Line_Serialize;
export type Party = B.Party_Serialize;
export type Payment = B.Payment_Serialize;
export type Profile = B.Profile_Serialize;
export type Received = B.ReceivedView_Serialize;
export type Recurring = B.Recurring_Serialize;
export type Report = B.Report_Serialize;
export type {
  Area,
  Basis,
  DocKind,
  Entry,
  Every,
  Filing,
  Format,
  Handover,
  Lang,
  Mail,
  Method,
  Paper,
  PointKind,
  Purchase,
  Rewritten,
  Row,
  Sheet,
  Sorted,
  Status,
  Summary,
  Template,
  Theme,
  Totals,
  Treatment,
  Verification,
  View,
} from "./bindings";

export function message(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return typeof e === "string" ? e : "Something went wrong. Try again.";
}

/** Address of a drawn PDF page or stored picture. Windows serves own protocols under http. */
const BW = WINDOWS ? "http://bw.localhost" : "bw://localhost";
export const pageUrl = (token: string, page: number, scale: number) =>
  `${BW}/view/${token}/${page}?s=${Math.round(scale * 100)}`;
export const fileUrl = (sha: string) => `${BW}/file/${sha}`;
